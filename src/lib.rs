//! Frontend-independent Plaza FS core prototype.
//!
//! Persistence, filesystem scanning, local RPC, and QUIC are adapters around this deterministic
//! repository model.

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
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidInput(reason) => write!(formatter, "invalid input: {reason}"),
            Self::Unauthorized => write!(formatter, "unauthorized"),
            Self::NotFound => write!(formatter, "not found"),
            Self::Conflict => write!(formatter, "conflict"),
            Self::LimitReached => write!(formatter, "version limit reached"),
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
                .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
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

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct VersionId(u64);
impl VersionId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    Viewer,
    Owner,
}
impl Role {
    fn can_write(self) -> bool {
        matches!(self, Self::Owner)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileVersion {
    pub id: VersionId,
    pub content: ContentId,
    pub author: DeviceId,
    pub parents: BTreeSet<VersionId>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BackupSnapshot {
    pub name: String,
    pub heads: BTreeMap<RelativePath, BTreeSet<VersionId>>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Invitation {
    pub repository: RepositoryId,
    pub inviter: DeviceId,
    pub recipient: DeviceId,
    pub role: Role,
}

/// In-memory repository model. The daemon persists and synchronizes this state in later layers.
#[derive(Clone, Debug)]
pub struct Repository {
    id: RepositoryId,
    members: BTreeMap<DeviceId, Role>,
    files: BTreeMap<RelativePath, BTreeMap<VersionId, FileVersion>>,
    heads: BTreeMap<RelativePath, BTreeSet<VersionId>>,
    snapshots: BTreeMap<String, BackupSnapshot>,
    next_version: u64,
}
impl Repository {
    pub fn new(id: RepositoryId, owner: DeviceId) -> Self {
        let mut members = BTreeMap::new();
        members.insert(owner, Role::Owner);
        Self {
            id,
            members,
            files: BTreeMap::new(),
            heads: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            next_version: 1,
        }
    }
    pub fn id(&self) -> &RepositoryId {
        &self.id
    }
    pub fn role_of(&self, device: &DeviceId) -> Option<Role> {
        self.members.get(device).copied()
    }
    pub fn invite(
        &self,
        actor: &DeviceId,
        recipient: DeviceId,
        role: Role,
    ) -> Result<Invitation, CoreError> {
        self.require_owner(actor)?;
        Ok(Invitation {
            repository: self.id.clone(),
            inviter: actor.clone(),
            recipient,
            role,
        })
    }
    pub fn accept_invitation(
        &mut self,
        actor: &DeviceId,
        invitation: Invitation,
    ) -> Result<(), CoreError> {
        if invitation.repository != self.id || invitation.recipient != *actor {
            return Err(CoreError::Unauthorized);
        }
        self.require_owner(&invitation.inviter)?;
        self.members.insert(actor.clone(), invitation.role);
        Ok(())
    }
    pub fn set_role(
        &mut self,
        actor: &DeviceId,
        member: DeviceId,
        role: Role,
    ) -> Result<(), CoreError> {
        self.require_owner(actor)?;
        if !self.members.contains_key(&member) {
            return Err(CoreError::NotFound);
        }
        self.members.insert(member, role);
        Ok(())
    }
    pub fn commit(
        &mut self,
        actor: &DeviceId,
        path: RelativePath,
        content: ContentId,
        parents: BTreeSet<VersionId>,
    ) -> Result<FileVersion, CoreError> {
        self.require_writer(actor)?;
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
        self.require_reader(actor)?;
        Ok(self.heads.get(path).cloned().unwrap_or_default())
    }
    pub fn copy_version(
        &self,
        actor: &DeviceId,
        path: &RelativePath,
        version: VersionId,
    ) -> Result<FileVersion, CoreError> {
        self.require_reader(actor)?;
        self.files
            .get(path)
            .and_then(|versions| versions.get(&version))
            .cloned()
            .ok_or(CoreError::NotFound)
    }
    pub fn backup(
        &mut self,
        actor: &DeviceId,
        name: impl Into<String>,
    ) -> Result<BackupSnapshot, CoreError> {
        self.require_reader(actor)?;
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
    fn require_reader(&self, actor: &DeviceId) -> Result<(), CoreError> {
        if self.members.contains_key(actor) {
            Ok(())
        } else {
            Err(CoreError::Unauthorized)
        }
    }
    fn require_writer(&self, actor: &DeviceId) -> Result<(), CoreError> {
        if self.role_of(actor).is_some_and(Role::can_write) {
            Ok(())
        } else {
            Err(CoreError::Unauthorized)
        }
    }
    fn require_owner(&self, actor: &DeviceId) -> Result<(), CoreError> {
        if self.role_of(actor) == Some(Role::Owner) {
            Ok(())
        } else {
            Err(CoreError::Unauthorized)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn device(name: &str) -> DeviceId {
        DeviceId::new(name).expect("valid test id")
    }
    fn content(value: &str) -> ContentId {
        ContentId::new(value).expect("valid test content")
    }
    fn repository() -> Repository {
        Repository::new(
            RepositoryId::new("repo-a").expect("valid test repo"),
            device("owner"),
        )
    }
    #[test]
    fn viewer_can_copy_and_back_up_but_cannot_commit() {
        let owner = device("owner");
        let viewer = device("viewer");
        let path = RelativePath::new("notes.txt").expect("valid test path");
        let mut repo = repository();
        let invitation = repo
            .invite(&owner, viewer.clone(), Role::Viewer)
            .expect("owner invites");
        repo.accept_invitation(&viewer, invitation)
            .expect("viewer accepts");
        let version = repo
            .commit(&owner, path.clone(), content("a1"), BTreeSet::new())
            .expect("owner commits");
        assert_eq!(
            repo.copy_version(&viewer, &path, version.id)
                .expect("viewer copies"),
            version
        );
        assert_eq!(
            repo.backup(&viewer, "daily").expect("viewer backs up").name,
            "daily"
        );
        assert_eq!(
            repo.commit(&viewer, path, content("b2"), BTreeSet::new()),
            Err(CoreError::Unauthorized)
        );
    }
    #[test]
    fn concurrent_commits_preserve_multiple_heads() {
        let owner = device("owner");
        let path = RelativePath::new("plan.md").expect("valid test path");
        let mut repo = repository();
        let first = repo
            .commit(&owner, path.clone(), content("a1"), BTreeSet::new())
            .expect("initial commit");
        let mut parent = BTreeSet::new();
        parent.insert(first.id);
        let second = repo
            .commit(&owner, path.clone(), content("b2"), parent.clone())
            .expect("first child");
        let third = repo
            .commit(&owner, path.clone(), content("c3"), parent)
            .expect("concurrent child");
        let mut expected = BTreeSet::new();
        expected.insert(second.id);
        expected.insert(third.id);
        assert_eq!(repo.heads(&owner, &path).expect("heads"), expected);
    }
    #[test]
    fn unknown_parent_is_rejected() {
        let owner = device("owner");
        let path = RelativePath::new("file.txt").expect("valid test path");
        let mut repo = repository();
        let mut parent = BTreeSet::new();
        parent.insert(VersionId(99));
        assert_eq!(
            repo.commit(&owner, path, content("c3"), parent),
            Err(CoreError::Conflict)
        );
    }
    #[test]
    fn only_owner_changes_membership() {
        let owner = device("owner");
        let viewer = device("viewer");
        let mut repo = repository();
        let invitation = repo
            .invite(&owner, viewer.clone(), Role::Viewer)
            .expect("owner invites");
        repo.accept_invitation(&viewer, invitation)
            .expect("viewer accepts");
        assert_eq!(
            repo.set_role(&viewer, owner, Role::Viewer),
            Err(CoreError::Unauthorized)
        );
    }
}
