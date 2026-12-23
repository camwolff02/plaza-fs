// SPDX-License-Identifier: AGPL-3.0-only
//! The folder access-control log: verification, deterministic ordering and the fold.

use std::collections::{BTreeMap, BTreeSet};

use plaza_core::acl::{AclError, AclState, Op, OpBody, apply, role_of};
use plaza_core::role::Role;
use plaza_proto::convert::role_from_core;
use plaza_proto::identity::{claim_signature, decode_acl_op, make_acl_op, verify_genesis};
use plaza_proto::ids::{FolderId, OpId, PersonaId};
use plaza_proto::keys::SecretKey;
use plaza_proto::sign::envelope_id;
use plaza_proto::{ProtoError, v1};
use plaza_store::Store;
use prost::Message;

use crate::error::{Result, SyncError};
use crate::fsutil::now_unix;

/// The most ops [`AclLog`] holds while they wait for a parent or a claimed grant.
pub const MAX_PENDING_OPS: usize = 1024;

/// The most encoded bytes [`AclLog`] holds while ops wait for a parent or a claimed grant.
pub const MAX_PENDING_BYTES: usize = 4 * 1024 * 1024;

/// The subject of a new grant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    /// A persona public key.
    Persona(PersonaId),
    /// An invitation public key, redeemable by a claim.
    Invite([u8; 32]),
}

/// One grant in force.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    /// The persona, or the invitation key when `invite` is set.
    pub persona: PersonaId,
    /// The granted role.
    pub role: Role,
    /// The path prefix the grant covers; empty for the whole folder.
    pub prefix: String,
    /// The grant or claim op that created it.
    pub op: OpId,
    /// The persona that issued the grant.
    pub issuer: PersonaId,
    /// Unix seconds; zero means never.
    pub expires_at: i64,
    /// Whether the grant waits for a claim.
    pub invite: bool,
}

#[derive(Clone, Debug)]
struct Entry {
    encoded: Vec<u8>,
    parents: Vec<OpId>,
    op: Op,
    invite_key: Option<[u8; 32]>,
}

/// The evaluated access list of one folder.
#[derive(Clone, Debug)]
pub struct AclView {
    folder: FolderId,
    owner: PersonaId,
    state: AclState,
    ops: BTreeMap<OpId, Entry>,
    order: Vec<OpId>,
    rejected: BTreeMap<OpId, AclError>,
}

#[derive(Debug)]
struct Held {
    seq: u64,
    signed: v1::Signed,
    size: usize,
    decoded: Option<(Vec<OpId>, Op)>,
}

/// The access-control log of one folder, backed by the store.
#[derive(Debug)]
pub struct AclLog {
    store: Store,
    pending: BTreeMap<OpId, Held>,
    arrival: BTreeMap<u64, OpId>,
    pending_bytes: usize,
    next_seq: u64,
    view: AclView,
}

impl AclLog {
    /// Loads the folder's genesis and stored ops. Fails when the folder or its genesis is invalid.
    pub fn load(store: &Store, folder: FolderId) -> Result<Self> {
        let rec = store
            .folder(folder)?
            .ok_or(SyncError::UnknownFolder(folder))?;
        let genesis = v1::Signed::decode(rec.genesis.as_slice())
            .map_err(|_| SyncError::UnknownFolder(folder))?;
        let (g, id) = verify_genesis(&genesis)?;
        if id != folder {
            return Err(SyncError::UnknownFolder(folder));
        }
        let owner = PersonaId::from_bytes(&g.owner)?;
        let view = AclView {
            folder,
            owner,
            state: AclState::new(owner.to_key()),
            ops: BTreeMap::new(),
            order: Vec::new(),
            rejected: BTreeMap::new(),
        };
        let mut log = Self {
            store: store.clone(),
            pending: BTreeMap::new(),
            arrival: BTreeMap::new(),
            pending_bytes: 0,
            next_seq: 0,
            view,
        };
        let stored = store.acl_ops(folder)?;
        log.ingest(stored, false);
        log.view.refold();
        Ok(log)
    }

    /// The current evaluated view.
    pub fn view(&self) -> &AclView {
        &self.view
    }

    /// Verifies and adds encoded `Signed(AclOp)`s, in any order.
    ///
    /// Ops whose parents or claimed grant are missing wait and are retried on later calls;
    /// beyond [`MAX_PENDING_OPS`] ops or [`MAX_PENDING_BYTES`] bytes the oldest waiting op
    /// is dropped. Ops that fail verification, or that the fold skips as not authorized
    /// when they arrive, are dropped: they are neither stored nor sent to peers. Returns
    /// how many ops were added to the log. Fails when the store cannot be written.
    // REQ-SHR-001, REQ-SHR-003
    pub fn add_ops(&mut self, ops: Vec<Vec<u8>>) -> Result<usize> {
        let added = self.ingest(ops, true);
        for id in &added {
            if let Some(e) = self.view.ops.get(id) {
                self.store.put_acl_op(self.view.folder, *id, &e.encoded)?;
            }
        }
        Ok(added.len())
    }

    /// Ops waiting for a parent or a claimed grant.
    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    fn ingest(&mut self, ops: Vec<Vec<u8>>, from_peer: bool) -> Vec<OpId> {
        for bytes in ops {
            let Ok(signed) = v1::Signed::decode(bytes.as_slice()) else {
                continue;
            };
            let id = OpId::new(envelope_id(&signed));
            if self.view.ops.contains_key(&id) || self.pending.contains_key(&id) {
                continue;
            }
            match decode(&self.view, &signed) {
                Ok(decoded) => self.hold(id, signed, bytes.len(), decoded, from_peer),
                Err(error) => tracing::debug!(error = %error, "acl op dropped"),
            }
        }
        let mut added = Vec::new();
        loop {
            let mut progress = false;
            let ids: Vec<OpId> = self.arrival.values().copied().collect();
            for id in ids {
                let Some(held) = self.pending.get_mut(&id) else {
                    continue;
                };
                if held.decoded.is_none() {
                    match decode(&self.view, &held.signed) {
                        Ok(decoded) => held.decoded = decoded,
                        Err(error) => {
                            tracing::debug!(error = %error, "acl op dropped");
                            self.release(id);
                            continue;
                        }
                    }
                }
                let ready = held.decoded.as_ref().is_some_and(|(parents, _)| {
                    parents.iter().all(|p| self.view.ops.contains_key(p))
                });
                if !ready {
                    continue;
                }
                let Some(Held {
                    signed,
                    decoded: Some((parents, op)),
                    ..
                }) = self.release(id)
                else {
                    continue;
                };
                let invite_key = match &op.body {
                    OpBody::Grant {
                        subject,
                        invite: true,
                        ..
                    } => Some(*PersonaId::from_key(subject).as_bytes()),
                    OpBody::Grant { .. } | OpBody::Revoke { .. } | OpBody::Claim { .. } => None,
                };
                let entry = Entry {
                    encoded: signed.encode_to_vec(),
                    parents,
                    op,
                    invite_key,
                };
                if self.view.admit(id, entry, from_peer) {
                    added.push(id);
                    progress = true;
                }
            }
            if !progress {
                break;
            }
        }
        added
    }

    fn hold(
        &mut self,
        id: OpId,
        signed: v1::Signed,
        size: usize,
        decoded: Option<(Vec<OpId>, Op)>,
        bounded: bool,
    ) {
        self.next_seq = self.next_seq.saturating_add(1);
        let held = Held {
            seq: self.next_seq,
            signed,
            size,
            decoded,
        };
        self.pending.insert(id, held);
        self.arrival.insert(self.next_seq, id);
        self.pending_bytes = self.pending_bytes.saturating_add(size);
        while bounded
            && (self.pending.len() > MAX_PENDING_OPS || self.pending_bytes > MAX_PENDING_BYTES)
        {
            let Some(oldest) = self.arrival.values().next().copied() else {
                break;
            };
            tracing::debug!("acl op dropped: too many ops wait for a parent");
            self.release(oldest);
        }
    }

    fn release(&mut self, id: OpId) -> Option<Held> {
        let held = self.pending.remove(&id)?;
        self.arrival.remove(&held.seq);
        self.pending_bytes = self.pending_bytes.saturating_sub(held.size);
        Some(held)
    }
}

fn decode(
    view: &AclView,
    signed: &v1::Signed,
) -> std::result::Result<Option<(Vec<OpId>, Op)>, ProtoError> {
    let known = &view.ops;
    match decode_acl_op(signed, view.folder, &|g| {
        known.get(g).and_then(|e| e.invite_key)
    }) {
        Ok((_, parents, op)) => Ok(Some((parents, op))),
        Err(ProtoError::UnknownGrant) => Ok(None),
        Err(error) => Err(error),
    }
}

impl AclView {
    /// The folder.
    pub fn folder(&self) -> FolderId {
        self.folder
    }

    /// The owner persona from the genesis.
    pub fn owner(&self) -> PersonaId {
        self.owner
    }

    /// The best role `persona` holds over `path` at unix time `now`.
    pub fn role_of(&self, persona: PersonaId, path: &str, now: i64) -> Role {
        role_of(&self.state, persona.to_key(), path.as_bytes(), Some(now))
    }

    /// The grants in force, in fold order.
    pub fn members(&self) -> Vec<Member> {
        self.state
            .grants
            .iter()
            .map(|g| Member {
                persona: PersonaId::from_key(&g.subject),
                role: g.role,
                prefix: String::from_utf8_lossy(&g.prefix).into_owned(),
                op: OpId::from_key(&g.op),
                issuer: PersonaId::from_key(&g.issuer),
                expires_at: g.expires_at,
                invite: g.invite,
            })
            .collect()
    }

    /// Ops that no other op lists as a parent, sorted.
    pub fn heads(&self) -> Vec<OpId> {
        let parents: BTreeSet<&OpId> = self.ops.values().flat_map(|e| e.parents.iter()).collect();
        self.ops
            .keys()
            .filter(|id| !parents.contains(id))
            .copied()
            .collect()
    }

    /// Ops that were stored but changed nothing, with the reason.
    pub fn rejected(&self) -> Vec<(OpId, AclError)> {
        self.rejected.iter().map(|(id, e)| (*id, *e)).collect()
    }

    /// Encoded ops a peer with `their_heads` may lack, in fold order.
    ///
    /// When a head is unknown, every op is returned.
    pub fn ops_not_in(&self, their_heads: &[OpId]) -> Vec<Vec<u8>> {
        let mut have = BTreeSet::new();
        if their_heads.iter().all(|h| self.ops.contains_key(h)) {
            let mut stack: Vec<OpId> = their_heads.to_vec();
            while let Some(id) = stack.pop() {
                if have.insert(id)
                    && let Some(e) = self.ops.get(&id)
                {
                    stack.extend(e.parents.iter().copied());
                }
            }
        }
        self.order
            .iter()
            .filter(|id| !have.contains(*id))
            .filter_map(|id| self.ops.get(id).map(|e| e.encoded.clone()))
            .collect()
    }

    fn admit(&mut self, id: OpId, entry: Entry, authorize: bool) -> bool {
        self.ops.insert(id, entry);
        if !authorize {
            return true;
        }
        self.refold();
        if !self.rejected.contains_key(&id) {
            return true;
        }
        tracing::debug!("acl op dropped: not authorized");
        self.ops.remove(&id);
        self.refold();
        false
    }

    // REQ-SHR-003, REQ-SHR-004
    fn refold(&mut self) {
        let mut waiting: BTreeMap<OpId, usize> = BTreeMap::new();
        let mut children: BTreeMap<OpId, Vec<OpId>> = BTreeMap::new();
        for (id, e) in &self.ops {
            let parents: BTreeSet<&OpId> = e.parents.iter().collect();
            waiting.insert(*id, parents.len());
            for p in parents {
                children.entry(*p).or_default().push(*id);
            }
        }
        let mut ready: BTreeSet<(u8, OpId)> = BTreeSet::new();
        for (id, n) in &waiting {
            if *n == 0
                && let Some(e) = self.ops.get(id)
            {
                ready.insert((rank(&e.op), *id));
            }
        }
        let mut order = Vec::with_capacity(self.ops.len());
        while let Some((_, id)) = ready.pop_first() {
            order.push(id);
            for child in children.get(&id).into_iter().flatten() {
                if let Some(n) = waiting.get_mut(child) {
                    *n = n.saturating_sub(1);
                    if *n == 0
                        && let Some(e) = self.ops.get(child)
                    {
                        ready.insert((rank(&e.op), *child));
                    }
                }
            }
        }
        let mut state = AclState::new(self.owner.to_key());
        let mut rejected = BTreeMap::new();
        for id in &order {
            if let Some(e) = self.ops.get(id)
                && let Err(err) = apply(&mut state, &e.op)
            {
                rejected.insert(*id, err);
            }
        }
        self.state = state;
        self.order = order;
        self.rejected = rejected;
    }
}

fn rank(op: &Op) -> u8 {
    match op.body {
        OpBody::Revoke { .. } => 0,
        OpBody::Claim { .. } => 1,
        OpBody::Grant { .. } => 2,
    }
}

/// Signs a grant of `role` over `prefix` to `subject`, with the view's heads as parents.
pub fn grant(
    author: &SecretKey,
    view: &AclView,
    subject: Subject,
    role: Role,
    prefix: &str,
    expires_at: i64,
) -> (v1::Signed, OpId) {
    let kind = match subject {
        Subject::Persona(p) => v1::subject::Kind::Persona(p.as_bytes().to_vec()),
        Subject::Invite(k) => v1::subject::Kind::InviteKey(k.to_vec()),
    };
    let op = v1::acl_op::Op::Grant(v1::Grant {
        subject: Some(v1::Subject { kind: Some(kind) }),
        role: i32::from(role_from_core(role)),
        path_prefix: prefix.to_string(),
        expires_at,
    });
    make_acl_op(author, view.folder, &view.heads(), now_unix(), op)
}

/// Signs a revoke of the grant or claim `target`.
pub fn revoke(author: &SecretKey, view: &AclView, target: OpId) -> (v1::Signed, OpId) {
    let op = v1::acl_op::Op::Revoke(v1::Revoke {
        grant_op: target.as_bytes().to_vec(),
    });
    make_acl_op(author, view.folder, &view.heads(), now_unix(), op)
}

/// Signs a claim by `persona` of the invitation grant `grant_op`, using the invitation secret.
pub fn claim(
    persona: &SecretKey,
    view: &AclView,
    grant_op: OpId,
    invite_secret: &SecretKey,
) -> (v1::Signed, OpId) {
    let me = PersonaId::new(persona.public());
    let op = v1::acl_op::Op::Claim(v1::Claim {
        grant_op: grant_op.as_bytes().to_vec(),
        persona: me.as_bytes().to_vec(),
        invite_signature: claim_signature(invite_secret, grant_op, me),
    });
    make_acl_op(persona, view.folder, &view.heads(), now_unix(), op)
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::indexing_slicing,
        clippy::panic,
        clippy::as_conversions,
        clippy::arithmetic_side_effects,
        clippy::wildcard_enum_match_arm
    )]
    use plaza_proto::identity::create_folder;
    use plaza_store::{FolderKind, FolderRecord, WriteMode};

    use super::*;

    pub(crate) fn setup(owner: &SecretKey) -> (Store, FolderId) {
        let store = Store::open_temporary().unwrap();
        let (genesis, id) = create_folder(owner, "F", 1, v1::WriteMode::Open);
        store
            .put_folder(&FolderRecord {
                id,
                label: "F".into(),
                path: "/nonexistent".into(),
                kind: FolderKind::SendReceive,
                write_mode: WriteMode::Open,
                genesis: genesis.encode_to_vec(),
                local_index_id: 1,
                versions_keep: 0,
                paused: false,
            })
            .unwrap();
        (store, id)
    }

    fn enc(s: &v1::Signed) -> Vec<u8> {
        s.encode_to_vec()
    }

    fn pid(k: &SecretKey) -> PersonaId {
        PersonaId::new(k.public())
    }

    #[test]
    fn owner_grants_and_escalation_is_rejected() {
        // verifies REQ-SHR-001, REQ-SHR-003
        let owner = SecretKey::from_seed([1; 32]);
        let editor = SecretKey::from_seed([2; 32]);
        let x = SecretKey::from_seed([3; 32]);
        let (store, folder) = setup(&owner);
        let mut log = AclLog::load(&store, folder).unwrap();
        let (g, _) = grant(
            &owner,
            log.view(),
            Subject::Persona(pid(&editor)),
            Role::Editor,
            "",
            0,
        );
        assert_eq!(log.add_ops(vec![enc(&g)]).unwrap(), 1);
        assert_eq!(
            log.view().role_of(pid(&editor), "any/path", 0),
            Role::Editor
        );
        let (bad, bad_id) = grant(
            &editor,
            log.view(),
            Subject::Persona(pid(&x)),
            Role::Manager,
            "",
            0,
        );
        assert_eq!(log.add_ops(vec![enc(&bad)]).unwrap(), 0);
        assert_eq!(log.view().role_of(pid(&x), "", 0), Role::None);
        assert!(log.view().rejected().is_empty());
        assert!(!log.view().heads().contains(&bad_id));
        let reloaded = AclLog::load(&store, folder).unwrap();
        assert_eq!(reloaded.view().members(), log.view().members());
    }

    #[test]
    fn ops_the_fold_skips_are_not_stored_or_forwarded() {
        // verifies REQ-SHR-001, REQ-SHR-003
        let owner = SecretKey::from_seed([1; 32]);
        let stranger = SecretKey::from_seed([6; 32]);
        let (store, folder) = setup(&owner);
        let mut log = AclLog::load(&store, folder).unwrap();
        let (g, _) = grant(
            &owner,
            log.view(),
            Subject::Persona(PersonaId::new([7; 32])),
            Role::Viewer,
            "",
            0,
        );
        log.add_ops(vec![enc(&g)]).unwrap();
        let (forged, _) = grant(
            &stranger,
            log.view(),
            Subject::Persona(pid(&stranger)),
            Role::Manager,
            "",
            0,
        );
        assert_eq!(log.add_ops(vec![enc(&forged)]).unwrap(), 0);
        assert_eq!(store.acl_ops(folder).unwrap(), vec![enc(&g)]);
        assert_eq!(log.view().ops_not_in(&[]), vec![enc(&g)]);
        assert_eq!(log.pending(), 0);
    }

    #[test]
    fn waiting_ops_are_bounded_and_the_oldest_is_dropped() {
        let owner = SecretKey::from_seed([1; 32]);
        let (store, folder) = setup(&owner);
        let mut log = AclLog::load(&store, folder).unwrap();
        let (parent, parent_id) = grant(
            &owner,
            log.view(),
            Subject::Persona(PersonaId::new([7; 32])),
            Role::Viewer,
            "",
            0,
        );
        let viewer = |n: u8| {
            v1::acl_op::Op::Grant(v1::Grant {
                subject: Some(v1::Subject {
                    kind: Some(v1::subject::Kind::Persona(vec![n; 32])),
                }),
                role: i32::from(role_from_core(Role::Viewer)),
                path_prefix: String::new(),
                expires_at: 0,
            })
        };
        let (child, _) = make_acl_op(&owner, folder, &[parent_id], 1, viewer(8));
        log.add_ops(vec![enc(&child)]).unwrap();
        let unknown = [OpId::new([9; 32])];
        let filler: Vec<Vec<u8>> = (0..MAX_PENDING_OPS)
            .map(|i| {
                enc(&make_acl_op(
                    &owner,
                    folder,
                    &unknown,
                    i64::try_from(i).unwrap(),
                    viewer(10),
                )
                .0)
            })
            .collect();
        log.add_ops(filler).unwrap();
        assert_eq!(log.pending(), MAX_PENDING_OPS);
        assert_eq!(
            log.add_ops(vec![enc(&parent)]).unwrap(),
            1,
            "the child was dropped"
        );
    }

    #[test]
    fn manager_revokes_editor() {
        let owner = SecretKey::from_seed([1; 32]);
        let manager = SecretKey::from_seed([2; 32]);
        let editor = SecretKey::from_seed([3; 32]);
        let (store, folder) = setup(&owner);
        let mut log = AclLog::load(&store, folder).unwrap();
        let (m, _) = grant(
            &owner,
            log.view(),
            Subject::Persona(pid(&manager)),
            Role::Manager,
            "",
            0,
        );
        log.add_ops(vec![enc(&m)]).unwrap();
        let (e, e_id) = grant(
            &manager,
            log.view(),
            Subject::Persona(pid(&editor)),
            Role::Editor,
            "docs",
            0,
        );
        log.add_ops(vec![enc(&e)]).unwrap();
        assert_eq!(log.view().role_of(pid(&editor), "docs/a", 0), Role::Editor);
        assert_eq!(log.view().role_of(pid(&editor), "other", 0), Role::None);
        let (r, _) = revoke(&manager, log.view(), e_id);
        log.add_ops(vec![enc(&r)]).unwrap();
        assert_eq!(log.view().role_of(pid(&editor), "docs/a", 0), Role::None);
        assert!(log.view().rejected().is_empty());
    }

    #[test]
    fn invite_claim_grants_persona() {
        // verifies REQ-SHR-007
        let owner = SecretKey::from_seed([1; 32]);
        let invite = SecretKey::from_seed([4; 32]);
        let guest = SecretKey::from_seed([5; 32]);
        let (store, folder) = setup(&owner);
        let mut log = AclLog::load(&store, folder).unwrap();
        let (g, g_id) = grant(
            &owner,
            log.view(),
            Subject::Invite(invite.public()),
            Role::Viewer,
            "",
            0,
        );
        log.add_ops(vec![enc(&g)]).unwrap();
        assert_eq!(log.view().role_of(pid(&guest), "", 0), Role::None);
        let (c, _) = claim(&guest, log.view(), g_id, &invite);
        log.add_ops(vec![enc(&c)]).unwrap();
        assert_eq!(log.view().role_of(pid(&guest), "a", 0), Role::Viewer);
        assert!(
            log.view()
                .members()
                .iter()
                .any(|m| m.persona == pid(&guest) && !m.invite)
        );
    }

    #[test]
    fn same_ops_in_any_order_give_same_members() {
        // verifies REQ-SHR-004
        let owner = SecretKey::from_seed([1; 32]);
        let manager = SecretKey::from_seed([2; 32]);
        let editor = SecretKey::from_seed([3; 32]);
        let invite = SecretKey::from_seed([4; 32]);
        let guest = SecretKey::from_seed([5; 32]);
        let (store, folder) = setup(&owner);
        let mut log = AclLog::load(&store, folder).unwrap();
        let mut ops = Vec::new();
        let mut push = |log: &mut AclLog, s: v1::Signed| {
            ops.push(enc(&s));
            log.add_ops(vec![enc(&s)]).unwrap();
        };
        let (m, _) = grant(
            &owner,
            log.view(),
            Subject::Persona(pid(&manager)),
            Role::Manager,
            "",
            0,
        );
        push(&mut log, m);
        let (e, e_id) = grant(
            &manager,
            log.view(),
            Subject::Persona(pid(&editor)),
            Role::Editor,
            "",
            0,
        );
        push(&mut log, e);
        let (i, i_id) = grant(
            &owner,
            log.view(),
            Subject::Invite(invite.public()),
            Role::Viewer,
            "pub",
            0,
        );
        push(&mut log, i);
        let (c, _) = claim(&guest, log.view(), i_id, &invite);
        push(&mut log, c);
        let (r, _) = revoke(&manager, log.view(), e_id);
        push(&mut log, r);
        let expected = log.view().members();
        assert_eq!(expected.len(), 2);

        for order in [vec![4, 3, 2, 1, 0], vec![2, 4, 0, 3, 1]] {
            let fresh = Store::open_temporary().unwrap();
            fresh
                .put_folder(&store.folder(folder).unwrap().unwrap())
                .unwrap();
            let mut other = AclLog::load(&fresh, folder).unwrap();
            for i in order {
                other.add_ops(vec![ops[i].clone()]).unwrap();
            }
            assert_eq!(other.pending(), 0);
            assert_eq!(other.view().members(), expected);
            assert_eq!(other.view().heads(), log.view().heads());
        }
    }

    #[test]
    fn ops_not_in_returns_missing_suffix() {
        let owner = SecretKey::from_seed([1; 32]);
        let (store, folder) = setup(&owner);
        let mut log = AclLog::load(&store, folder).unwrap();
        let (a, _) = grant(
            &owner,
            log.view(),
            Subject::Persona(PersonaId::new([7; 32])),
            Role::Viewer,
            "",
            0,
        );
        log.add_ops(vec![enc(&a)]).unwrap();
        let heads = log.view().heads();
        let (b, _) = grant(
            &owner,
            log.view(),
            Subject::Persona(PersonaId::new([8; 32])),
            Role::Viewer,
            "",
            0,
        );
        log.add_ops(vec![enc(&b)]).unwrap();
        assert_eq!(log.view().ops_not_in(&heads), vec![enc(&b)]);
        assert_eq!(
            log.view().ops_not_in(&log.view().heads()),
            Vec::<Vec<u8>>::new()
        );
        assert_eq!(log.view().ops_not_in(&[OpId::new([0; 32])]).len(), 2);
        assert_eq!(log.view().ops_not_in(&[]).len(), 2);
    }

    #[test]
    fn forged_ops_are_dropped() {
        let owner = SecretKey::from_seed([1; 32]);
        let (store, folder) = setup(&owner);
        let mut log = AclLog::load(&store, folder).unwrap();
        let (mut g, _) = grant(
            &owner,
            log.view(),
            Subject::Persona(PersonaId::new([7; 32])),
            Role::Viewer,
            "",
            0,
        );
        g.signature[0] ^= 1;
        assert_eq!(log.add_ops(vec![enc(&g), vec![0xff, 0x01]]).unwrap(), 0);
        assert_eq!(log.pending(), 0);
        assert!(log.view().members().is_empty());
    }
}
