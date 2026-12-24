// SPDX-License-Identifier: AGPL-3.0-only
use plaza_core::lease::LeaseError;

use super::*;
use crate::SyncError;

fn leased() -> (Node, Node) {
    pair(Setup {
        mode: WriteMode::Leased,
        ..Setup::default()
    })
}

#[cfg(unix)]
fn make_writable(p: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(p, fs::Permissions::from_mode(0o644)).unwrap();
}

#[cfg(not(unix))]
fn make_writable(p: &Path) {
    let mut perm = fs::metadata(p).unwrap().permissions();
    perm.set_readonly(false);
    fs::set_permissions(p, perm).unwrap();
}

#[tokio::test]
async fn new_file_is_leased_to_creator_and_read_only_elsewhere() {
    // verifies REQ-SYN-009
    let (a, b) = leased();
    a.write("f.txt", b"owned by a", 1);
    round(&a, &b).await;
    let lease = b.local("f.txt").unwrap().lease.unwrap();
    assert_eq!(
        (lease.holder, lease.epoch),
        (a.device.short_id().value(), 1)
    );
    assert_eq!(lease.holder_device, a.device.as_bytes().to_vec());
    #[cfg(unix)]
    {
        assert_eq!(
            mode(&b.root().join("f.txt")) & 0o222,
            0,
            "non-holder copy is read-only"
        );
        assert_ne!(
            mode(&a.root().join("f.txt")) & 0o200,
            0,
            "holder copy keeps its mode"
        );
    }
    b.engine.scan().await.unwrap();
    assert!(
        b.engine
            .write_file("f.txt", b"nope")
            .is_err_and(|e| matches!(e, SyncError::LeaseNotHeld(_)))
    );
}

#[tokio::test]
async fn non_holder_edit_becomes_conflict_copy_and_is_restored() {
    // verifies REQ-SYN-009
    let (a, b) = leased();
    a.write("f.txt", b"owned by a", 1);
    round(&a, &b).await;
    let path = b.root().join("f.txt");
    make_writable(&path);
    b.write("f.txt", b"edit by b", 50);
    let report = b.engine.scan().await.unwrap();
    assert_eq!(report.lease_violations, 1);
    let announced: Vec<_> = b
        .store
        .local_since(b.folder(), 1, 100)
        .unwrap()
        .into_iter()
        .map(|f| f.name)
        .collect();
    assert!(
        announced.iter().all(|n| n != "f.txt"),
        "the edit is not announced: {announced:?}"
    );
    let copy = announced
        .iter()
        .find(|n| n.contains(".plaza-conflict-"))
        .unwrap()
        .clone();
    assert_eq!(b.read(&copy), b"edit by b");
    assert_eq!(
        b.local(&copy).unwrap().lease.unwrap().holder,
        b.device.short_id().value()
    );

    pull_from(&b, &a).await;
    assert_eq!(b.read("f.txt"), b"owned by a");
    assert_eq!(
        b.local("f.txt").unwrap().lease.unwrap().holder,
        a.device.short_id().value()
    );
    round(&a, &b).await;
    assert_eq!(tree(a.root()), tree(b.root()));
    assert_eq!(a.read("f.txt"), b"owned by a");
}

#[tokio::test]
async fn lease_transfer_moves_write_access() {
    // verifies REQ-SYN-009
    let (a, b) = leased();
    a.write("f.txt", b"v1", 1);
    round(&a, &b).await;

    let (decision, none) = b.engine.handle_lease_request("f.txt", a.device).unwrap();
    assert_eq!((decision, none), (v1::LeaseDecision::NotHolder, None));

    a.write("f.txt", b"unscanned", 2);
    assert_eq!(
        a.engine.handle_lease_request("f.txt", b.device).unwrap().0,
        v1::LeaseDecision::Busy
    );
    a.engine.scan().await.unwrap();
    round(&a, &b).await;

    let (decision, transfer) = a.engine.handle_lease_request("f.txt", b.device).unwrap();
    assert_eq!(decision, v1::LeaseDecision::Granted);
    let transfer = transfer.unwrap();
    let mut forged = transfer.clone();
    forged.signature[0] ^= 1;
    assert!(b.engine.accept_lease_transfer(&forged).is_err());
    let took = b.engine.accept_lease_transfer(&transfer).unwrap();
    assert_eq!(
        took.lease.as_ref().map(|l| (l.holder, l.epoch)),
        Some((b.device.short_id().value(), 2))
    );
    assert!(matches!(
        b.engine.accept_lease_transfer(&transfer),
        Err(SyncError::Lease(
            LeaseError::NotHolder | LeaseError::WrongEpoch
        ))
    ));
    #[cfg(unix)]
    {
        assert_eq!(
            mode(&a.root().join("f.txt")) & 0o222,
            0,
            "old holder is read-only"
        );
        assert_ne!(
            mode(&b.root().join("f.txt")) & 0o200,
            0,
            "new holder may write"
        );
    }

    b.write("f.txt", b"v2 by b", 60);
    let report = b.engine.scan().await.unwrap();
    assert_eq!((report.changed, report.lease_violations), (1, 0));
    round(&a, &b).await;
    assert_eq!(a.read("f.txt"), b"v2 by b");
    assert_eq!(
        a.engine
            .lease_state("f.txt")
            .unwrap()
            .unwrap()
            .holder_device,
        Some(b.device)
    );

    let release = b.engine.release_lease("f.txt").unwrap();
    a.engine.accept_lease_transfer(&release).unwrap();
    assert_eq!(a.engine.lease_state("f.txt").unwrap().unwrap().holder, 0);
    a.engine.claim_released_lease("f.txt").unwrap();
    assert_eq!(a.engine.lease_state("f.txt").unwrap().unwrap().epoch, 4);
}
