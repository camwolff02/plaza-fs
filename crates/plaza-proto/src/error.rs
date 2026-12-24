// SPDX-License-Identifier: AGPL-3.0-only
//! The error type shared by every module of this crate.

use thiserror::Error;

/// Why a wire object failed to parse, verify or transfer.
#[derive(Debug, Error)]
pub enum ProtoError {
    /// The signature does not verify over the context and body.
    #[error("bad signature")]
    BadSignature,
    /// The signer is not the key the message names.
    #[error("wrong signer")]
    WrongSigner,
    /// The certificate is past its expiry time.
    #[error("expired")]
    Expired,
    /// Protobuf or text decoding failed.
    #[error("decode error: {0}")]
    Decode(String),
    /// An identifier is malformed or has a bad check character.
    #[error("invalid id: {0}")]
    InvalidId(String),
    /// A role is outside viewer, editor and manager, or unknown.
    #[error("invalid role")]
    InvalidRole,
    /// A key file or key bytes are malformed.
    #[error("invalid key: {0}")]
    InvalidKey(String),
    /// An access-list operation names a different folder.
    #[error("folder mismatch")]
    FolderMismatch,
    /// A claim names a grant the resolver does not know.
    #[error("unknown grant")]
    UnknownGrant,
    /// A frame length exceeds the limit.
    #[error("frame too large: {0} bytes")]
    FrameTooLarge(u64),
    /// The underlying stream or file failed, or ended mid-frame.
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, ProtoError>;
