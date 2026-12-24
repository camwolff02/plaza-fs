// SPDX-License-Identifier: AGPL-3.0-only
//! The objects of the Control API (control-v1 section 2), shared by the Node API.

use plaza_core::role::Role;
use plaza_store::{FolderKind, WriteMode};
use serde::{Deserialize, Serialize};

use crate::error::{NodeError, Result};

/// The node's identity and status (`System`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct System {
    /// This device's id.
    pub device_id: String,
    /// This device's name.
    pub device_name: String,
    /// The persona this device acts for.
    pub persona_id: String,
    /// The persona's display name.
    pub display_name: String,
    /// The software version.
    pub version: String,
    /// The installed release number.
    pub release_number: u64,
    /// Addresses peers can dial.
    pub addresses: Vec<String>,
    /// Seconds since the node started.
    pub uptime_s: u64,
    /// Whether fleet administration is on.
    pub fleet_enabled: bool,
}

/// One folder's settings and counters (`FolderSummary`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderSummary {
    /// The folder id.
    pub id: String,
    /// The display label.
    pub label: String,
    /// The folder root on disk.
    pub path: String,
    /// `send_receive`, `send_only`, `receive_only` or `on_demand`.
    pub kind: String,
    /// `open` or `leased`.
    pub write_mode: String,
    /// This persona's best role in the folder.
    pub role: String,
    /// `idle`, `scanning`, `syncing`, `paused` or `error`.
    pub state: String,
    /// Live local entries.
    pub local_files: u64,
    /// Live global entries.
    pub global_files: u64,
    /// Bytes in live global files.
    pub global_bytes: u64,
    /// Entries still to apply.
    pub need_files: u64,
    /// Bytes still to fetch.
    pub need_bytes: u64,
    /// Conflict copies.
    pub conflicts: u64,
    /// Grants in force, plus the owner.
    pub members: u64,
    /// Connected devices that share the folder.
    pub devices_connected: u64,
    /// Whether sync is paused.
    pub paused: bool,
    /// The last scan or pull error.
    pub last_error: Option<String>,
}

/// A folder summary with its members and devices (`GET /v1/folders/{id}`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderDetail {
    /// The summary fields.
    pub summary: FolderSummary,
    /// The grants in force.
    pub members: Vec<Member>,
    /// Devices of members.
    pub devices: Vec<DeviceSummary>,
}

impl FolderDetail {
    /// The JSON form: the summary with `members` replaced by the member list.
    ///
    /// Fails only if a field cannot be encoded.
    pub fn to_json(&self) -> Result<serde_json::Value> {
        let mut v = serde_json::to_value(&self.summary)?;
        if let Some(map) = v.as_object_mut() {
            map.insert("members".into(), serde_json::to_value(&self.members)?);
            map.insert("devices".into(), serde_json::to_value(&self.devices)?);
        }
        Ok(v)
    }
}

/// One grant in force (`Member`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    /// The persona, or the invitation key of an unclaimed invite.
    pub persona_id: String,
    /// The persona's display name, when known.
    pub display_name: String,
    /// The granted role.
    pub role: String,
    /// The path prefix the grant covers.
    pub path_prefix: String,
    /// The grant or claim op id; empty for the owner.
    pub op_id: String,
    /// Unix seconds; 0 means never.
    pub expires_at: i64,
    /// Whether the grant waits for a claim.
    pub invite: bool,
    /// Whether the member is this persona.
    pub me: bool,
}

/// The lease of a file in a leased folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaseView {
    /// The holder device, empty when released.
    pub holder_device: String,
    /// The holder device's name, when known.
    pub holder_name: String,
    /// Whether this device holds it.
    pub me: bool,
    /// The lease epoch.
    pub epoch: u64,
}

/// One row of a directory listing (`Entry`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// The last path component.
    pub name: String,
    /// The folder-relative path.
    pub path: String,
    /// `file`, `directory` or `symlink`.
    pub kind: String,
    /// Content length in bytes.
    pub size: u64,
    /// Unix seconds of the last change.
    pub modified: i64,
    /// Whether the content is on this device.
    pub available: bool,
    /// Whether the name is a conflict copy.
    pub conflict: bool,
    /// The lease, in leased folders.
    pub lease: Option<LeaseView>,
}

/// A known device (`DeviceSummary`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceSummary {
    /// The device id.
    pub id: String,
    /// The device name.
    pub name: String,
    /// The persona that certified it, when known.
    pub persona_id: String,
    /// The persona's display name, when known.
    pub persona_name: String,
    /// Whether a session is up.
    pub connected: bool,
    /// Addresses last seen.
    pub addresses: Vec<String>,
    /// Unix seconds of the last session.
    pub last_seen: i64,
    /// Whether the device belongs to this persona.
    pub mine: bool,
}

/// One kept old version of a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionInfo {
    /// The version id to restore.
    pub id: String,
    /// Unix seconds when it was replaced.
    pub saved_at: i64,
    /// Content length in bytes.
    pub size: u64,
}

/// What an invitation offers, shown before joining.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvitationInfo {
    /// The folder label.
    pub folder_label: String,
    /// The inviter's display name.
    pub inviter_name: String,
    /// The inviter's device id.
    pub inviter_device: String,
    /// The offered role.
    pub role: String,
    /// The path prefix the grant covers.
    pub path_prefix: String,
    /// Unix seconds; 0 means never.
    pub expires_at: i64,
}

/// The result of a share.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShareResult {
    /// The new grant op id.
    pub op_id: String,
    /// The invitation text when the grant is to an invite key.
    pub invitation: Option<String>,
}

/// A code to enter on a new device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkCodeInfo {
    /// The code text.
    pub code: String,
    /// Unix seconds after which it is refused.
    pub expires_at: i64,
}

/// The kind of a folder as API text.
pub fn kind_text(kind: FolderKind) -> &'static str {
    match kind {
        FolderKind::SendReceive => "send_receive",
        FolderKind::SendOnly => "send_only",
        FolderKind::ReceiveOnly => "receive_only",
        FolderKind::OnDemand => "on_demand",
    }
}

/// Parses an API folder kind. Fails on an unknown word.
pub fn parse_kind(text: &str) -> Result<FolderKind> {
    match text {
        "send_receive" => Ok(FolderKind::SendReceive),
        "send_only" => Ok(FolderKind::SendOnly),
        "receive_only" => Ok(FolderKind::ReceiveOnly),
        "on_demand" => Ok(FolderKind::OnDemand),
        other => Err(NodeError::BadRequest(format!(
            "unknown folder kind {other:?}"
        ))),
    }
}

/// The write mode as API text.
pub fn mode_text(mode: WriteMode) -> &'static str {
    match mode {
        WriteMode::Open => "open",
        WriteMode::Leased => "leased",
    }
}

/// Parses an API write mode. Fails on an unknown word.
pub fn parse_mode(text: &str) -> Result<WriteMode> {
    match text {
        "open" => Ok(WriteMode::Open),
        "leased" => Ok(WriteMode::Leased),
        other => Err(NodeError::BadRequest(format!(
            "unknown write mode {other:?}"
        ))),
    }
}

/// A role as API text.
pub fn role_text(role: Role) -> &'static str {
    match role {
        Role::None => "none",
        Role::Viewer => "viewer",
        Role::Editor => "editor",
        Role::Manager => "manager",
        Role::Owner => "owner",
    }
}

/// Parses a grantable role. Fails on anything but viewer, editor or manager.
pub fn parse_grant_role(text: &str) -> Result<Role> {
    match text {
        "viewer" => Ok(Role::Viewer),
        "editor" => Ok(Role::Editor),
        "manager" => Ok(Role::Manager),
        other => Err(NodeError::BadRequest(format!(
            "role {other:?} cannot be granted"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_round_trip_and_owner_is_not_grantable() {
        for k in [
            FolderKind::SendReceive,
            FolderKind::SendOnly,
            FolderKind::ReceiveOnly,
            FolderKind::OnDemand,
        ] {
            assert_eq!(parse_kind(kind_text(k)).unwrap(), k);
        }
        for m in [WriteMode::Open, WriteMode::Leased] {
            assert_eq!(parse_mode(mode_text(m)).unwrap(), m);
        }
        assert!(parse_grant_role("owner").is_err());
        assert_eq!(parse_grant_role("editor").unwrap(), Role::Editor);
        assert!(parse_kind("mirror").is_err());
    }
}
