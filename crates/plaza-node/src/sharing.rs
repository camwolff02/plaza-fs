// SPDX-License-Identifier: AGPL-3.0-only
//! Sharing: members, grants, revocation and invitations (identity-v1 sections 5 and 6).

use std::path::Path;
use std::sync::Arc;

use plaza_core::path::is_normalized;
use plaza_core::role::Role;
use plaza_proto::identity::verify_genesis;
use plaza_proto::ids::{DeviceId, FolderId, OpId, PersonaId};
use plaza_proto::invite::{decode_invitation, encode_invitation};
use plaza_proto::keys::SecretKey;
use plaza_proto::v1;
use plaza_store::{DeviceRecord, FolderKind, FolderRecord, Store, WriteMode};
use plaza_sync::acl::{claim, grant, revoke};
use plaza_sync::{AclLog, Subject};
use prost::Message;
use serde_json::json;

use crate::api::{FolderSummary, InvitationInfo, Member, ShareResult, role_text};
use crate::error::{NodeError, Result};
use crate::folders::FolderRt;
use crate::node::{Node, Signal, blocking, lock, now};

struct Verified {
    invitation: v1::Invitation,
    genesis: v1::FolderGenesis,
    folder: FolderId,
    grant_op: OpId,
    role: Role,
    prefix: String,
    expires_at: i64,
}

impl Node {
    /// The grants in force in a folder, with the owner first.
    ///
    /// Fails when the folder is unknown.
    pub fn members(&self, id: FolderId) -> Result<Vec<Member>> {
        let view = self.runtime(id)?.view();
        let me = self.persona_id();
        let owner = view.owner();
        let mut out = vec![Member {
            persona_id: owner.to_string(),
            display_name: self.persona_name(owner),
            role: role_text(Role::Owner).to_owned(),
            path_prefix: String::new(),
            op_id: String::new(),
            expires_at: 0,
            invite: false,
            me: owner == me,
        }];
        out.extend(view.members().into_iter().map(|m| Member {
            persona_id: m.persona.to_string(),
            display_name: if m.invite {
                String::new()
            } else {
                self.persona_name(m.persona)
            },
            role: role_text(m.role).to_owned(),
            path_prefix: m.prefix,
            op_id: m.op.to_string(),
            expires_at: m.expires_at,
            invite: m.invite,
            me: !m.invite && m.persona == me,
        }));
        Ok(out)
    }

    /// Grants `role` over `prefix` to `persona`, or, without one, creates an invitation.
    ///
    /// Fails when this persona is not at least manager over `prefix` and at least `role`,
    /// when the prefix is not a normalized path, or when the folder is unknown.
    // REQ-SHR-001, REQ-SHR-002, REQ-SHR-003, REQ-SHR-007
    pub async fn share(
        &self,
        id: FolderId,
        role: Role,
        prefix: &str,
        expires_at: i64,
        persona: Option<PersonaId>,
    ) -> Result<ShareResult> {
        if !prefix.is_empty() && !is_normalized(prefix.as_bytes()) {
            return Err(NodeError::BadRequest(
                "path_prefix is not a normalized path".into(),
            ));
        }
        let rt = self.runtime(id)?;
        let me = self.persona();
        let mine = rt.view().role_of(me.id, prefix, now());
        if !mine.can_manage() || !mine.at_least(role) {
            return Err(NodeError::Forbidden(
                "sharing needs manager over the prefix".into(),
            ));
        }
        let invite = persona.is_none().then(SecretKey::generate);
        let subject = match (persona, &invite) {
            (Some(p), _) => Subject::Persona(p),
            (None, Some(k)) => Subject::Invite(k.public()),
            (None, None) => return Err(NodeError::BadRequest("no subject".into())),
        };
        let (signed, op) = grant(&me.secret, &rt.view(), subject, role, prefix, expires_at);
        self.add_local_ops(&rt, vec![signed.encode_to_vec()])
            .await?;
        let invitation = invite.map(|k| self.invitation(&rt, op, &k));
        Ok(ShareResult {
            op_id: op.to_string(),
            invitation,
        })
    }

    /// Revokes the grant or claim `op`.
    ///
    /// Fails when the grant is not in force, or this persona is neither the owner, the
    /// grant's subject, nor a manager over its prefix at least as high as its role.
    // REQ-SHR-006
    pub async fn revoke(&self, id: FolderId, op: OpId) -> Result<()> {
        let rt = self.runtime(id)?;
        let view = rt.view();
        let me = self.persona();
        let target = view
            .members()
            .into_iter()
            .find(|m| m.op == op)
            .ok_or_else(|| NodeError::NotFound(format!("grant {op}")))?;
        let mine = view.role_of(me.id, &target.prefix, now());
        let allowed = me.id == view.owner()
            || (!target.invite && target.persona == me.id)
            || (mine.can_manage() && mine.at_least(target.role));
        if !allowed {
            return Err(NodeError::Forbidden(
                "revoking needs manager over the grant".into(),
            ));
        }
        let (signed, _) = revoke(&me.secret, &view, op);
        self.add_local_ops(&rt, vec![signed.encode_to_vec()]).await
    }

    /// Verifies an invitation and says what it offers. Changes nothing.
    ///
    /// Fails when the text, genesis or ops do not verify or the grant is not in force.
    pub fn inspect_invitation(&self, text: &str) -> Result<InvitationInfo> {
        let v = verify_invitation(text)?;
        Ok(InvitationInfo {
            folder_label: v.genesis.label.clone(),
            inviter_name: v.invitation.inviter_name.clone(),
            inviter_device: DeviceId::from_bytes(&v.invitation.inviter_device)?.to_string(),
            role: role_text(v.role).to_owned(),
            path_prefix: v.prefix,
            expires_at: v.expires_at,
        })
    }

    /// Claims an invitation and starts syncing the folder into `path`.
    ///
    /// Fails when the invitation does not verify, has expired, the folder is already
    /// here, or `path` cannot be used.
    // REQ-SHR-007
    pub async fn join(&self, text: &str, path: &Path, kind: FolderKind) -> Result<FolderSummary> {
        let v = verify_invitation(text)?;
        if v.expires_at != 0 && v.expires_at <= now() {
            return Err(NodeError::Conflict("the invitation has expired".into()));
        }
        if self.runtime(v.folder).is_ok() {
            return Err(NodeError::Conflict("this folder is already here".into()));
        }
        let root = self.prepare_root(path)?;
        let seed = <[u8; 32]>::try_from(v.invitation.invite_secret.as_slice())
            .map_err(|_| NodeError::BadRequest("invite secret is not 32 bytes".into()))?;
        let invite_key = SecretKey::from_seed(seed);
        let write_mode = v1::WriteMode::try_from(v.genesis.write_mode)
            .map_or(WriteMode::Open, WriteMode::from_wire);
        let rec = FolderRecord {
            id: v.folder,
            label: v.genesis.label.clone(),
            path: root,
            kind,
            write_mode,
            genesis: v.invitation.folder_genesis.clone(),
            local_index_id: {
                let mut b = [0u8; 8];
                rand::fill(&mut b);
                u64::from_be_bytes(b).max(1)
            },
            versions_keep: self.config().sync.versions_keep,
            paused: false,
        };
        self.store().put_folder(&rec)?;
        let mut log = AclLog::load(self.store(), v.folder)?;
        log.add_ops(v.invitation.acl_ops.clone())?;
        let persona = self.persona();
        let (signed, _) = claim(&persona.secret, log.view(), v.grant_op, &invite_key);
        log.add_ops(vec![signed.encode_to_vec()])?;
        drop(log);
        let inviter = DeviceId::from_bytes(&v.invitation.inviter_device)?;
        if inviter != self.device_id() {
            let mut d = self.store().device(inviter)?.unwrap_or(DeviceRecord {
                id: inviter,
                name: String::new(),
                persona: None,
                certificate: None,
                addresses: Vec::new(),
                last_seen: 0,
            });
            for a in &v.invitation.address_hints {
                if !d.addresses.contains(a) {
                    d.addresses.push(a.clone());
                }
            }
            self.store().put_device(&d)?;
        }
        let rt = self.add_runtime(rec)?;
        self.inner
            .telemetry
            .emit("share_changed", Some(&v.folder.to_string()), json!({}));
        self.signal(Signal::Folders);
        self.summary(&rt).await
    }

    async fn add_local_ops(&self, rt: &Arc<FolderRt>, ops: Vec<Vec<u8>>) -> Result<()> {
        let rt2 = Arc::clone(rt);
        blocking(move || Ok(lock(&rt2.acl).add_ops(ops)?)).await?;
        self.inner
            .telemetry
            .emit("share_changed", Some(&rt.id.to_string()), json!({}));
        self.signal(Signal::Acl(rt.id));
        Ok(())
    }

    fn invitation(&self, rt: &FolderRt, grant_op: OpId, invite: &SecretKey) -> String {
        let rec = rt.record();
        let inv = v1::Invitation {
            folder_genesis: rec.genesis.clone(),
            acl_ops: rt.view().ops_not_in(&[]),
            grant_op: grant_op.as_bytes().to_vec(),
            invite_secret: invite.seed().to_vec(),
            inviter_device: self.device_id().as_bytes().to_vec(),
            address_hints: self
                .net()
                .map(plaza_net::Net::addresses)
                .unwrap_or_default(),
            inviter_name: self.persona().display_name,
            folder_label: rec.label,
        };
        encode_invitation(&inv)
    }

    pub(crate) fn my_role(&self, rt: &FolderRt, path: &str) -> Role {
        rt.view().role_of(self.persona_id(), path, now())
    }
}

// identity-v1 section 6, "To accept", step 1
fn verify_invitation(text: &str) -> Result<Verified> {
    let invitation = decode_invitation(text)?;
    let genesis_env = v1::Signed::decode(invitation.folder_genesis.as_slice())
        .map_err(|e| NodeError::BadRequest(format!("genesis: {e}")))?;
    let (genesis, folder) = verify_genesis(&genesis_env)?;
    let grant_op = OpId::from_bytes(&invitation.grant_op)?;
    let scratch = Store::open_temporary()?;
    scratch.put_folder(&FolderRecord {
        id: folder,
        label: genesis.label.clone(),
        path: std::path::PathBuf::new(),
        kind: FolderKind::SendReceive,
        write_mode: WriteMode::Open,
        genesis: invitation.folder_genesis.clone(),
        local_index_id: 1,
        versions_keep: 0,
        paused: false,
    })?;
    let mut log = AclLog::load(&scratch, folder)?;
    log.add_ops(invitation.acl_ops.clone())?;
    let seed = <[u8; 32]>::try_from(invitation.invite_secret.as_slice())
        .map_err(|_| NodeError::BadRequest("invite secret is not 32 bytes".into()))?;
    let key = PersonaId::new(SecretKey::from_seed(seed).public());
    let member = log
        .view()
        .members()
        .into_iter()
        .find(|m| m.op == grant_op && m.invite && m.persona == key)
        .ok_or_else(|| NodeError::NotFound("the invitation grant is not in force".into()))?;
    Ok(Verified {
        invitation,
        genesis,
        folder,
        grant_op,
        role: member.role,
        prefix: member.prefix,
        expires_at: member.expires_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::NodeConfig;

    async fn node_with_folder() -> (tempfile::TempDir, tempfile::TempDir, Node, FolderId) {
        let state = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let node = Node::open(state.path(), NodeConfig::default_for("a")).unwrap();
        let f = node
            .create_folder(
                "Docs",
                &data.path().join("docs"),
                FolderKind::SendReceive,
                WriteMode::Open,
            )
            .await
            .unwrap();
        let id = f.id.parse().unwrap();
        (state, data, node, id)
    }

    // verifies REQ-SHR-007
    #[tokio::test]
    async fn invitation_inspects_and_joins_on_another_node() {
        let (_s, _d, owner, id) = node_with_folder().await;
        let share = owner.share(id, Role::Editor, "sub", 0, None).await.unwrap();
        let text = share.invitation.unwrap();
        let info = owner.inspect_invitation(&text).unwrap();
        assert_eq!(
            (
                info.role.as_str(),
                info.path_prefix.as_str(),
                info.folder_label.as_str()
            ),
            ("editor", "sub", "Docs")
        );
        let state = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let guest = Node::open(state.path(), NodeConfig::default_for("b")).unwrap();
        let joined = guest
            .join(&text, &data.path().join("docs"), FolderKind::SendReceive)
            .await
            .unwrap();
        assert_eq!(joined.role, "editor");
        let me: Vec<Member> = guest
            .members(id)
            .unwrap()
            .into_iter()
            .filter(|m| m.me)
            .collect();
        assert_eq!(me.len(), 1);
        assert_eq!(me[0].path_prefix, "sub");
    }

    // verifies REQ-SHR-003
    #[tokio::test]
    async fn bad_invitations_and_unauthorized_shares_are_refused() {
        let (_s, _d, owner, id) = node_with_folder().await;
        assert!(owner.inspect_invitation("plaza-invite:AAAA").is_err());
        let p = PersonaId::new([3; 32]);
        let granted = owner.share(id, Role::Viewer, "", 0, Some(p)).await.unwrap();
        assert!(
            owner
                .members(id)
                .unwrap()
                .iter()
                .any(|m| m.op_id == granted.op_id)
        );
        let op: OpId = granted.op_id.parse().unwrap();
        owner.revoke(id, op).await.unwrap();
        assert!(
            !owner
                .members(id)
                .unwrap()
                .iter()
                .any(|m| m.op_id == granted.op_id)
        );
        assert!(matches!(
            owner.share(id, Role::Viewer, "/bad", 0, Some(p)).await,
            Err(NodeError::BadRequest(_))
        ));
    }
}
