//! Filesystem scanning and conflict-preserving reconciliation for the two-peer MVP.

use crate::{ContentId, RelativePath};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::error::Error;
use std::fmt::{Display, Formatter};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
const STATE_DIRECTORY: &str = ".plaza";
const STATE_FILE: &str = "sync-state.json";
const INCOMING_DIRECTORY: &str = "incoming";
#[cfg(any(target_os = "linux", target_os = "macos"))]
const ENOSPC_OS_ERROR: i32 = 28;

pub(crate) fn is_storage_full(error: &std::io::Error) -> bool {
    if error.kind() == std::io::ErrorKind::StorageFull {
        return true;
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        error.raw_os_error() == Some(ENOSPC_OS_ERROR)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        false
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum FolderError {
    InvalidRoot,
    InvalidPath,
    InvalidName,
    UnsupportedFileType,
    FileTooLarge,
    DigestMismatch,
    SizeMismatch,
    UnsupportedDeletion,
    ConflictExists,
    StateMissing,
    Io(String),
    StorageFull(String),
    Serialization(String),
}

impl Display for FolderError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidRoot => write!(f, "sync root must be a directory"),
            Self::InvalidPath => write!(f, "path is outside the sync root"),
            Self::InvalidName => write!(f, "path name is not valid UTF-8"),
            Self::UnsupportedFileType => {
                write!(f, "only regular files and directories are supported")
            }
            Self::FileTooLarge => write!(f, "file exceeds the configured transfer limit"),
            Self::DigestMismatch => write!(f, "received bytes do not match the expected digest"),
            Self::SizeMismatch => write!(f, "received bytes do not match the expected size"),
            Self::UnsupportedDeletion => {
                write!(f, "deletion propagation is not supported by the MVP")
            }
            Self::ConflictExists => write!(f, "conflict destination already exists"),
            Self::StateMissing => write!(f, "no synchronized base snapshot exists"),
            Self::Io(reason) => write!(f, "filesystem error: {reason}"),
            Self::StorageFull(reason) => write!(
                f,
                "disk is full. Free space on this device and try again. Details: {reason}"
            ),
            Self::Serialization(reason) => write!(f, "state serialization error: {reason}"),
        }
    }
}

impl Error for FolderError {}

impl From<std::io::Error> for FolderError {
    fn from(error: std::io::Error) -> Self {
        if is_storage_full(&error) {
            Self::StorageFull(error.to_string())
        } else {
            Self::Io(error.to_string())
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SnapshotEntry {
    pub path: RelativePath,
    pub content: ContentId,
    pub size: u64,
    pub modified_at_nanos: u128,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct FolderSnapshot {
    pub entries: Vec<SnapshotEntry>,
}

impl FolderSnapshot {
    pub fn entry(&self, path: &RelativePath) -> Option<&SnapshotEntry> {
        self.entries.iter().find(|entry| entry.path == *path)
    }

    fn paths(&self) -> BTreeSet<RelativePath> {
        self.entries
            .iter()
            .map(|entry| entry.path.clone())
            .collect()
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct FolderSyncState {
    pub base: FolderSnapshot,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReconcileAction {
    Upload {
        path: RelativePath,
    },
    Download {
        path: RelativePath,
        entry: SnapshotEntry,
    },
    ConflictDownload {
        path: RelativePath,
        conflict_path: RelativePath,
        entry: SnapshotEntry,
    },
}

pub fn snapshot(root: &Path, max_file_bytes: u64) -> Result<FolderSnapshot, FolderError> {
    let span = tracing::info_span!(
        "plaza.snapshot",
        files = tracing::field::Empty,
        outcome = tracing::field::Empty
    );
    let _entered = span.enter();
    let metadata = fs::symlink_metadata(root)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(FolderError::InvalidRoot);
    }
    let mut entries = Vec::new();
    scan_directory(root, Path::new(""), max_file_bytes, &mut entries)?;
    entries.sort_by(|left, right| left.path.cmp(&right.path));
    let snapshot = FolderSnapshot { entries };
    span.record("files", snapshot.entries.len());
    span.record("outcome", "ok");
    Ok(snapshot)
}

pub fn load_state(root: &Path) -> Result<FolderSyncState, FolderError> {
    let path = state_path(root)?;
    let bytes = fs::read(path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            FolderError::StateMissing
        } else {
            FolderError::from(error)
        }
    })?;
    serde_json::from_slice(&bytes).map_err(|error| FolderError::Serialization(error.to_string()))
}

pub fn save_state(root: &Path, state: &FolderSyncState) -> Result<(), FolderError> {
    validate_root(root)?;
    let directory = root.join(STATE_DIRECTORY);
    ensure_directory(&directory)?;
    let bytes =
        serde_json::to_vec(state).map_err(|error| FolderError::Serialization(error.to_string()))?;
    atomic_write(&directory, STATE_FILE, &bytes, true)?;
    Ok(())
}

pub fn reconcile(
    base: &FolderSnapshot,
    local: &FolderSnapshot,
    remote: &FolderSnapshot,
    remote_device_id: &str,
) -> Result<Vec<ReconcileAction>, FolderError> {
    let mut paths = base.paths();
    paths.extend(local.paths());
    paths.extend(remote.paths());
    let mut actions = Vec::new();
    for path in paths {
        let base_entry = base.entry(&path);
        let local_entry = local.entry(&path);
        let remote_entry = remote.entry(&path);
        let local_changed = content_changed(local_entry, base_entry);
        let remote_changed = content_changed(remote_entry, base_entry);
        match (local_changed, remote_changed) {
            (false, false) => {}
            (false, true) => {
                let entry = required_entry(remote_entry)?;
                actions.push(ReconcileAction::Download { path, entry });
            }
            (true, false) => {
                required_entry(local_entry)?;
                actions.push(ReconcileAction::Upload { path });
            }
            (true, true) => match (local_entry, remote_entry) {
                (Some(local), Some(remote)) if local.content == remote.content => {}
                (Some(_), Some(remote)) => {
                    let conflict_path = conflict_path(&path, remote_device_id, &remote.content)?;
                    actions.push(ReconcileAction::ConflictDownload {
                        path,
                        conflict_path,
                        entry: remote.clone(),
                    });
                }
                _ => return Err(FolderError::UnsupportedDeletion),
            },
        }
    }
    Ok(actions)
}

pub fn install_received(
    root: &Path,
    destination: &RelativePath,
    expected: &SnapshotEntry,
    bytes: &[u8],
    replace: bool,
) -> Result<(), FolderError> {
    validate_root(root)?;
    let destination = canonical_relative(destination)?;
    let _ = canonical_relative(&expected.path)?;
    let received_size = u64::try_from(bytes.len()).map_err(|_| FolderError::FileTooLarge)?;
    if received_size != expected.size {
        return Err(FolderError::SizeMismatch);
    }
    if digest(bytes)? != expected.content {
        return Err(FolderError::DigestMismatch);
    }
    let destination_path = rooted_path(root, &destination)?;
    let parent = destination_path.parent().ok_or(FolderError::InvalidPath)?;
    ensure_directory_chain(root, parent)?;
    if !replace && destination_path.exists() {
        return Err(FolderError::ConflictExists);
    }
    let incoming = root.join(STATE_DIRECTORY).join(INCOMING_DIRECTORY);
    ensure_directory(&root.join(STATE_DIRECTORY))?;
    ensure_directory(&incoming)?;
    let staging_name = format!("{}.part", expected.content.as_str());
    let staging = incoming.join(staging_name);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staging)
        .map_err(FolderError::from)?;
    let write_result = file.write_all(bytes).and_then(|_| file.sync_all());
    if let Err(error) = write_result {
        let _ = fs::remove_file(&staging);
        return Err(FolderError::from(error));
    }
    if !replace && destination_path.exists() {
        let _ = fs::remove_file(&staging);
        return Err(FolderError::ConflictExists);
    }
    fs::rename(staging, destination_path)?;
    Ok(())
}

pub fn conflict_path(
    path: &RelativePath,
    remote_device_id: &str,
    content: &ContentId,
) -> Result<RelativePath, FolderError> {
    let device = remote_device_id
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .take(12)
        .collect::<String>();
    if device.is_empty() {
        return Err(FolderError::InvalidPath);
    }
    let digest_prefix = content.as_str().chars().take(12).collect::<String>();
    RelativePath::new(format!(
        "{path}.plaza-conflict-{device}-{digest_prefix}",
        path = path.as_str()
    ))
    .map_err(|_| FolderError::InvalidPath)
}

fn scan_directory(
    root: &Path,
    relative: &Path,
    max_file_bytes: u64,
    entries: &mut Vec<SnapshotEntry>,
) -> Result<(), FolderError> {
    let directory = root.join(relative);
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_str().ok_or(FolderError::InvalidName)?;
        if relative.as_os_str().is_empty() && name == STATE_DIRECTORY {
            continue;
        }
        let child_relative = relative.join(name);
        let child = root.join(&child_relative);
        let metadata = fs::symlink_metadata(&child)?;
        if metadata.file_type().is_symlink() {
            return Err(FolderError::UnsupportedFileType);
        }
        if metadata.is_dir() {
            scan_directory(root, &child_relative, max_file_bytes, entries)?;
        } else if metadata.is_file() {
            let size = metadata.len();
            if size > max_file_bytes {
                return Err(FolderError::FileTooLarge);
            }
            let relative = child_relative.to_str().ok_or(FolderError::InvalidName)?;
            let path =
                RelativePath::new(relative.to_owned()).map_err(|_| FolderError::InvalidPath)?;
            entries.push(SnapshotEntry {
                path,
                content: digest_file(&child)?,
                size,
                modified_at_nanos: modified_at(&metadata)?,
            });
        } else {
            return Err(FolderError::UnsupportedFileType);
        }
    }
    Ok(())
}

fn digest_file(path: &Path) -> Result<ContentId, FolderError> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buffer = [0_u8; 8192];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    ContentId::new(hasher.finalize().to_hex().to_string()).map_err(|_| FolderError::InvalidPath)
}

fn digest(bytes: &[u8]) -> Result<ContentId, FolderError> {
    ContentId::new(blake3::hash(bytes).to_hex().to_string()).map_err(|_| FolderError::InvalidPath)
}

fn modified_at(metadata: &fs::Metadata) -> Result<u128, FolderError> {
    metadata
        .modified()?
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .map_err(|error| FolderError::Io(error.to_string()))
}

fn required_entry(entry: Option<&SnapshotEntry>) -> Result<SnapshotEntry, FolderError> {
    entry.cloned().ok_or(FolderError::UnsupportedDeletion)
}

fn content_changed(left: Option<&SnapshotEntry>, right: Option<&SnapshotEntry>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left.content != right.content || left.size != right.size,
        (None, None) => false,
        _ => true,
    }
}

fn validate_root(root: &Path) -> Result<(), FolderError> {
    let metadata = fs::symlink_metadata(root)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(FolderError::InvalidRoot);
    }
    Ok(())
}

fn rooted_path(root: &Path, relative: &RelativePath) -> Result<PathBuf, FolderError> {
    validate_root(root)?;
    let relative = canonical_relative(relative)?;
    Ok(root.join(relative.as_str()))
}

fn canonical_relative(path: &RelativePath) -> Result<RelativePath, FolderError> {
    RelativePath::new(path.as_str().to_owned()).map_err(|_| FolderError::InvalidPath)
}

fn ensure_directory(directory: &Path) -> Result<(), FolderError> {
    if directory.exists() {
        let metadata = fs::symlink_metadata(directory)?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(FolderError::InvalidPath);
        }
        return Ok(());
    }
    fs::create_dir(directory)?;
    Ok(())
}

fn ensure_directory_chain(root: &Path, destination: &Path) -> Result<(), FolderError> {
    let relative = destination
        .strip_prefix(root)
        .map_err(|_| FolderError::InvalidPath)?;
    let mut current = root.to_path_buf();
    for component in relative.components() {
        current.push(component.as_os_str());
        ensure_directory(&current)?;
    }
    Ok(())
}

fn state_path(root: &Path) -> Result<PathBuf, FolderError> {
    validate_root(root)?;
    Ok(root.join(STATE_DIRECTORY).join(STATE_FILE))
}

fn atomic_write(
    directory: &Path,
    name: &str,
    bytes: &[u8],
    replace: bool,
) -> Result<(), FolderError> {
    let tick = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| FolderError::Io(error.to_string()))?
        .as_nanos();
    let staging = directory.join(format!(".{name}.{tick}.part"));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staging)?;
    let write_result = file.write_all(bytes).and_then(|_| file.sync_all());
    if let Err(error) = write_result {
        let _ = fs::remove_file(&staging);
        return Err(FolderError::from(error));
    }
    let destination = directory.join(name);
    if !replace && destination.exists() {
        let _ = fs::remove_file(&staging);
        return Err(FolderError::ConflictExists);
    }
    fs::rename(staging, destination)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn storage_full_error_gives_recovery_guidance() {
        let error = FolderError::from(std::io::Error::new(
            std::io::ErrorKind::StorageFull,
            "simulated storage exhaustion",
        ));
        let message = error.to_string();

        assert!(message.contains("disk is full"));
        assert!(message.contains("Free space on this device and try again"));
        assert!(message.contains("simulated storage exhaustion"));
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn enospc_os_error_is_classified_as_storage_full() {
        let error = std::io::Error::from_raw_os_error(ENOSPC_OS_ERROR);
        assert!(is_storage_full(&error));

        let message = FolderError::from(error).to_string();
        assert!(message.contains("disk is full"));
    }

    fn temp_root(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("plaza-folder-sync-{label}-{nanos}"));
        fs::create_dir(&root).expect("create root");
        root
    }

    fn write(root: &Path, path: &str, bytes: &[u8]) {
        let target = root.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).expect("create parent");
        }
        fs::write(target, bytes).expect("write fixture");
    }

    fn entry(snapshot: &FolderSnapshot, name: &str) -> SnapshotEntry {
        let path = RelativePath::new(name).expect("path");
        snapshot.entry(&path).expect("entry").clone()
    }

    #[test]
    fn snapshot_excludes_internal_state_and_persists_base() {
        let root = temp_root("state");
        write(&root, "notes/a.txt", b"alpha");
        write(&root, ".plaza/ignored.txt", b"private");
        let first = snapshot(&root, DEFAULT_MAX_FILE_BYTES).expect("snapshot");
        assert_eq!(first.entries.len(), 1);
        save_state(
            &root,
            &FolderSyncState {
                base: first.clone(),
            },
        )
        .expect("save state");
        assert_eq!(load_state(&root).expect("load state").base, first);
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn reconciliation_downloads_one_way_change() {
        let local_root = temp_root("local");
        let remote_root = temp_root("remote");
        write(&local_root, "note.txt", b"first");
        let base = snapshot(&local_root, DEFAULT_MAX_FILE_BYTES).expect("base");
        write(&remote_root, "note.txt", b"second");
        let local = snapshot(&local_root, DEFAULT_MAX_FILE_BYTES).expect("local");
        let remote = snapshot(&remote_root, DEFAULT_MAX_FILE_BYTES).expect("remote");
        let plan = reconcile(&base, &local, &remote, "remote-device").expect("plan");
        assert_eq!(plan.len(), 1);
        assert!(matches!(
            plan.first(),
            Some(ReconcileAction::Download { .. })
        ));
        fs::remove_dir_all(local_root).expect("cleanup local");
        fs::remove_dir_all(remote_root).expect("cleanup remote");
    }

    #[test]
    fn reconciliation_preserves_concurrent_conflict() {
        let local_root = temp_root("conflict-local");
        let remote_root = temp_root("conflict-remote");
        write(&local_root, "note.txt", b"base");
        write(&remote_root, "note.txt", b"base");
        let base = snapshot(&local_root, DEFAULT_MAX_FILE_BYTES).expect("base");
        std::thread::sleep(Duration::from_millis(1));
        write(&local_root, "note.txt", b"local");
        write(&remote_root, "note.txt", b"remote");
        let local = snapshot(&local_root, DEFAULT_MAX_FILE_BYTES).expect("local");
        let remote = snapshot(&remote_root, DEFAULT_MAX_FILE_BYTES).expect("remote");
        let plan = reconcile(&base, &local, &remote, "remote-device").expect("plan");
        assert!(matches!(
            plan.first(),
            Some(ReconcileAction::ConflictDownload { .. })
        ));
        fs::remove_dir_all(local_root).expect("cleanup local");
        fs::remove_dir_all(remote_root).expect("cleanup remote");
    }

    #[test]
    fn receive_rejects_corrupt_bytes_and_keeps_destination_absent() {
        let root = temp_root("corrupt");
        write(&root, "remote.txt", b"expected");
        let source = snapshot(&root, DEFAULT_MAX_FILE_BYTES).expect("source");
        let expected = entry(&source, "remote.txt");
        let destination = RelativePath::new("nested/remote.txt").expect("path");
        assert_eq!(
            install_received(&root, &destination, &expected, b"corrupt", true),
            Err(FolderError::SizeMismatch)
        );
        assert!(!root.join("nested/remote.txt").exists());
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn receive_installs_conflict_copy_without_overwriting_local_file() {
        let root = temp_root("install-conflict");
        write(&root, "note.txt", b"local");
        let source_root = temp_root("install-conflict-source");
        write(&source_root, "note.txt", b"remote");
        let source = snapshot(&source_root, DEFAULT_MAX_FILE_BYTES).expect("source");
        let expected = entry(&source, "note.txt");
        let original = RelativePath::new("note.txt").expect("path");
        let conflict =
            conflict_path(&original, "remote-device", &expected.content).expect("conflict path");
        install_received(&root, &conflict, &expected, b"remote", false).expect("install conflict");
        assert_eq!(
            fs::read(root.join("note.txt")).expect("read local"),
            b"local"
        );
        assert_eq!(
            fs::read(root.join(conflict.as_str())).expect("read conflict"),
            b"remote"
        );
        fs::remove_dir_all(root).expect("cleanup root");
        fs::remove_dir_all(source_root).expect("cleanup source");
    }

    #[test]
    fn receive_rejects_traversal_and_absolute_paths_deserialized_from_json() {
        let root = temp_root("malicious-path");
        let destination = RelativePath::new("safe.txt").expect("destination");
        for path in ["../outside.txt", "/outside.txt", "./outside.txt", ""] {
            let encoded = format!(
                "{{\"path\":\"{path}\",\"content\":\"a\",\"size\":0,\"modified_at_nanos\":0}}"
            );
            let expected: SnapshotEntry = serde_json::from_str(&encoded).expect("deserialize");
            assert_eq!(
                install_received(&root, &destination, &expected, b"", true),
                Err(FolderError::InvalidPath)
            );
        }
        assert!(!root.join("safe.txt").exists());
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[cfg(unix)]
    #[test]
    fn snapshot_rejects_symlinks_and_receive_rejects_symlink_parent() {
        use std::os::unix::fs::symlink;

        let root = temp_root("symlink");
        write(&root, "source.txt", b"bytes");
        symlink(root.join("source.txt"), root.join("linked.txt")).expect("make file symlink");
        assert_eq!(
            snapshot(&root, DEFAULT_MAX_FILE_BYTES),
            Err(FolderError::UnsupportedFileType)
        );
        fs::remove_file(root.join("linked.txt")).expect("remove file symlink");
        let source = snapshot(&root, DEFAULT_MAX_FILE_BYTES).expect("source");
        let expected = entry(&source, "source.txt");
        symlink(root.join("source.txt"), root.join("parent")).expect("make directory symlink");
        let destination = RelativePath::new("parent/new.txt").expect("path");
        assert_eq!(
            install_received(&root, &destination, &expected, b"bytes", true),
            Err(FolderError::InvalidPath)
        );
        fs::remove_dir_all(root).expect("cleanup");
    }
}
