// SPDX-License-Identifier: AGPL-3.0-only
//! Write lease requests, transfers and releases for leased folders.

use plaza_core::lease::{LeaseState, apply_transfer};
use plaza_core::vector::Vector;
use plaza_proto::convert::vector_from_core;
use plaza_proto::ids::{DeviceId, FolderId};
use plaza_proto::sign::{self, Context};
use plaza_proto::{ProtoError, v1};

use crate::engine::{FolderEngine, Inner};
use crate::error::{Result, SyncError};
use crate::fsutil::{disk_matches, exists, now_u64, read_only, safe_target, set_mode};
use crate::global::{core_vector, lease_state};

/// The lease of one file as the local index records it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeaseInfo {
    /// The holder's short id; zero when released.
    pub holder: u64,
    /// The lease epoch.
    pub epoch: u64,
    /// The holder's device id, when held.
    pub holder_device: Option<DeviceId>,
}

impl FolderEngine {
    /// The lease of `name` in the local index.
    pub fn lease_state(&self, name: &str) -> Result<Option<LeaseInfo>> {
        Ok(self
            .inner()
            .local_file(name)?
            .and_then(|f| f.lease)
            .map(|l| LeaseInfo {
                holder: l.holder,
                epoch: l.epoch,
                holder_device: DeviceId::from_bytes(&l.holder_device).ok(),
            }))
    }

    /// Answers a peer's lease request for `name`.
    ///
    /// Grants only when this device holds the lease and the file on disk matches the
    /// local index; the grant is a `Signed(LeaseTransfer)` to `requester`. The caller
    /// checks the requester's role first and answers `FORBIDDEN` itself.
    // REQ-SYN-009
    pub fn handle_lease_request(
        &self,
        name: &str,
        requester: DeviceId,
    ) -> Result<(v1::LeaseDecision, Option<v1::Signed>)> {
        let e = self.inner();
        let Some(mut l) = e.local_file(name)?.filter(|l| !l.deleted) else {
            return Ok((v1::LeaseDecision::NotHolder, None));
        };
        let Some(cur) = l
            .lease
            .as_ref()
            .map(lease_state)
            .filter(|c| c.holder == e.short)
        else {
            return Ok((v1::LeaseDecision::NotHolder, None));
        };
        let target = safe_target(e.root(), name)?;
        if !disk_matches(&target, Some(&l))? {
            return Ok((v1::LeaseDecision::Busy, None));
        }
        let epoch = cur.epoch.checked_add(1).ok_or(SyncError::Lease(
            plaza_core::lease::LeaseError::EpochOverflow,
        ))?;
        let next = apply_transfer(cur, e.short, requester.short_id().value(), epoch)
            .map_err(SyncError::Lease)?;
        let signed = transfer(e, name, Some(requester), next.epoch, &l.blocks_hash);
        l.lease = Some(v1::Lease {
            holder: next.holder,
            epoch: next.epoch,
            holder_device: requester.as_bytes().to_vec(),
        });
        if exists(&target)?.is_some() {
            set_mode(&target, read_only(l.permissions))?;
        }
        e.record(l)?;
        Ok((v1::LeaseDecision::Granted, Some(signed)))
    }

    /// Applies a lease transfer signed by the holder named in it.
    ///
    /// A transfer to this device makes it the holder and announces the file with a bumped
    /// version. A transfer to another device or a release only updates the lease. Fails
    /// when the signature, folder, epoch chain or content does not match.
    // REQ-SYN-009
    pub fn accept_lease_transfer(&self, signed: &v1::Signed) -> Result<v1::FileInfo> {
        let e = self.inner();
        let (t, signer): (v1::LeaseTransfer, [u8; 32]) =
            sign::open(Context::LeaseTransfer, signed)?;
        if t.from_device != signer {
            return Err(ProtoError::WrongSigner.into());
        }
        if FolderId::from_bytes(&t.folder)? != e.folder() {
            return Err(ProtoError::FolderMismatch.into());
        }
        let from = DeviceId::from_bytes(&t.from_device)?;
        let to = if t.to_device.is_empty() {
            None
        } else {
            Some(DeviceId::from_bytes(&t.to_device)?)
        };
        let mut l = e
            .local_file(&t.name)?
            .filter(|l| !l.deleted)
            .ok_or_else(|| SyncError::NoSuchFile(t.name.clone()))?;
        let cur = l.lease.as_ref().map_or(
            LeaseState {
                holder: 0,
                epoch: 0,
            },
            lease_state,
        );
        let to_short = to.map_or(0, |d| d.short_id().value());
        let next = apply_transfer(cur, from.short_id().value(), to_short, t.epoch)
            .map_err(SyncError::Lease)?;
        let target = safe_target(e.root(), &t.name)?;
        l.lease = Some(v1::Lease {
            holder: next.holder,
            epoch: next.epoch,
            holder_device: to.map(|d| d.as_bytes().to_vec()).unwrap_or_default(),
        });
        if to == Some(e.local) {
            if t.blocks_hash != l.blocks_hash || !disk_matches(&target, Some(&l))? {
                return Err(SyncError::LeaseContent(t.name.clone()));
            }
            let base = core_vector(&l).unwrap_or_else(Vector::new);
            let v = base
                .update(e.short, now_u64())
                .map_err(|_| SyncError::VectorOverflow)?;
            l.version = Some(vector_from_core(&v));
            l.modified_by = e.short;
            set_mode(&target, l.permissions)?;
        } else if exists(&target)?.is_some() {
            set_mode(&target, read_only(l.permissions))?;
        }
        let stored = e.store.put_local(e.folder(), vec![l])?;
        stored
            .into_iter()
            .next()
            .ok_or_else(|| SyncError::NoSuchFile(t.name.clone()))
    }

    /// Releases the lease this device holds on `name` and returns the signed release.
    pub fn release_lease(&self, name: &str) -> Result<v1::Signed> {
        let e = self.inner();
        let l = e
            .local_file(name)?
            .filter(|l| !l.deleted)
            .ok_or_else(|| SyncError::NoSuchFile(name.to_string()))?;
        let cur = l
            .lease
            .as_ref()
            .map(lease_state)
            .filter(|c| c.holder == e.short);
        let cur = cur.ok_or_else(|| SyncError::LeaseNotHeld(name.to_string()))?;
        let epoch = cur.epoch.checked_add(1).ok_or(SyncError::Lease(
            plaza_core::lease::LeaseError::EpochOverflow,
        ))?;
        let signed = transfer(e, name, None, epoch, &l.blocks_hash);
        self.accept_lease_transfer(&signed)?;
        Ok(signed)
    }

    /// Takes a released lease on `name` with a transfer from this device to itself.
    pub fn claim_released_lease(&self, name: &str) -> Result<v1::Signed> {
        let e = self.inner();
        let l = e
            .local_file(name)?
            .filter(|l| !l.deleted)
            .ok_or_else(|| SyncError::NoSuchFile(name.to_string()))?;
        let epoch = l
            .lease
            .as_ref()
            .map_or(0, |x| x.epoch)
            .checked_add(1)
            .ok_or(SyncError::Overflow("lease epoch"))?;
        let signed = transfer(e, name, Some(e.local), epoch, &l.blocks_hash);
        self.accept_lease_transfer(&signed)?;
        Ok(signed)
    }
}

fn transfer(
    e: &Inner,
    name: &str,
    to: Option<DeviceId>,
    epoch: u64,
    blocks_hash: &[u8],
) -> v1::Signed {
    let msg = v1::LeaseTransfer {
        folder: e.folder().as_bytes().to_vec(),
        name: name.to_string(),
        from_device: e.local.as_bytes().to_vec(),
        to_device: to.map(|d| d.as_bytes().to_vec()).unwrap_or_default(),
        epoch,
        blocks_hash: blocks_hash.to_vec(),
    };
    sign::sign_message(Context::LeaseTransfer, &e.sk, &msg)
}
