//! Frontend-independent Plaza FS core prototype.
//!
//! Persistence, cryptography, filesystem scanning, local RPC, and QUIC are adapters around
//! this deterministic capability model.

pub mod daemon;
#[cfg(feature = "dev-channel")]
pub mod dev_channel;
pub mod folder_sync;
pub mod mvp;
pub mod observability;
pub mod transport;

#[cfg(feature = "otel-export")]
pub mod telemetry;
#[cfg(feature = "otel-export")]
pub mod telemetry_metrics;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{Display, Formatter};
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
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
        #[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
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

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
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
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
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
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct VersionId(u64);
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct KeyEpoch(u64);
impl KeyEpoch {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub enum Scope {
    Collection,
    File(RelativePath),
}
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub enum Authority {
    Read,
    Write,
    Manage,
    Store,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CapabilityGrant {
    pub id: GrantId,
    pub scope: Scope,
    pub recipient: DeviceId,
    pub authorities: BTreeSet<Authority>,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct FileVersion {
    pub id: VersionId,
    pub content: ContentId,
    pub author: DeviceId,
    pub parents: BTreeSet<VersionId>,
    pub epoch: KeyEpoch,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct BackupSnapshot {
    pub name: String,
    pub heads: BTreeMap<RelativePath, BTreeSet<VersionId>>,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ReplicaReceipt {
    pub replica: ReplicaId,
    pub scope: Scope,
    pub object: ContentId,
    pub accepted_at: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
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

#[derive(Deserialize, Serialize)]
struct StoredEpoch {
    scope: Scope,
    epoch: KeyEpoch,
}

#[derive(Deserialize, Serialize)]
struct StoredRepository {
    id: RepositoryId,
    grants: BTreeMap<GrantId, CapabilityGrant>,
    epochs: Vec<StoredEpoch>,
    files: BTreeMap<RelativePath, BTreeMap<VersionId, FileVersion>>,
    heads: BTreeMap<RelativePath, BTreeSet<VersionId>>,
    snapshots: BTreeMap<String, BackupSnapshot>,
    receipts: BTreeMap<ReplicaId, ReplicaReceipt>,
    next_version: u64,
    next_grant: u64,
}
impl From<&Repository> for StoredRepository {
    fn from(repository: &Repository) -> Self {
        let epochs = repository
            .epochs
            .iter()
            .map(|(scope, epoch)| StoredEpoch {
                scope: scope.clone(),
                epoch: *epoch,
            })
            .collect();
        Self {
            id: repository.id.clone(),
            grants: repository.grants.clone(),
            epochs,
            files: repository.files.clone(),
            heads: repository.heads.clone(),
            snapshots: repository.snapshots.clone(),
            receipts: repository.receipts.clone(),
            next_version: repository.next_version,
            next_grant: repository.next_grant,
        }
    }
}
impl TryFrom<StoredRepository> for Repository {
    type Error = StoreError;

    fn try_from(stored: StoredRepository) -> Result<Self, Self::Error> {
        let mut epochs = BTreeMap::new();
        for entry in stored.epochs {
            if epochs.insert(entry.scope, entry.epoch).is_some() {
                return Err(StoreError::Invalid("duplicate epoch scope"));
            }
        }
        Ok(Self {
            id: stored.id,
            grants: stored.grants,
            epochs,
            files: stored.files,
            heads: stored.heads,
            snapshots: stored.snapshots,
            receipts: stored.receipts,
            next_version: stored.next_version,
            next_grant: stored.next_grant,
        })
    }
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
    fn rebuild_heads(&mut self) -> Result<(), StoreError> {
        let mut rebuilt = BTreeMap::new();
        for (path, versions) in &self.files {
            let mut heads = versions.keys().copied().collect::<BTreeSet<_>>();
            for version in versions.values() {
                for parent in &version.parents {
                    if !versions.contains_key(parent) {
                        return Err(StoreError::Invalid("version parent is missing"));
                    }
                    heads.remove(parent);
                }
            }
            rebuilt.insert(path.clone(), heads);
        }
        self.heads = rebuilt;
        Ok(())
    }
}

#[derive(Debug)]
pub enum StoreError {
    Invalid(&'static str),
    Io(std::io::Error),
    Serialization(serde_json::Error),
}
impl Display for StoreError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(reason) => write!(formatter, "invalid persisted repository: {reason}"),
            Self::Io(error) => write!(formatter, "storage I/O error: {error}"),
            Self::Serialization(error) => write!(formatter, "storage encoding error: {error}"),
        }
    }
}
impl Error for StoreError {}
impl From<std::io::Error> for StoreError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}
impl From<serde_json::Error> for StoreError {
    fn from(value: serde_json::Error) -> Self {
        Self::Serialization(value)
    }
}

/// Crash-safe local state store. `state.json` is authoritative; `index.json` is derived.
#[derive(Clone, Debug)]
pub struct RepositoryStore {
    root: PathBuf,
}
impl RepositoryStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
    pub fn save(&self, repository: &Repository) -> Result<(), StoreError> {
        fs::create_dir_all(self.manifests_dir())?;
        let encoded = serde_json::to_vec(&StoredRepository::from(repository))?;
        self.atomic_write(self.state_path(), &encoded)?;
        for versions in repository.files.values() {
            for version in versions.values() {
                let encoded = serde_json::to_vec(version)?;
                let filename = format!("{}.json", version.id.0);
                self.atomic_write(self.manifests_dir().join(filename), &encoded)?;
            }
        }
        let derived = serde_json::to_vec(&repository.heads)?;
        self.atomic_write(self.index_path(), &derived)
    }
    pub fn load(&self) -> Result<Repository, StoreError> {
        let bytes = fs::read(self.state_path())?;
        let stored: StoredRepository = serde_json::from_slice(&bytes)?;
        let mut repository = Repository::try_from(stored)?;
        repository.rebuild_heads()?;
        Ok(repository)
    }
    fn atomic_write(&self, path: PathBuf, bytes: &[u8]) -> Result<(), StoreError> {
        let temporary = path.with_extension("tmp");
        let mut file = File::create(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(temporary, path)?;
        Ok(())
    }
    fn state_path(&self) -> PathBuf {
        self.root.join("state.json")
    }
    fn index_path(&self) -> PathBuf {
        self.root.join("index.json")
    }
    fn manifests_dir(&self) -> PathBuf {
        self.root.join("manifests")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};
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
    fn store() -> RepositoryStore {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        RepositoryStore::new(std::env::temp_dir().join(format!("plaza-fs-test-{nonce}")))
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
    #[test]
    fn state_survives_restart_and_rebuilds_a_corrupt_index() {
        let founder = device("founder");
        let file = path("saved.txt");
        let mut repository = repo();
        repository
            .commit(&founder, file.clone(), content("a1"), BTreeSet::new())
            .expect("commit");
        let store = store();
        store.save(&repository).expect("save");
        fs::write(store.index_path(), b"invalid derived index").expect("corrupt index");
        let loaded = store.load().expect("load authoritative state");
        assert_eq!(loaded.heads(&founder, &file).expect("heads").len(), 1);
    }
    #[test]
    fn state_with_file_scoped_epoch_survives_restart() {
        let founder = device("founder");
        let reader = device("reader");
        let file = path("shared.txt");
        let mut repository = repo();
        repository
            .grant(
                &founder,
                Scope::File(file.clone()),
                reader,
                authorities(&[Authority::Read]),
            )
            .expect("grant");
        let store = store();
        store.save(&repository).expect("save file scoped state");
        let loaded = store.load().expect("load file scoped state");
        assert_eq!(loaded.epoch(&Scope::File(file)).get(), 1);
    }
    #[test]
    fn malformed_authoritative_state_is_rejected() {
        let store = store();
        fs::create_dir_all(&store.root).expect("create state directory");
        fs::write(store.state_path(), b"not json").expect("write malformed state");
        assert!(matches!(store.load(), Err(StoreError::Serialization(_))));
    }
}
