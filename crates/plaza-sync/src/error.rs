// SPDX-License-Identifier: AGPL-3.0-only
//! The error types of the folder engine.

use std::path::{Path, PathBuf};

use plaza_core::lease::LeaseError;
use plaza_proto::ProtoError;
use plaza_proto::ids::FolderId;
use plaza_store::StoreError;
use thiserror::Error;

/// Why a block source could not deliver a block.
#[derive(Debug, Error)]
pub enum SourceError {
    /// No connected peer has the block.
    #[error("block not available")]
    Unavailable,
    /// The peer refused the request.
    #[error("block request forbidden")]
    Forbidden,
    /// The peer or transport failed.
    #[error("block source failed: {0}")]
    Failed(String),
}

/// Why a folder operation failed.
#[derive(Debug, Error)]
pub enum SyncError {
    /// The index store failed.
    #[error("store: {0}")]
    Store(#[from] StoreError),
    /// A file system call failed.
    #[error("io at {path}: {source}")]
    Io {
        /// The path the call used.
        path: PathBuf,
        /// The OS error.
        #[source]
        source: std::io::Error,
    },
    /// A `.plazaignore` line is not a valid pattern.
    #[error("ignore pattern on line {line}: {source}")]
    Pattern {
        /// The 1-based line number.
        line: usize,
        /// The glob error.
        #[source]
        source: globset::Error,
    },
    /// A name is not a normalized folder path or is reserved.
    #[error("unsafe path {0:?}")]
    UnsafePath(String),
    /// A parent of the target is a symlink.
    #[error("symlinked parent under {0:?}")]
    SymlinkParent(String),
    /// A received block does not match its announced hash.
    #[error("block {index} of {name:?} failed hash verification")]
    HashMismatch {
        /// The file name.
        name: String,
        /// The block index.
        index: usize,
    },
    /// The block source failed.
    #[error("source: {0}")]
    Source(#[from] SourceError),
    /// An index entry is malformed.
    #[error("invalid entry {name:?}: {why}")]
    InvalidEntry {
        /// The file name.
        name: String,
        /// What is wrong.
        why: &'static str,
    },
    /// The file on disk changed since the last scan, so it was not overwritten.
    #[error("{0:?} changed since the last scan")]
    ChangedSinceScan(String),
    /// A version counter is exhausted.
    #[error("version vector overflow")]
    VectorOverflow,
    /// A signed object failed to verify or decode.
    #[error("proto: {0}")]
    Proto(#[from] ProtoError),
    /// The name has no entry.
    #[error("no such file {0:?}")]
    NoSuchFile(String),
    /// The local device does not hold the lease of the file.
    #[error("lease on {0:?} is held by another device")]
    LeaseNotHeld(String),
    /// A lease transfer does not follow the current lease.
    #[error("lease transfer refused: {0:?}")]
    Lease(LeaseError),
    /// A lease transfer names content the local device does not have.
    #[error("lease transfer for {0:?} names other content")]
    LeaseContent(String),
    /// The folder is not in the store or its genesis is invalid.
    #[error("folder {0} unknown or without a valid genesis")]
    UnknownFolder(FolderId),
    /// The file watcher failed.
    #[error("watcher: {0}")]
    Watch(#[from] notify::Error),
    /// A blocking task failed.
    #[error("task: {0}")]
    Join(#[from] tokio::task::JoinError),
    /// The operation is not supported on this platform.
    #[error("unsupported on this platform: {0}")]
    Unsupported(&'static str),
    /// A size or offset computation overflowed.
    #[error("arithmetic overflow in {0}")]
    Overflow(&'static str),
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, SyncError>;

pub(crate) fn io(path: &Path) -> impl FnOnce(std::io::Error) -> SyncError + '_ {
    move |source| SyncError::Io {
        path: path.to_path_buf(),
        source,
    }
}
