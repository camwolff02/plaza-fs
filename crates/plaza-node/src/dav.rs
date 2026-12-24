// SPDX-License-Identifier: AGPL-3.0-only
//! The WebDAV gateway: a `dav-server` file system over a folder's global view.

use std::collections::HashMap;
use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::body::Body;
use axum::extract::Request;
use axum::response::{IntoResponse, Response};
use bytes::{Buf, Bytes};
use dav_server::davpath::DavPath;
use dav_server::fs::{
    DavDirEntry, DavFile, DavFileSystem, DavMetaData, FsError, FsFuture, FsResult, FsStream,
    OpenOptions, ReadDirMeta,
};
use dav_server::memls::MemLs;
use dav_server::{DavConfig, DavHandler};
use futures_util::{FutureExt, StreamExt};
use plaza_proto::ids::FolderId;
use plaza_proto::v1;

use crate::error::NodeError;
use crate::files::check_name;
use crate::node::{Node, Signal, blocking, lock};

#[derive(Clone, Debug)]
struct Meta {
    len: u64,
    modified: SystemTime,
    dir: bool,
}

impl DavMetaData for Meta {
    fn len(&self) -> u64 {
        self.len
    }

    fn modified(&self) -> FsResult<SystemTime> {
        Ok(self.modified)
    }

    fn is_dir(&self) -> bool {
        self.dir
    }

    fn is_symlink(&self) -> bool {
        false
    }
}

struct DirEntry {
    name: String,
    meta: Meta,
}

impl DavDirEntry for DirEntry {
    fn name(&self) -> Vec<u8> {
        self.name.as_bytes().to_vec()
    }

    fn metadata(&'_ self) -> FsFuture<'_, Box<dyn DavMetaData>> {
        let meta: Box<dyn DavMetaData> = Box::new(self.meta.clone());
        std::future::ready(Ok(meta)).boxed()
    }
}

#[derive(Debug)]
struct PlazaFile {
    node: Node,
    folder: FolderId,
    name: String,
    pos: u64,
    size: u64,
    modified: SystemTime,
    buffer: Option<Vec<u8>>,
    dirty: bool,
}

impl DavFile for PlazaFile {
    fn metadata(&'_ mut self) -> FsFuture<'_, Box<dyn DavMetaData>> {
        let len = self
            .buffer
            .as_ref()
            .map_or(self.size, |b| u64::try_from(b.len()).unwrap_or(u64::MAX));
        let meta: Box<dyn DavMetaData> = Box::new(Meta {
            len,
            modified: self.modified,
            dir: false,
        });
        std::future::ready(Ok(meta)).boxed()
    }

    fn write_buf(&'_ mut self, mut buf: Box<dyn Buf + Send>) -> FsFuture<'_, ()> {
        let bytes = buf.copy_to_bytes(buf.remaining());
        self.write_bytes(bytes)
    }

    fn write_bytes(&'_ mut self, data: Bytes) -> FsFuture<'_, ()> {
        let result = self.put(&data);
        std::future::ready(result).boxed()
    }

    fn read_bytes(&'_ mut self, count: usize) -> FsFuture<'_, Bytes> {
        async move {
            if let Some(b) = &self.buffer {
                let start = usize::try_from(self.pos)
                    .map_err(|_| FsError::GeneralFailure)?
                    .min(b.len());
                let end = start.saturating_add(count).min(b.len());
                let out = Bytes::copy_from_slice(b.get(start..end).unwrap_or_default());
                self.pos = self
                    .pos
                    .saturating_add(u64::try_from(out.len()).unwrap_or(0));
                return Ok(out);
            }
            let want = u64::try_from(count).unwrap_or(u64::MAX);
            let (data, _) = self
                .node
                .read(self.folder, &self.name, self.pos, Some(want))
                .await
                .map_err(fs_error)?;
            self.pos = self
                .pos
                .saturating_add(u64::try_from(data.len()).unwrap_or(0));
            Ok(Bytes::from(data))
        }
        .boxed()
    }

    fn seek(&'_ mut self, pos: SeekFrom) -> FsFuture<'_, u64> {
        let len = self
            .buffer
            .as_ref()
            .map_or(self.size, |b| u64::try_from(b.len()).unwrap_or(u64::MAX));
        let next = match pos {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(d) => len.checked_add_signed(d),
            SeekFrom::Current(d) => self.pos.checked_add_signed(d),
        };
        let result = match next {
            Some(n) => {
                self.pos = n;
                Ok(n)
            }
            None => Err(FsError::GeneralFailure),
        };
        std::future::ready(result).boxed()
    }

    fn flush(&'_ mut self) -> FsFuture<'_, ()> {
        async move {
            if !self.dirty {
                return Ok(());
            }
            let bytes = self.buffer.clone().unwrap_or_default();
            self.node
                .write(self.folder, &self.name, bytes)
                .await
                .map_err(fs_error)?;
            self.dirty = false;
            Ok(())
        }
        .boxed()
    }
}

impl PlazaFile {
    fn put(&mut self, data: &[u8]) -> FsResult<()> {
        let buf = self.buffer.as_mut().ok_or(FsError::Forbidden)?;
        let start = usize::try_from(self.pos).map_err(|_| FsError::TooLarge)?;
        let end = start.checked_add(data.len()).ok_or(FsError::TooLarge)?;
        if buf.len() < end {
            buf.resize(end, 0);
        }
        buf.get_mut(start..end)
            .ok_or(FsError::GeneralFailure)?
            .copy_from_slice(data);
        self.pos = u64::try_from(end).map_err(|_| FsError::TooLarge)?;
        self.dirty = true;
        Ok(())
    }
}

#[derive(Clone, Debug)]
struct PlazaFs {
    node: Node,
    folder: FolderId,
}

impl PlazaFs {
    async fn meta(&self, name: &str) -> FsResult<Meta> {
        if name.is_empty() {
            return Ok(Meta {
                len: 0,
                modified: UNIX_EPOCH,
                dir: true,
            });
        }
        check_name(name, false).map_err(fs_error)?;
        let engine = self.node.runtime(self.folder).map_err(fs_error)?.engine();
        let n = name.to_owned();
        let found = blocking(move || {
            let g = engine.global(&n)?.filter(|g| !g.deleted);
            let implied = g.is_none() && !engine.global_list(&n)?.is_empty();
            Ok((g, implied))
        })
        .await
        .map_err(fs_error)?;
        match found {
            (Some(g), _) => Ok(meta_of(&g)),
            (None, true) => Ok(Meta {
                len: 0,
                modified: UNIX_EPOCH,
                dir: true,
            }),
            (None, false) => Err(FsError::NotFound),
        }
    }

    async fn open_file(&self, name: String, options: OpenOptions) -> FsResult<Box<dyn DavFile>> {
        if name.is_empty() {
            return Err(FsError::Forbidden);
        }
        let existing = match self.meta(&name).await {
            Ok(m) if m.dir => return Err(FsError::Forbidden),
            Ok(m) => Some(m),
            Err(FsError::NotFound) => None,
            Err(e) => return Err(e),
        };
        let mut file = PlazaFile {
            node: self.node.clone(),
            folder: self.folder,
            name,
            pos: 0,
            size: existing.as_ref().map_or(0, |m| m.len),
            modified: existing
                .as_ref()
                .map_or_else(SystemTime::now, |m| m.modified),
            buffer: None,
            dirty: false,
        };
        if !options.write {
            return if existing.is_some() {
                Ok(Box::new(file))
            } else {
                Err(FsError::NotFound)
            };
        }
        self.node
            .writable(self.folder, &file.name)
            .map_err(fs_error)?;
        if options.create_new && existing.is_some() {
            return Err(FsError::Exists);
        }
        if existing.is_none() && !options.create && !options.create_new {
            return Err(FsError::NotFound);
        }
        let keep = existing.is_some() && !options.truncate;
        let initial = if keep {
            self.node
                .read(self.folder, &file.name, 0, None)
                .await
                .map_err(fs_error)?
                .0
        } else {
            Vec::new()
        };
        if options.append {
            file.pos = u64::try_from(initial.len()).unwrap_or(0);
        }
        file.dirty = !keep;
        file.buffer = Some(initial);
        Ok(Box::new(file))
    }

    async fn mkdir(&self, name: String) -> FsResult<()> {
        check_name(&name, false).map_err(fs_error)?;
        if name == ".plaza" || name.starts_with(".plaza/") {
            return Err(FsError::Forbidden);
        }
        let rt = self.node.writable(self.folder, &name).map_err(fs_error)?;
        if self.meta(&name).await.is_ok() {
            return Err(FsError::Exists);
        }
        let engine = rt.engine();
        let root = rt.record().path;
        blocking(move || {
            let target = no_symlink_parent(&root, &name)?;
            std::fs::create_dir(target).map_err(NodeError::io("create directory"))?;
            Ok(engine.scan_path(&name)?)
        })
        .await
        .map_err(fs_error)?;
        self.node.signal(Signal::LocalIndex(self.folder));
        Ok(())
    }

    async fn rename_file(&self, from: String, to: String) -> FsResult<()> {
        if self.meta(&from).await?.dir {
            return Err(FsError::NotImplemented);
        }
        self.node.writable(self.folder, &from).map_err(fs_error)?;
        self.node.writable(self.folder, &to).map_err(fs_error)?;
        let existed = self.meta(&to).await.is_ok();
        let (data, _) = self
            .node
            .read(self.folder, &from, 0, None)
            .await
            .map_err(fs_error)?;
        self.node
            .write(self.folder, &to, data)
            .await
            .map_err(fs_error)?;
        let Err(e) = self.node.delete(self.folder, &from).await else {
            return Ok(());
        };
        if !existed && let Err(undo) = self.node.delete(self.folder, &to).await {
            tracing::warn!(error = %undo, "cannot remove the copy of a failed move");
        }
        Err(fs_error(e))
    }
}

impl DavFileSystem for PlazaFs {
    fn open<'a>(
        &'a self,
        path: &'a DavPath,
        options: OpenOptions,
    ) -> FsFuture<'a, Box<dyn DavFile>> {
        self.open_file(name_of(path), options).boxed()
    }

    fn read_dir<'a>(
        &'a self,
        path: &'a DavPath,
        _meta: ReadDirMeta,
    ) -> FsFuture<'a, FsStream<Box<dyn DavDirEntry>>> {
        async move {
            let dir = name_of(path);
            let entries = self.node.list(self.folder, &dir).await.map_err(fs_error)?;
            let items: Vec<FsResult<Box<dyn DavDirEntry>>> = entries
                .into_iter()
                .map(|e| {
                    let meta = Meta {
                        len: e.size,
                        modified: unix_time(e.modified),
                        dir: e.kind == "directory",
                    };
                    let entry: Box<dyn DavDirEntry> = Box::new(DirEntry { name: e.name, meta });
                    Ok(entry)
                })
                .collect();
            let stream: FsStream<Box<dyn DavDirEntry>> = futures_util::stream::iter(items).boxed();
            Ok(stream)
        }
        .boxed()
    }

    fn metadata<'a>(&'a self, path: &'a DavPath) -> FsFuture<'a, Box<dyn DavMetaData>> {
        async move {
            let meta: Box<dyn DavMetaData> = Box::new(self.meta(&name_of(path)).await?);
            Ok(meta)
        }
        .boxed()
    }

    fn symlink_metadata<'a>(&'a self, path: &'a DavPath) -> FsFuture<'a, Box<dyn DavMetaData>> {
        self.metadata(path)
    }

    fn create_dir<'a>(&'a self, path: &'a DavPath) -> FsFuture<'a, ()> {
        self.mkdir(name_of(path)).boxed()
    }

    fn remove_dir<'a>(&'a self, path: &'a DavPath) -> FsFuture<'a, ()> {
        async move {
            self.node
                .delete(self.folder, &name_of(path))
                .await
                .map_err(fs_error)
        }
        .boxed()
    }

    fn remove_file<'a>(&'a self, path: &'a DavPath) -> FsFuture<'a, ()> {
        async move {
            self.node
                .delete(self.folder, &name_of(path))
                .await
                .map_err(fs_error)
        }
        .boxed()
    }

    fn rename<'a>(&'a self, from: &'a DavPath, to: &'a DavPath) -> FsFuture<'a, ()> {
        self.rename_file(name_of(from), name_of(to)).boxed()
    }
}

/// The WebDAV lock tables, one per folder, shared by every request.
#[derive(Clone, Debug, Default)]
pub(crate) struct DavLocks(Arc<Mutex<HashMap<FolderId, MemLs>>>);

impl DavLocks {
    fn of(&self, id: FolderId) -> MemLs {
        lock(&self.0)
            .entry(id)
            .or_insert_with(|| *MemLs::new())
            .clone()
    }
}

/// Serves one WebDAV request for folder `id` under `/dav/{id}/`.
///
/// A lock system makes the gateway DAV class 2, which Finder needs to mount read-write.
/// `LOCK` needs write access, like every write.
// REQ-RMT-002, REQ-SHR-005
pub(crate) async fn serve(node: Node, locks: &DavLocks, id: FolderId, req: Request) -> Response {
    if node.runtime(id).is_err() {
        return (axum::http::StatusCode::NOT_FOUND, "no such folder").into_response();
    }
    if req.method().as_str() == "LOCK" {
        let prefix = format!("/dav/{id}");
        let rest = req
            .uri()
            .path()
            .strip_prefix(prefix.as_str())
            .unwrap_or_default();
        let name = percent_decode(rest.trim_matches('/'));
        if node.writable(id, &name).is_err() {
            return (axum::http::StatusCode::FORBIDDEN, "no write access").into_response();
        }
    }
    let handler: DavHandler = DavConfig::new()
        .filesystem(Box::new(PlazaFs { node, folder: id }))
        .locksystem(Box::new(locks.of(id)))
        .strip_prefix(format!("/dav/{id}"))
        .build_handler();
    handler.handle(req).await.map(Body::new)
}

// pxp-v1 section 5.1
fn no_symlink_parent(root: &Path, name: &str) -> Result<PathBuf, NodeError> {
    let mut path = root.to_path_buf();
    for part in name.split('/') {
        path.push(part);
        match std::fs::symlink_metadata(&path) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(NodeError::Forbidden(format!(
                    "{name:?} goes through a symlink"
                )));
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) => return Err(NodeError::io(format!("inspect {}", path.display()))(e)),
        }
    }
    Ok(root.join(name))
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while let Some(&b) = bytes.get(i) {
        let hex = bytes
            .get(i.saturating_add(1)..i.saturating_add(3))
            .and_then(|h| std::str::from_utf8(h).ok());
        match (b, hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(v)) => {
                out.push(v);
                i = i.saturating_add(3);
            }
            _ => {
                out.push(b);
                i = i.saturating_add(1);
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn name_of(path: &DavPath) -> String {
    String::from_utf8_lossy(path.as_bytes())
        .trim_matches('/')
        .to_owned()
}

fn meta_of(g: &v1::FileInfo) -> Meta {
    Meta {
        len: g.size,
        modified: unix_time(g.modified_s),
        dir: g.kind == i32::from(v1::FileKind::Directory),
    }
}

fn unix_time(s: i64) -> SystemTime {
    u64::try_from(s)
        .ok()
        .and_then(|s| UNIX_EPOCH.checked_add(Duration::from_secs(s)))
        .unwrap_or(UNIX_EPOCH)
}

fn fs_error(e: NodeError) -> FsError {
    use crate::error::ErrorCode;
    match e.code() {
        ErrorCode::NotFound => FsError::NotFound,
        ErrorCode::Forbidden
        | ErrorCode::BadRequest
        | ErrorCode::Unauthorized
        | ErrorCode::Conflict => FsError::Forbidden,
        ErrorCode::Unavailable | ErrorCode::Internal => FsError::GeneralFailure,
    }
}

#[cfg(test)]
mod tests {
    use plaza_core::role::Role;
    use plaza_store::{FolderKind, WriteMode};

    use super::*;
    use crate::config::NodeConfig;

    async fn owner_folder(dir: &Path) -> (Node, FolderId, PathBuf) {
        let node = Node::open(&dir.join("owner"), NodeConfig::default_for("a")).unwrap();
        let root = dir.join("docs");
        let f = node
            .create_folder("Docs", &root, FolderKind::SendReceive, WriteMode::Open)
            .await
            .unwrap();
        (node, f.id.parse().unwrap(), root.canonicalize().unwrap())
    }

    // verifies REQ-SYN-011
    #[cfg(unix)]
    #[tokio::test]
    async fn mkcol_through_a_symlinked_parent_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let (node, id, root) = owner_folder(dir.path()).await;
        let outside = dir.path().join("outside");
        std::fs::create_dir(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
        let fs = PlazaFs { node, folder: id };
        assert!(matches!(
            fs.mkdir("link/new".into()).await,
            Err(FsError::Forbidden)
        ));
        assert!(!outside.join("new").exists(), "created outside the root");
        fs.mkdir("plain".into()).await.unwrap();
        assert!(root.join("plain").is_dir());
    }

    // verifies REQ-SHR-005
    #[tokio::test]
    async fn move_from_a_read_only_path_leaves_no_copy() {
        let dir = tempfile::tempdir().unwrap();
        let (owner, id, _) = owner_folder(dir.path()).await;
        owner.write(id, "a.txt", b"x".to_vec()).await.unwrap();
        let invite = owner.share(id, Role::Editor, "sub", 0, None).await.unwrap();
        let guest = Node::open(&dir.path().join("guest"), NodeConfig::default_for("b")).unwrap();
        let guest_root = dir.path().join("guest-docs");
        guest
            .join(
                &invite.invitation.unwrap(),
                &guest_root,
                FolderKind::SendReceive,
            )
            .await
            .unwrap();
        owner
            .share(id, Role::Viewer, "", 0, Some(guest.persona_id()))
            .await
            .unwrap();
        let ops = owner.runtime(id).unwrap().view().ops_not_in(&[]);
        let rt = guest.runtime(id).unwrap();
        lock(&rt.acl).add_ops(ops).unwrap();
        std::fs::write(guest_root.join("a.txt"), b"x").unwrap();
        rt.engine().scan().await.unwrap();
        let fs = PlazaFs {
            node: guest,
            folder: id,
        };
        assert!(matches!(
            fs.rename_file("a.txt".into(), "sub/a.txt".into()).await,
            Err(FsError::Forbidden)
        ));
        assert!(
            !guest_root.join("sub/a.txt").exists(),
            "the copy was left behind"
        );
    }
}
