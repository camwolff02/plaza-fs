// SPDX-License-Identifier: AGPL-3.0-only
//! The error type of this crate.

use plaza_proto::ProtoError;
use plaza_proto::ids::DeviceId;
use thiserror::Error;

/// Why a network operation failed.
#[derive(Debug, Error)]
pub enum NetError {
    /// The configuration is invalid.
    #[error("invalid network config: {0}")]
    Config(String),
    /// The transport endpoint could not be created.
    #[error("cannot bind transport endpoint: {0}")]
    Bind(String),
    /// The transport identity differs from the device key.
    #[error("transport identity does not match the device key")]
    KeyMismatch,
    /// No hint, local entry or global entry gives an address for the device.
    #[error("no known address for device {0}")]
    NoAddress(DeviceId),
    /// The connection attempt failed or reached a device with another identity.
    #[error("connect to {device} failed: {reason}")]
    Connect {
        /// The device that was dialed.
        device: DeviceId,
        /// What went wrong.
        reason: String,
    },
    /// A step did not finish in time.
    #[error("{what} timed out")]
    Timeout {
        /// The step that timed out.
        what: &'static str,
    },
    /// The peer's first frame was not a Hello.
    #[error("peer did not start with a Hello frame")]
    ExpectedHello,
    /// The session ended; pending and later calls fail with this.
    #[error("session closed: {0}")]
    Closed(String),
    /// A request got no response in time.
    #[error("request {id} timed out")]
    RequestTimeout {
        /// The request id assigned by the session.
        id: u64,
    },
    /// A QUIC stream or connection operation failed.
    #[error("stream error: {0}")]
    Stream(String),
    /// A wire object failed to encode, decode or verify.
    #[error("protocol error: {0}")]
    Proto(#[from] ProtoError),
    /// A discovery server call failed.
    #[error("discovery server {url}: {reason}")]
    Discovery {
        /// The configured server URL.
        url: String,
        /// What went wrong.
        reason: String,
    },
    /// A socket operation failed.
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, NetError>;
