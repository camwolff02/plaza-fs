// SPDX-License-Identifier: AGPL-3.0-only
//! Folder and device records kept as JSON.

use std::path::PathBuf;

use plaza_proto::ids::{DeviceId, FolderId, PersonaId};
use plaza_proto::v1;
use serde::{Deserialize, Serialize};

/// The default number of old versions kept per path.
pub const DEFAULT_VERSIONS_KEEP: u32 = 5;

/// How a folder exchanges changes (pxp-v1 `FolderKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FolderKind {
    /// Sends local changes and applies remote ones.
    SendReceive,
    /// Sends local changes and never applies remote ones.
    SendOnly,
    /// Applies remote changes; local changes are not announced as newer.
    ReceiveOnly,
    /// Syncs metadata; content is fetched when opened.
    OnDemand,
}

impl FolderKind {
    /// The wire enum.
    pub fn to_wire(self) -> v1::FolderKind {
        match self {
            Self::SendReceive => v1::FolderKind::SendReceive,
            Self::SendOnly => v1::FolderKind::SendOnly,
            Self::ReceiveOnly => v1::FolderKind::ReceiveOnly,
            Self::OnDemand => v1::FolderKind::OnDemand,
        }
    }

    /// Maps a wire enum.
    pub fn from_wire(kind: v1::FolderKind) -> Self {
        match kind {
            v1::FolderKind::SendReceive => Self::SendReceive,
            v1::FolderKind::SendOnly => Self::SendOnly,
            v1::FolderKind::ReceiveOnly => Self::ReceiveOnly,
            v1::FolderKind::OnDemand => Self::OnDemand,
        }
    }
}

/// Whether a folder applies single-writer leases (pxp-v1 `WriteMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WriteMode {
    /// Any editor may write any file.
    Open,
    /// A file has at most one writing device at a time.
    Leased,
}

impl WriteMode {
    /// The wire enum.
    pub fn to_wire(self) -> v1::WriteMode {
        match self {
            Self::Open => v1::WriteMode::Open,
            Self::Leased => v1::WriteMode::Leased,
        }
    }

    /// Maps a wire enum.
    pub fn from_wire(mode: v1::WriteMode) -> Self {
        match mode {
            v1::WriteMode::Open => Self::Open,
            v1::WriteMode::Leased => Self::Leased,
        }
    }
}

/// A folder this node keeps.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderRecord {
    /// The folder id.
    pub id: FolderId,
    /// The display label.
    pub label: String,
    /// The folder root on disk.
    pub path: PathBuf,
    /// How the folder exchanges changes.
    pub kind: FolderKind,
    /// Whether leases apply.
    pub write_mode: WriteMode,
    /// The encoded `Signed(FolderGenesis)`.
    pub genesis: Vec<u8>,
    /// The id of this node's index for the folder.
    pub local_index_id: u64,
    /// Old versions kept per path; zero disables versioning.
    pub versions_keep: u32,
    /// Whether sync is paused.
    pub paused: bool,
}

/// A device this node knows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceRecord {
    /// The device id.
    pub id: DeviceId,
    /// The device name from its certificate or the user.
    pub name: String,
    /// The persona that certified the device, when known.
    pub persona: Option<PersonaId>,
    /// The encoded `Signed(DeviceCertificate)`, when known.
    pub certificate: Option<Vec<u8>>,
    /// Transport addresses last seen.
    pub addresses: Vec<String>,
    /// Unix seconds of the last session.
    pub last_seen: i64,
}
