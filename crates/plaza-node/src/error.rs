// SPDX-License-Identifier: AGPL-3.0-only
//! The error type of the node and its mapping to Control API error codes.

use plaza_net::NetError;
use plaza_proto::ProtoError;
use plaza_store::StoreError;
use plaza_sync::{SourceError, SyncError};

use crate::config::ConfigError;
use crate::update::UpdateError;

/// The Control API error codes of control-v1 section 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCode {
    /// The request is malformed.
    BadRequest,
    /// The token is missing or wrong.
    Unauthorized,
    /// The caller's role does not allow the operation.
    Forbidden,
    /// The object does not exist.
    NotFound,
    /// The operation conflicts with the current state.
    Conflict,
    /// No peer has the content.
    Unavailable,
    /// Anything else.
    Internal,
}

impl ErrorCode {
    /// The code as it appears in an error body.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BadRequest => "bad_request",
            Self::Unauthorized => "unauthorized",
            Self::Forbidden => "forbidden",
            Self::NotFound => "not_found",
            Self::Conflict => "conflict",
            Self::Unavailable => "unavailable",
            Self::Internal => "internal",
        }
    }

    /// The HTTP status of the code.
    pub fn status(self) -> u16 {
        match self {
            Self::BadRequest => 400,
            Self::Unauthorized => 401,
            Self::Forbidden => 403,
            Self::NotFound => 404,
            Self::Conflict => 409,
            Self::Unavailable => 503,
            Self::Internal => 500,
        }
    }
}

/// Why a node operation failed.
#[derive(Debug, thiserror::Error)]
pub enum NodeError {
    /// The request names something malformed.
    #[error("bad request: {0}")]
    BadRequest(String),
    /// The local persona lacks the role the operation needs.
    #[error("forbidden: {0}")]
    Forbidden(String),
    /// The folder, file, device or grant does not exist.
    #[error("not found: {0}")]
    NotFound(String),
    /// The operation conflicts with the current state, such as a held lease.
    #[error("conflict: {0}")]
    Conflict(String),
    /// No connected peer has the content.
    #[error("unavailable: {0}")]
    Unavailable(String),
    /// The node is not started, or is stopping.
    #[error("node is not running")]
    NotRunning,
    /// The configuration is invalid or could not be saved.
    #[error("config: {0}")]
    Config(#[from] ConfigError),
    /// The index store failed.
    #[error("store: {0}")]
    Store(#[from] StoreError),
    /// The folder engine failed.
    #[error("sync: {0}")]
    Sync(#[from] SyncError),
    /// The network failed.
    #[error("network: {0}")]
    Net(#[from] NetError),
    /// A wire object failed to decode or verify.
    #[error("protocol: {0}")]
    Proto(#[from] ProtoError),
    /// An update step failed.
    #[error("update: {0}")]
    Update(#[from] UpdateError),
    /// A file operation on the state directory failed.
    #[error("{what}: {source}")]
    Io {
        /// What was being done.
        what: String,
        /// The cause.
        #[source]
        source: std::io::Error,
    },
    /// A blocking task panicked or was cancelled.
    #[error("task: {0}")]
    Join(#[from] tokio::task::JoinError),
    /// A JSON document could not be built or read.
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
}

impl NodeError {
    /// The Control API code for this error.
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::BadRequest(_) | Self::Config(_) | Self::Proto(_) => ErrorCode::BadRequest,
            Self::Forbidden(_) => ErrorCode::Forbidden,
            Self::NotFound(_) => ErrorCode::NotFound,
            Self::Conflict(_) => ErrorCode::Conflict,
            Self::Unavailable(_) | Self::Net(_) | Self::NotRunning => ErrorCode::Unavailable,
            Self::Sync(e) => sync_code(e),
            Self::Store(_) | Self::Update(_) | Self::Io { .. } | Self::Join(_) | Self::Json(_) => {
                ErrorCode::Internal
            }
        }
    }

    /// The text for a reader who already sees [`NodeError::code`], without that code again.
    pub fn message(&self) -> String {
        match self {
            Self::BadRequest(m)
            | Self::Forbidden(m)
            | Self::NotFound(m)
            | Self::Conflict(m)
            | Self::Unavailable(m) => m.clone(),
            Self::NotRunning
            | Self::Config(_)
            | Self::Store(_)
            | Self::Sync(_)
            | Self::Net(_)
            | Self::Proto(_)
            | Self::Update(_)
            | Self::Io { .. }
            | Self::Join(_)
            | Self::Json(_) => self.to_string(),
        }
    }

    pub(crate) fn io(what: impl Into<String>) -> impl FnOnce(std::io::Error) -> Self {
        let what = what.into();
        move |source| Self::Io { what, source }
    }
}

fn sync_code(e: &SyncError) -> ErrorCode {
    match e {
        SyncError::UnsafePath(_) | SyncError::SymlinkParent(_) | SyncError::Pattern { .. } => {
            ErrorCode::BadRequest
        }
        SyncError::NoSuchFile(_) | SyncError::UnknownFolder(_) => ErrorCode::NotFound,
        SyncError::LeaseNotHeld(_)
        | SyncError::Lease(_)
        | SyncError::LeaseContent(_)
        | SyncError::ChangedSinceScan(_) => ErrorCode::Conflict,
        SyncError::Source(SourceError::Unavailable | SourceError::Failed(_)) => {
            ErrorCode::Unavailable
        }
        SyncError::Source(SourceError::Forbidden) => ErrorCode::Forbidden,
        SyncError::Store(_)
        | SyncError::Io { .. }
        | SyncError::HashMismatch { .. }
        | SyncError::InvalidEntry { .. }
        | SyncError::VectorOverflow
        | SyncError::Proto(_)
        | SyncError::Watch(_)
        | SyncError::Join(_)
        | SyncError::Unsupported(_)
        | SyncError::Overflow(_) => ErrorCode::Internal,
    }
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, NodeError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_map_to_spec_statuses() {
        assert_eq!(NodeError::Forbidden("x".into()).code().status(), 403);
        assert_eq!(NodeError::Conflict("x".into()).code().as_str(), "conflict");
        let missing = NodeError::Sync(SyncError::NoSuchFile("a".into()));
        assert_eq!(missing.code(), ErrorCode::NotFound);
        let held = NodeError::Sync(SyncError::LeaseNotHeld("a".into()));
        assert_eq!(held.code().status(), 409);
    }

    #[test]
    fn message_does_not_repeat_the_code() {
        let e = NodeError::Forbidden("no write access".into());
        assert_eq!(e.message(), "no write access");
        assert_eq!(NodeError::NotRunning.message(), "node is not running");
    }
}
