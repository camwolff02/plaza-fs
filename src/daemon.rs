//! Local daemon boundary for the in-memory Plaza core.
//!
//! A Unix-socket server and persisted state are adapters around this API. Keeping this
//! boundary free of transport and presentation concerns lets a CLI or GUI use the same
//! authorization checks as an embedded client.

use crate::{
    Authority, BackupSnapshot, CapabilityGrant, ContentId, CoreError, DeviceId, FileVersion,
    RelativePath, Repository, RepositoryStore, Scope, StoreError, VersionId,
};
use std::collections::BTreeSet;

#[derive(Clone, Debug)]
pub struct Daemon {
    repository: Repository,
}

impl Daemon {
    pub fn new(repository: Repository) -> Self {
        Self { repository }
    }

    pub fn repository(&self) -> &Repository {
        &self.repository
    }

    pub fn open(store: &RepositoryStore) -> Result<Self, StoreError> {
        Ok(Self::new(store.load()?))
    }

    pub fn save(&self, store: &RepositoryStore) -> Result<(), StoreError> {
        store.save(&self.repository)
    }

    pub fn commit(
        &mut self,
        actor: &DeviceId,
        path: RelativePath,
        content: ContentId,
        parents: BTreeSet<VersionId>,
    ) -> Result<FileVersion, CoreError> {
        self.repository.commit(actor, path, content, parents)
    }

    pub fn grant(
        &mut self,
        actor: &DeviceId,
        scope: Scope,
        recipient: DeviceId,
        authorities: BTreeSet<Authority>,
    ) -> Result<CapabilityGrant, CoreError> {
        self.repository.grant(actor, scope, recipient, authorities)
    }

    pub fn backup(
        &mut self,
        actor: &DeviceId,
        name: impl Into<String>,
    ) -> Result<BackupSnapshot, CoreError> {
        self.repository.backup(actor, name)
    }

    pub fn heads(
        &self,
        actor: &DeviceId,
        path: &RelativePath,
    ) -> Result<BTreeSet<VersionId>, CoreError> {
        self.repository.heads(actor, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RepositoryId;

    fn device(value: &str) -> DeviceId {
        DeviceId::new(value).expect("test device")
    }

    fn content(value: &str) -> ContentId {
        ContentId::new(value).expect("test content")
    }

    fn path(value: &str) -> RelativePath {
        RelativePath::new(value).expect("test path")
    }

    fn store() -> RepositoryStore {
        use std::time::{SystemTime, UNIX_EPOCH};

        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        RepositoryStore::new(std::env::temp_dir().join(format!("plaza-daemon-test-{nonce}")))
    }

    #[test]
    fn local_api_enforces_core_authorization() {
        let founder = device("founder");
        let reader = device("reader");
        let repository = Repository::new(
            RepositoryId::new("repo").expect("test repository"),
            founder.clone(),
        );
        let mut daemon = Daemon::new(repository);
        let mut read = BTreeSet::new();
        read.insert(Authority::Read);
        daemon
            .grant(
                &founder,
                Scope::File(path("note.txt")),
                reader.clone(),
                read,
            )
            .expect("grant read access");
        daemon
            .commit(&founder, path("note.txt"), content("a1"), BTreeSet::new())
            .expect("founder commit");
        assert_eq!(
            daemon.commit(&reader, path("note.txt"), content("b2"), BTreeSet::new()),
            Err(CoreError::Unauthorized)
        );
    }

    #[test]
    fn persisted_daemon_reopens_authorized_state() {
        let founder = device("founder");
        let store = store();
        let mut daemon = Daemon::new(Repository::new(
            RepositoryId::new("repo").expect("test repository"),
            founder.clone(),
        ));
        daemon
            .commit(&founder, path("note.txt"), content("a1"), BTreeSet::new())
            .expect("commit");
        daemon.save(&store).expect("save");
        let reopened = Daemon::open(&store).expect("open");
        assert!(
            reopened
                .heads(&founder, &path("note.txt"))
                .expect("heads")
                .iter()
                .next()
                .is_some()
        );
    }
}
