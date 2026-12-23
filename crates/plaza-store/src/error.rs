// SPDX-License-Identifier: AGPL-3.0-only
//! The error type of the store.

use plaza_proto::ids::FolderId;
use thiserror::Error;

/// Why a store operation failed.
#[derive(Debug, Error)]
pub enum StoreError {
    /// The redb database failed to open, read, write or commit.
    #[error("database: {0}")]
    Database(#[from] redb::Error),
    /// A JSON record could not be encoded or decoded.
    #[error("json record in table {table}: {source}")]
    Json {
        /// The table holding the record.
        table: &'static str,
        /// The serde error.
        #[source]
        source: serde_json::Error,
    },
    /// A protobuf record could not be decoded.
    #[error("protobuf record in table {table}: {source}")]
    Decode {
        /// The table holding the record.
        table: &'static str,
        /// The prost error.
        #[source]
        source: prost::DecodeError,
    },
    /// A key in a table does not have the layout the store writes.
    #[error("corrupt key in table {0}")]
    CorruptKey(&'static str),
    /// The local sequence counter of a folder is exhausted.
    #[error("sequence overflow in folder {0}")]
    SequenceOverflow(FolderId),
    /// A remote index was given for the reserved local device id.
    #[error("remote index uses the local device id")]
    LocalDeviceAsRemote,
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, StoreError>;

pub(crate) fn db<E: Into<redb::Error>>(e: E) -> StoreError {
    StoreError::Database(e.into())
}
