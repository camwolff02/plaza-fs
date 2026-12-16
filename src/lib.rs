//! Frontend-independent Plaza FS core prototype.
//!
//! Persistence, cryptography, filesystem scanning, local RPC, and QUIC are adapters around
//! this deterministic capability model.

pub mod daemon;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{Display, Formatter};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CoreError {
    InvalidInput(&'static str),
    Unauthorized,
    NotFound,
    Conflict,
    LimitReached,
}
impl Display for CoreError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidInput(reason) => write!(f, "invalid input: {reason}"),
            Self::Unauthorized => write!(f, "unauthorized"),
            Self::NotFound => write!(f, "not found"),
            Self::Conflict => write!(f, "conflict"),
            Self::LimitReached => write!(f, "limit reached"),
        }
    }
}
impl Error for CoreError {}

macro_rules! ascii_id {
    ($name:ident) => {
        #[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
        pub struct $name(String);
        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, CoreError> {
                let value = value.into();
                if value.is_empty() || !value.is_ascii() {
                    return Err(CoreError::InvalidInput(
                        "identifier must be non-empty ASCII",
                    ));
                }
                Ok(Self(value))
            }
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}
ascii_id!(DeviceId);
ascii_id!(RepositoryId);
ascii_id!(GrantId);
ascii_id!(ReplicaId);

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct RelativePath(String);
impl RelativePath {
    pub fn new(value: impl Into<String>) -> Result<Self, CoreError> {
        let value = value.into();
        if value.is_empty()
            || value.starts_with('/')
            || value.ends_with('/')
            || value
                .split('/')
                .any(|part| part.is_empty() || part == "." || part == "..")
        {
            return Err(CoreError::InvalidInput(
                "path must be normalized and relative",
            ));
        }
        Ok(Self(value))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ContentId(String);
impl ContentId {
    pub fn new(value: impl Into<String>) -> Result<Self, CoreError> {
        let value = value.into();
        if value.is_empty()
            || !value
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        {
            return Err(CoreError::InvalidInput(
                "content id must be lowercase hexadecimal",
            ));
        }
        Ok(Self(value))
    }
}
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct VersionId(u64);
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct KeyEpoch(u64);
impl KeyEpoch {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Scope {
    Collection,
    File(RelativePath),
}
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Authority {
    Read,
    Write,
    Manage,
    Store,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CapabilityGrant {
    pub id: GrantId,
    pub scope: Scope,
    pub recipient: DeviceId,
    pub authorities: BTreeSet<Authority>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileVersion {
    pub id: VersionId,
    pub content: ContentId,
    pub author: DeviceId,
    pub parents: BTreeSet<VersionId>,
    pub epoch: KeyEpoch,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BackupSnapshot {
    pub name: String,
    pub heads: BTreeMap<RelativePath, BTreeSet<VersionId>>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReplicaReceipt {
    pub replica: ReplicaId,
    pub scope: Scope,
    pub object: ContentId,
    pub accepted_at: u64,
}

#[derive(Clone, Debug)]
pub struct Repository {
    id: RepositoryId,
    grants: BTreeMap<GrantId, CapabilityGrant>,
    epochs: BTreeMap<Scope, KeyEpoch>,
    files: BTreeMap<RelativePath, BTreeMap<VersionId, FileVersion>>,
    heads: BTreeMap<RelativePath, BTreeSet<VersionId>>,
    snapshots: BTreeMap<String, BackupSnapshot>,
    receipts: BTreeMap<ReplicaId, ReplicaReceipt>,
    next_version: u64,
    next_grant: u64,
}
impl Repository {
    pub fn new(id: RepositoryId, founder: DeviceId) -> Self {
        let mut grants = BTreeMap::new();
        let mut authorities = BTreeSet::new();
        authorities.insert(Authority::Read);
        authorities.insert(Authority::Write);
        authorities.insert(Authority::Manage);
        let initial = GrantId("grant-1".to_owned());
        grants.insert(
            initial.clone(),
            CapabilityGrant {
                id: initial,
                scope: Scope::Collection,
                recipient: founder,
                authorities,
            },
        );
        let mut epochs = BTreeMap::new();
        epochs.insert(Scope::Collection, KeyEpoch(1));
        Self {
            id,
            grants,
            epochs,
            files: BTreeMap::new(),
            heads: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            receipts: BTreeMap::new(),
            next_version: 1,
            next_grant: 2,
        }
    }
    pub fn id(&self) -> &RepositoryId {
        &self.id
    }
    pub fn grant(
        &mut self,
        actor: &DeviceId,
        scope: Scope,
        recipient: DeviceId,
        authorities: BTreeSet<Authority>,
    ) -> Result<CapabilityGrant, CoreError> {
        self.require(actor, &scope, Authority::Manage)?;
        if authorities.is_empty() {
            return Err(CoreError::InvalidInput("grant must convey authority"));
        }
        self.ensure_epoch(&scope);
        let id = GrantId(format!("grant-{}", self.next_grant));
        self.next_grant = self
            .next_grant
            .checked_add(1)
            .ok_or(CoreError::LimitReached)?;
        let grant = CapabilityGrant {
            id: id.clone(),
            scope,
            recipient,
            authorities,
        };
        self.grants.insert(id, grant.clone());
        Ok(grant)
    }
    pub fn revoke(&mut self, actor: &DeviceId, grant: &GrantId) -> Result<KeyEpoch, CoreError> {
        let removed = self.grants.get(grant).cloned().ok_or(CoreError::NotFound)?;
        self.require(actor, &removed.scope, Authority::Manage)?;
        self.grants.remove(grant);
        if removed.authorities.contains(&Authority::Read)
            || removed.authorities.contains(&Authority::Write)
        {
            return self.advance_epoch(&removed.scope);
        }
        Ok(self.epoch(&removed.scope))
    }
    pub fn epoch(&self, scope: &Scope) -> KeyEpoch {
        self.epochs.get(scope).copied().unwrap_or(KeyEpoch(1))
    }
    pub fn commit(
        &mut self,
        actor: &DeviceId,
        path: RelativePath,
        content: ContentId,
        parents: BTreeSet<VersionId>,
    ) -> Result<FileVersion, CoreError> {
        let scope = Scope::File(path.clone());
        self.require(actor, &scope, Authority::Write)?;
        let known = self.files.get(&path);
        if parents
            .iter()
            .any(|parent| known.is_none_or(|versions| !versions.contains_key(parent)))
        {
            return Err(CoreError::Conflict);
        }
        let id = VersionId(self.next_version);
        self.next_version = self
            .next_version
            .checked_add(1)
            .ok_or(CoreError::LimitReached)?;
        let version = FileVersion {
            id,
            content,
            author: actor.clone(),
            parents,
            epoch: self.epoch_for_path(&path),
        };
        let heads = self.heads.entry(path.clone()).or_default();
        for parent in &version.parents {
            heads.remove(parent);
        }
        heads.insert(version.id);
        self.files
            .entry(path)
            .or_default()
            .insert(version.id, version.clone());
        Ok(version)
    }
    pub fn heads(
        &self,
        actor: &DeviceId,
        path: &RelativePath,
    ) -> Result<BTreeSet<VersionId>, CoreError> {
        self.require(actor, &Scope::File(path.clone()), Authority::Read)?;
        Ok(self.heads.get(path).cloned().unwrap_or_default())
    }
    pub fn backup(
        &mut self,
        actor: &DeviceId,
        name: impl Into<String>,
    ) -> Result<BackupSnapshot, CoreError> {
        self.require(actor, &Scope::Collection, Authority::Read)?;
        let name = name.into();
        if name.is_empty() {
            return Err(CoreError::InvalidInput("snapshot name must not be empty"));
        }
        if self.snapshots.contains_key(&name) {
            return Err(CoreError::Conflict);
        }
        let snapshot = BackupSnapshot {
            name: name.clone(),
            heads: self.heads.clone(),
        };
        self.snapshots.insert(name, snapshot.clone());
        Ok(snapshot)
    }
    pub fn accept_replica(
        &mut self,
        actor: &DeviceId,
        replica: ReplicaId,
        scope: Scope,
        object: ContentId,
        accepted_at: u64,
    ) -> Result<ReplicaReceipt, CoreError> {
        self.require(actor, &scope, Authority::Store)?;
        let receipt = ReplicaReceipt {
            replica: replica.clone(),
            scope,
            object,
            accepted_at,
        };
        self.receipts.insert(replica, receipt.clone());
        Ok(receipt)
    }
    pub fn receipt_is_fresh(
        &self,
        replica: &ReplicaId,
        now: u64,
        maximum_age: u64,
    ) -> Result<bool, CoreError> {
        let receipt = self.receipts.get(replica).ok_or(CoreError::NotFound)?;
        Ok(now
            .checked_sub(receipt.accepted_at)
            .is_some_and(|age| age <= maximum_age))
    }
    fn require(
        &self,
        actor: &DeviceId,
        scope: &Scope,
        authority: Authority,
    ) -> Result<(), CoreError> {
        if self.grants.values().any(|grant| {
            &grant.recipient == actor
                && grant.authorities.contains(&authority)
                && Self::scope_allows(&grant.scope, scope)
        }) {
            Ok(())
        } else {
            Err(CoreError::Unauthorized)
        }
    }
    fn scope_allows(granted: &Scope, requested: &Scope) -> bool {
        match (granted, requested) {
            (Scope::Collection, _) => true,
            (Scope::File(granted), Scope::File(requested)) => granted == requested,
            (Scope::File(_), Scope::Collection) => false,
        }
    }
    fn ensure_epoch(&mut self, scope: &Scope) {
        self.epochs.entry(scope.clone()).or_insert(KeyEpoch(1));
    }
    fn advance_epoch(&mut self, scope: &Scope) -> Result<KeyEpoch, CoreError> {
        self.ensure_epoch(scope);
        let epoch = self.epochs.get_mut(scope).ok_or(CoreError::NotFound)?;
        epoch.0 = epoch.0.checked_add(1).ok_or(CoreError::LimitReached)?;
        Ok(*epoch)
    }
    fn epoch_for_path(&self, path: &RelativePath) -> KeyEpoch {
        self.epochs
            .get(&Scope::File(path.clone()))
            .copied()
            .unwrap_or_else(|| self.epoch(&Scope::Collection))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn device(value: &str) -> DeviceId {
        DeviceId::new(value).expect("test device")
    }
    fn content(value: &str) -> ContentId {
        ContentId::new(value).expect("test content")
    }
    fn path(value: &str) -> RelativePath {
        RelativePath::new(value).expect("test path")
    }
    fn repo() -> Repository {
        Repository::new(
            RepositoryId::new("repo").expect("test repo"),
            device("founder"),
        )
    }
    fn authorities(values: &[Authority]) -> BTreeSet<Authority> {
        values.iter().copied().collect()
    }
    #[test]
    fn file_grant_isolated_from_other_files() {
        let founder = device("founder");
        let reader = device("reader");
        let one = path("one.txt");
        let two = path("two.txt");
        let mut r = repo();
        r.grant(
            &founder,
            Scope::File(one.clone()),
            reader.clone(),
            authorities(&[Authority::Read]),
        )
        .expect("grant");
        r.commit(&founder, one.clone(), content("a1"), BTreeSet::new())
            .expect("write");
        r.commit(&founder, two.clone(), content("b2"), BTreeSet::new())
            .expect("write");
        assert!(r.heads(&reader, &one).is_ok());
        assert_eq!(r.heads(&reader, &two), Err(CoreError::Unauthorized));
    }
    #[test]
    fn plural_managers_can_grant() {
        let founder = device("founder");
        let manager = device("manager");
        let reader = device("reader");
        let mut r = repo();
        r.grant(
            &founder,
            Scope::Collection,
            manager.clone(),
            authorities(&[Authority::Manage]),
        )
        .expect("grant manager");
        assert!(
            r.grant(
                &manager,
                Scope::Collection,
                reader,
                authorities(&[Authority::Read])
            )
            .is_ok()
        );
    }
    #[test]
    fn revocation_advances_epoch_and_denies_future_write() {
        let founder = device("founder");
        let writer = device("writer");
        let file = path("a.txt");
        let mut r = repo();
        let grant = r
            .grant(
                &founder,
                Scope::File(file.clone()),
                writer.clone(),
                authorities(&[Authority::Read, Authority::Write]),
            )
            .expect("grant writer");
        let before = r
            .commit(&writer, file.clone(), content("a1"), BTreeSet::new())
            .expect("write");
        let after = r.revoke(&founder, &grant.id).expect("revoke");
        assert!(after > before.epoch);
        assert_eq!(
            r.commit(&writer, file, content("b2"), BTreeSet::new()),
            Err(CoreError::Unauthorized)
        );
    }
    #[test]
    fn storage_peer_cannot_read_and_receipt_expires() {
        let founder = device("founder");
        let peer = device("peer");
        let replica = ReplicaId::new("replica").expect("replica");
        let mut r = repo();
        r.grant(
            &founder,
            Scope::Collection,
            peer.clone(),
            authorities(&[Authority::Store]),
        )
        .expect("store grant");
        r.accept_replica(&peer, replica.clone(), Scope::Collection, content("a1"), 10)
            .expect("receipt");
        assert!(r.receipt_is_fresh(&replica, 15, 5).expect("fresh"));
        assert!(!r.receipt_is_fresh(&replica, 16, 5).expect("stale"));
        assert_eq!(r.backup(&peer, "no"), Err(CoreError::Unauthorized));
    }
}
