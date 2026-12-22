// SPDX-License-Identifier: AGPL-3.0-only
//! Running a node inside another process, such as the desktop app.

use std::path::PathBuf;

/// A node running in this process, reachable through its Control API.
#[derive(Debug)]
pub struct EmbeddedNode {
    /// Base URL of the Control API, for example `http://127.0.0.1:52811`.
    pub url: String,
    /// Bearer token for the Control API.
    pub token: String,
}

/// Why an embedded node could not start.
#[derive(Debug, thiserror::Error)]
pub enum EmbedError {
    /// The node failed to start.
    #[error("node failed to start: {0}")]
    Start(String),
}

/// Starts a node with its state in `state_dir` and serves its Control API on loopback.
pub async fn start(state_dir: PathBuf) -> Result<EmbeddedNode, EmbedError> {
    Err(EmbedError::Start(format!("not yet implemented for {}", state_dir.display())))
}
