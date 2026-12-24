// SPDX-License-Identifier: AGPL-3.0-only
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects,
    clippy::wildcard_enum_match_arm
)]

mod kinds;
mod leases;
mod sync;

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use plaza_proto::identity::create_folder;
use plaza_proto::ids::{DeviceId, FolderId};
use plaza_proto::keys::SecretKey;
use plaza_proto::v1;
use plaza_store::{FolderKind, FolderRecord, IndexState, LOCAL_DEVICE, Store, WriteMode};
use prost::Message;
use tempfile::TempDir;

use crate::fsutil::{STATE_DIR, to_path};
use crate::{BlockSource, FolderEngine, PullReport, SourceError};

const BASE_TIME: u64 = 1_767_225_600;

struct Node {
    dir: TempDir,
    store: Store,
    engine: FolderEngine,
    device: DeviceId,
}

impl Node {
    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn folder(&self) -> FolderId {
        self.engine.record().id
    }

    fn source(&self) -> DirSource {
        DirSource {
            root: self.root().to_path_buf(),
            fetches: AtomicUsize::new(0),
            corrupt: false,
        }
    }

    fn local(&self, name: &str) -> Option<v1::FileInfo> {
        self.store.file(self.folder(), LOCAL_DEVICE, name).unwrap()
    }

    fn write(&self, name: &str, data: &[u8], at: u64) {
        let p = to_path(self.root(), name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, data).unwrap();
        set_mtime(&p, at);
    }

    fn read(&self, name: &str) -> Vec<u8> {
        fs::read(to_path(self.root(), name)).unwrap()
    }
}

struct DirSource {
    root: PathBuf,
    fetches: AtomicUsize,
    corrupt: bool,
}

impl DirSource {
    fn fetches(&self) -> usize {
        self.fetches.load(Ordering::SeqCst)
    }
}

impl BlockSource for DirSource {
    fn fetch(
        &self,
        _folder: FolderId,
        name: &str,
        offset: u64,
        size: u32,
        _hash: [u8; 32],
    ) -> impl Future<Output = Result<Vec<u8>, SourceError>> + Send {
        self.fetches.fetch_add(1, Ordering::SeqCst);
        let path = to_path(&self.root, name);
        let corrupt = self.corrupt;
        async move {
            let mut data = crate::fsutil::read_range(&path, offset, size)
                .map_err(|e| SourceError::Failed(e.to_string()))?;
            if corrupt && let Some(b) = data.first_mut() {
                *b ^= 1;
            }
            Ok(data)
        }
    }
}

fn set_mtime(p: &Path, at: u64) {
    File::options()
        .write(true)
        .open(p)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + Duration::from_secs(BASE_TIME + at))
        .unwrap();
}

struct Setup {
    kinds: [FolderKind; 2],
    mode: WriteMode,
    keep: u32,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            kinds: [FolderKind::SendReceive; 2],
            mode: WriteMode::Open,
            keep: 5,
        }
    }
}

fn pair(setup: Setup) -> (Node, Node) {
    let owner = SecretKey::from_seed([100; 32]);
    let wire_mode = setup.mode.to_wire();
    let (genesis, id) = create_folder(&owner, "F", 1, wire_mode);
    let mk = |seed: u8, kind: FolderKind| {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open_temporary().unwrap();
        let rec = FolderRecord {
            id,
            label: "F".into(),
            path: dir.path().to_path_buf(),
            kind,
            write_mode: setup.mode,
            genesis: genesis.encode_to_vec(),
            local_index_id: u64::from(seed),
            versions_keep: setup.keep,
            paused: false,
        };
        store.put_folder(&rec).unwrap();
        let sk = SecretKey::from_seed([seed; 32]);
        let device = DeviceId::new(sk.public());
        let engine = FolderEngine::new(store.clone(), rec, device, sk);
        Node {
            dir,
            store,
            engine,
            device,
        }
    };
    (mk(1, setup.kinds[0]), mk(2, setup.kinds[1]))
}

fn announce(from: &Node, to: &Node) {
    let files = from.store.files(from.folder(), LOCAL_DEVICE).unwrap();
    let state = IndexState {
        index_id: 1,
        max_sequence: from.store.local_sequence(from.folder()).unwrap(),
    };
    to.store
        .apply_remote_index(to.folder(), from.device, &files, true, state)
        .unwrap();
}

async fn pull_from(to: &Node, from: &Node) -> PullReport {
    let report = to.engine.pull(&from.source()).await.unwrap();
    assert!(report.errors.is_empty(), "pull errors: {:?}", report.errors);
    report
}

async fn round(a: &Node, b: &Node) {
    a.engine.scan().await.unwrap();
    b.engine.scan().await.unwrap();
    announce(a, b);
    announce(b, a);
    pull_from(b, a).await;
    pull_from(a, b).await;
}

fn tree(root: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, rel)) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().into_string().unwrap();
            let child = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            if child == STATE_DIR || child == ".plazaignore" {
                continue;
            }
            let ft = entry.file_type().unwrap();
            if ft.is_symlink() {
                let target = fs::read_link(entry.path()).unwrap();
                out.insert(child, Some(format!("-> {}", target.display()).into_bytes()));
            } else if ft.is_dir() {
                out.insert(child.clone(), None);
                stack.push((entry.path(), child));
            } else {
                out.insert(child, Some(fs::read(entry.path()).unwrap()));
            }
        }
    }
    out
}

fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len)
        .map(|i| {
            u8::try_from(i % 256)
                .unwrap()
                .wrapping_mul(31)
                .wrapping_add(seed)
        })
        .collect()
}

#[cfg(unix)]
fn mode(p: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    fs::symlink_metadata(p).unwrap().permissions().mode() & 0o7777
}
