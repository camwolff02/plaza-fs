// SPDX-License-Identifier: AGPL-3.0-only
//! Helpers that run real Plaza nodes on loopback for the cluster tests in `tests/`.
//!
//! Each [`TestNode`] has its own state directory, relays off and local discovery off unless
//! asked. The tests bind UDP and TCP sockets, so they run only where binding is allowed.
// REQ-PRJ-004

use std::error::Error;
use std::future::Future;
use std::path::PathBuf;
use std::time::Duration;

use plaza_core::role::Role;
use plaza_node::config::{NodeConfig, RelaySetting};
use plaza_node::control::{self, ControlHandle};
use plaza_node::{FolderKind, Node, NodeOptions, WriteMode};
use plaza_proto::ids::FolderId;
use tempfile::TempDir;

/// The error type of the helpers.
pub type BoxError = Box<dyn Error + Send + Sync>;

/// How long a cluster test waits for a condition before it fails.
pub const DEADLINE: Duration = Duration::from_secs(20);

/// How long a test waits to show that something does not happen.
pub const QUIET: Duration = Duration::from_secs(3);

/// A started node with its Control API.
pub struct TestNode {
    /// The node.
    pub node: Node,
    /// The Control API address and token.
    pub control: ControlHandle,
    dir: TempDir,
}

impl TestNode {
    /// Starts a node named `name` with relays and local discovery off.
    ///
    /// Fails when the node or the Control API cannot start.
    pub async fn start(name: &str) -> Result<Self, BoxError> {
        Self::start_with(name, |_| {}, NodeOptions::default()).await
    }

    /// Starts a node after `edit` changes its default test configuration.
    ///
    /// Fails when the node or the Control API cannot start.
    pub async fn start_with(
        name: &str,
        edit: impl FnOnce(&mut NodeConfig),
        opts: NodeOptions,
    ) -> Result<Self, BoxError> {
        let dir = tempfile::tempdir()?;
        let mut cfg = NodeConfig::default_for(name);
        cfg.network.relay = RelaySetting::Word(RelaySetting::DISABLED.to_owned());
        cfg.network.local_discovery = false;
        cfg.control.port = 0;
        edit(&mut cfg);
        let node = Node::open_with(&dir.path().join("state"), cfg, opts)?;
        node.start().await?;
        let control = control::serve(&node).await?;
        Ok(Self { node, control, dir })
    }

    /// A directory for folder roots, beside the state directory.
    pub fn root(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// The node's direct transport addresses.
    pub fn addresses(&self) -> Vec<String> {
        self.node
            .net()
            .map(plaza_net::Net::addresses)
            .unwrap_or_default()
    }

    /// Tells this node where `other` is, so it dials it.
    ///
    /// Fails when the device record cannot be stored.
    pub fn know(&self, other: &Self) -> Result<(), BoxError> {
        self.node
            .add_device(other.node.device_id(), "peer", other.addresses())?;
        Ok(())
    }

    /// True when the folder on this node lists `path`.
    pub async fn has(&self, folder: FolderId, path: &str) -> bool {
        self.node
            .list(folder, "")
            .await
            .is_ok_and(|v| v.iter().any(|e| e.path == path))
    }

    /// Stops the node.
    pub async fn stop(&self) {
        self.node.stop().await;
    }
}

impl std::fmt::Debug for TestNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TestNode")
            .field("device", &self.node.device_id())
            .field("url", &self.control.url)
            .finish()
    }
}

/// A folder that `owner` created and `member` joined at `role` from an invitation.
#[derive(Debug)]
pub struct Shared {
    /// The folder id.
    pub folder: FolderId,
    /// The grant op of the invitation. A claim uses it up, so revoke the member's claim op instead.
    pub grant: plaza_proto::ids::OpId,
}

/// Creates folder `label` on `owner`, invites `member` at `role` and joins it.
///
/// Fails when any step of the share and join flow fails.
// REQ-SHR-001, REQ-SHR-007
pub async fn share_and_join(
    owner: &TestNode,
    member: &TestNode,
    role: Role,
    mode: WriteMode,
) -> Result<Shared, BoxError> {
    let created = owner
        .node
        .create_folder(
            "shared",
            &owner.root("owner"),
            FolderKind::SendReceive,
            mode,
        )
        .await?;
    let folder: FolderId = created.id.parse()?;
    let share = owner.node.share(folder, role, "", 0, None).await?;
    let invitation = share.invitation.ok_or("share returned no invitation")?;
    member
        .node
        .join(&invitation, &member.root("member"), FolderKind::SendReceive)
        .await?;
    owner.know(member)?;
    Ok(Shared {
        folder,
        grant: share.op_id.parse()?,
    })
}

/// Waits until `check` returns true or `deadline` passes, and returns the last result.
pub async fn wait_until<F, Fut>(deadline: Duration, mut check: F) -> bool
where
    F: FnMut() -> Fut,
    Fut: Future<Output = bool>,
{
    let end = tokio::time::Instant::now().checked_add(deadline);
    loop {
        if check().await {
            return true;
        }
        if end.is_none_or(|e| tokio::time::Instant::now() >= e) {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}
