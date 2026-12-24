// SPDX-License-Identifier: AGPL-3.0-only
//! Running a node inside another process, such as the desktop app.

use std::path::PathBuf;

use crate::config::NodeConfig;
use crate::node::Node;

/// The device name a new embedded node starts with.
pub const DEFAULT_DEVICE_NAME: &str = "Plaza desktop";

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
///
/// A missing config is created with defaults. The node runs until the process exits.
/// Fails when the config is invalid or the node, network or Control API cannot start.
// REQ-API-001
pub async fn start(state_dir: PathBuf) -> Result<EmbeddedNode, EmbedError> {
    let fail = |e: &dyn std::fmt::Display| EmbedError::Start(e.to_string());
    let cfg = if NodeConfig::path(&state_dir).exists() {
        NodeConfig::load(&state_dir).map_err(|e| fail(&e))?
    } else {
        let cfg = NodeConfig::default_for(DEFAULT_DEVICE_NAME);
        cfg.save(&state_dir).map_err(|e| fail(&e))?;
        cfg
    };
    let node = Node::open(&state_dir, cfg).map_err(|e| fail(&e))?;
    node.start().await.map_err(|e| fail(&e))?;
    let handle = crate::control::serve(&node).await.map_err(|e| fail(&e))?;
    Ok(EmbeddedNode {
        url: handle.url,
        token: handle.token,
    })
}
