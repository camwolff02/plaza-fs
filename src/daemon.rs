//! Local daemon boundary for the in-memory Plaza core.
//!
//! A Unix-socket server and persisted state are adapters around this API. Keeping this
//! boundary free of transport and presentation concerns lets a CLI or GUI use the same
//! authorization checks as an embedded client.

use crate::{
    Authority, BackupSnapshot, CapabilityGrant, ContentId, CoreError, DeviceId, FileVersion,
    RelativePath, Repository, Scope, VersionId,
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
}
