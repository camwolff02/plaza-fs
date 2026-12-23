// SPDX-License-Identifier: AGPL-3.0-only
//! Access filtering of index entries exchanged with a peer.

use plaza_proto::ids::PersonaId;
use plaza_proto::v1;

use crate::acl::AclView;
use crate::fsutil::is_valid_name;
use crate::puller::validate_blocks;

/// Keeps the entries `peer` may read at unix time `now`.
// REQ-SHR-005, REQ-SHR-006
pub fn filter_outgoing(
    view: &AclView,
    peer: PersonaId,
    files: Vec<v1::FileInfo>,
    now: i64,
) -> Vec<v1::FileInfo> {
    files
        .into_iter()
        .filter(|f| view.role_of(peer, &f.name, now).can_read())
        .collect()
}

/// Keeps the entries `peer` may write at unix time `now`, tombstones included.
///
/// Returns the accepted entries and how many were dropped. Names that are not normalized
/// NFC folder paths or that name the state directory are dropped, and so are live files
/// whose blocks do not add up to their size or do not hash to their `blocks_hash`.
// REQ-SHR-005, REQ-SYN-011, REQ-SYN-002
pub fn filter_incoming(
    view: &AclView,
    peer: PersonaId,
    files: Vec<v1::FileInfo>,
    now: i64,
) -> (Vec<v1::FileInfo>, usize) {
    let total = files.len();
    let accepted: Vec<v1::FileInfo> = files
        .into_iter()
        .filter(|f| is_valid_name(&f.name))
        .filter(|f| {
            f.deleted || f.kind != i32::from(v1::FileKind::File) || validate_blocks(f).is_ok()
        })
        .filter(|f| view.role_of(peer, &f.name, now).can_write())
        .collect();
    let rejected = total.saturating_sub(accepted.len());
    (accepted, rejected)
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
    use plaza_core::role::Role;
    use plaza_proto::identity::create_folder;
    use plaza_proto::keys::SecretKey;
    use plaza_store::{FolderKind, FolderRecord, Store, WriteMode};
    use prost::Message;

    use super::*;
    use crate::acl::{AclLog, Subject, grant, revoke};

    fn named(names: &[&str]) -> Vec<v1::FileInfo> {
        names
            .iter()
            .map(|n| v1::FileInfo {
                name: (*n).into(),
                ..Default::default()
            })
            .collect()
    }

    fn names(files: &[v1::FileInfo]) -> Vec<&str> {
        files.iter().map(|f| f.name.as_str()).collect()
    }

    #[test]
    fn filters_follow_grants_and_revokes() {
        // verifies REQ-SHR-002, REQ-SHR-005, REQ-SHR-006
        let owner = SecretKey::from_seed([1; 32]);
        let viewer = PersonaId::new([2; 32]);
        let editor = PersonaId::new([3; 32]);
        let store = Store::open_temporary().unwrap();
        let (genesis, folder) = create_folder(&owner, "F", 1, v1::WriteMode::Open);
        store
            .put_folder(&FolderRecord {
                id: folder,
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
        let mut log = AclLog::load(&store, folder).unwrap();
        let (v, v_id) = grant(
            &owner,
            log.view(),
            Subject::Persona(viewer),
            Role::Viewer,
            "docs",
            0,
        );
        log.add_ops(vec![v.encode_to_vec()]).unwrap();
        let (e, _) = grant(
            &owner,
            log.view(),
            Subject::Persona(editor),
            Role::Editor,
            "docs/a.txt",
            0,
        );
        log.add_ops(vec![e.encode_to_vec()]).unwrap();

        let files = named(&["docs", "docs/a.txt", "docs/b.txt", "docsx", "other"]);
        let out = filter_outgoing(log.view(), viewer, files.clone(), 0);
        assert_eq!(names(&out), vec!["docs", "docs/a.txt", "docs/b.txt"]);
        let (_, rejected) = filter_incoming(log.view(), viewer, files.clone(), 0);
        assert_eq!(rejected, files.len());

        let mut incoming = named(&[
            "docs/a.txt",
            "docs/b.txt",
            "../x",
            "docs/a.txt/../../y",
            ".plaza/tmp/z",
        ]);
        incoming[0].deleted = true;
        let (ok, rejected) = filter_incoming(log.view(), editor, incoming, 0);
        assert_eq!(names(&ok), vec!["docs/a.txt"]);
        assert_eq!(rejected, 4);

        let (r, _) = revoke(&owner, log.view(), v_id);
        log.add_ops(vec![r.encode_to_vec()]).unwrap();
        assert!(filter_outgoing(log.view(), viewer, files, 0).is_empty());
    }

    #[test]
    fn records_with_a_wrong_blocks_hash_or_non_nfc_name_are_dropped() {
        // verifies REQ-SYN-002, REQ-SYN-011
        let owner = SecretKey::from_seed([1; 32]);
        let store = Store::open_temporary().unwrap();
        let (genesis, folder) = create_folder(&owner, "F", 1, v1::WriteMode::Open);
        store
            .put_folder(&FolderRecord {
                id: folder,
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
        let log = AclLog::load(&store, folder).unwrap();
        let blocks = vec![v1::BlockInfo {
            hash: blake3::hash(b"0123456789").as_bytes().to_vec(),
            size: 10,
        }];
        let file = |name: &str, blocks_hash: Vec<u8>| v1::FileInfo {
            name: name.into(),
            size: 10,
            block_size: plaza_core::blocks::MIN_BLOCK_SIZE,
            blocks: blocks.clone(),
            blocks_hash,
            ..Default::default()
        };
        let good = crate::fsutil::blocks_hash(&blocks);
        let files = vec![
            file("good.txt", good.clone()),
            file("stale.txt", blake3::hash(b"other").as_bytes().to_vec()),
            file("cafe\u{301}.txt", good),
        ];
        let owner_id = PersonaId::new(owner.public());
        let (ok, rejected) = filter_incoming(log.view(), owner_id, files, 0);
        assert_eq!(names(&ok), vec!["good.txt"]);
        assert_eq!(rejected, 2);
    }

    #[test]
    fn expired_grants_filter_nothing_in() {
        let owner = SecretKey::from_seed([1; 32]);
        let viewer = PersonaId::new([2; 32]);
        let store = Store::open_temporary().unwrap();
        let (genesis, folder) = create_folder(&owner, "F", 1, v1::WriteMode::Open);
        store
            .put_folder(&FolderRecord {
                id: folder,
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
        let mut log = AclLog::load(&store, folder).unwrap();
        let expires = 100;
        let (v, _) = grant(
            &owner,
            log.view(),
            Subject::Persona(viewer),
            Role::Viewer,
            "",
            expires,
        );
        log.add_ops(vec![v.encode_to_vec()]).unwrap();
        assert_eq!(
            filter_outgoing(log.view(), viewer, named(&["a"]), expires - 1).len(),
            1
        );
        assert!(filter_outgoing(log.view(), viewer, named(&["a"]), expires).is_empty());
    }
}
