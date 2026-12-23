// SPDX-License-Identifier: AGPL-3.0-only
use plaza_core::blocks::MIN_BLOCK_SIZE;

use super::*;
use crate::SyncError;
use crate::fsutil::conflict_name;

fn big() -> usize {
    usize::try_from(MIN_BLOCK_SIZE).unwrap() * 2 + 17
}

#[tokio::test]
async fn create_modify_delete_converge() {
    // verifies REQ-SYN-001, REQ-SYN-002, REQ-SYN-004
    let (a, b) = pair(Setup::default());
    a.write("docs/readme.txt", b"hello", 1);
    a.write("big.bin", &pattern(big(), 1), 2);
    a.write("empty", b"", 3);
    fs::create_dir_all(a.root().join("empty-dir")).unwrap();
    round(&a, &b).await;
    assert_eq!(tree(a.root()), tree(b.root()));
    assert_eq!(b.local("big.bin").unwrap().blocks.len(), 3);

    a.write("big.bin", &pattern(big(), 2), 10);
    a.write("docs/readme.txt", b"hello again", 11);
    round(&a, &b).await;
    assert_eq!(tree(a.root()), tree(b.root()));
    assert_eq!(b.read("docs/readme.txt"), b"hello again");

    fs::remove_file(a.root().join("docs/readme.txt")).unwrap();
    fs::remove_dir(a.root().join("docs")).unwrap();
    round(&a, &b).await;
    assert_eq!(tree(a.root()), tree(b.root()));
    assert!(!b.root().join("docs").exists());
    let tomb = b.local("docs/readme.txt").unwrap();
    assert!(
        tomb.deleted && tomb.blocks.is_empty(),
        "tombstone kept on the receiver"
    );
    assert!(a.engine.need().unwrap().is_empty());
    assert!(b.engine.need().unwrap().is_empty());
}

#[tokio::test]
async fn rename_reuses_local_blocks() {
    // verifies REQ-PRF-001
    let (a, b) = pair(Setup::default());
    a.write("a.bin", &pattern(big(), 7), 1);
    round(&a, &b).await;
    fs::rename(a.root().join("a.bin"), a.root().join("b.bin")).unwrap();
    a.engine.scan().await.unwrap();
    announce(&a, &b);
    let source = a.source();
    let report = b.engine.pull(&source).await.unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(
        source.fetches(),
        0,
        "renamed content must come from local blocks"
    );
    assert_eq!(report.reused_blocks, 3);
    assert_eq!(tree(a.root()), tree(b.root()));
}

#[tokio::test]
async fn corrupt_blocks_are_rejected() {
    // verifies REQ-SYN-002
    let (a, b) = pair(Setup::default());
    a.write("f.txt", b"content", 1);
    a.engine.scan().await.unwrap();
    announce(&a, &b);
    let mut source = a.source();
    source.corrupt = true;
    let report = b.engine.pull(&source).await.unwrap();
    assert_eq!(report.errors.len(), 1);
    assert!(matches!(
        report.errors[0].error,
        SyncError::HashMismatch { index: 0, .. }
    ));
    assert!(!b.root().join("f.txt").exists());
    assert!(b.local("f.txt").is_none());
}

#[tokio::test]
async fn concurrent_edit_keeps_both_with_same_winner() {
    // verifies REQ-SYN-005
    let (a, b) = pair(Setup::default());
    a.write("f.txt", b"base", 1);
    round(&a, &b).await;
    a.write("f.txt", b"edit from a", 20);
    b.write("f.txt", b"edit from b, later", 30);
    round(&a, &b).await;
    round(&a, &b).await;
    assert_eq!(tree(a.root()), tree(b.root()));
    assert_eq!(
        a.read("f.txt"),
        b"edit from b, later",
        "newer modification wins"
    );
    let files = a.store.files(a.folder(), LOCAL_DEVICE).unwrap();
    let copies: Vec<_> = files
        .iter()
        .filter(|f| f.name.contains(".plaza-conflict-"))
        .collect();
    assert_eq!(copies.len(), 1);
    let expected = conflict_name(
        "f.txt",
        i64::try_from(BASE_TIME + 20).unwrap(),
        a.device.short_id().value(),
        1,
    );
    assert_eq!(copies[0].name, expected);
    assert_eq!(b.read(&expected), b"edit from a");
    assert_eq!(a.engine.status().unwrap().conflicts, 1);
    assert_eq!(b.engine.status().unwrap().conflicts, 1);
}

#[tokio::test]
async fn ignore_patterns_are_not_synced_or_changed() {
    // verifies REQ-SYN-006
    let (a, b) = pair(Setup::default());
    fs::write(a.root().join(".plazaignore"), "*.tmp\n/build\n").unwrap();
    fs::write(b.root().join(".plazaignore"), "secret.txt\n").unwrap();
    a.write("x.tmp", b"t", 1);
    a.write("keep.txt", b"k", 1);
    a.write("build/out.o", b"o", 1);
    a.write("src/build/y", b"y", 1);
    a.write("secret.txt", b"s", 1);
    round(&a, &b).await;
    let names: Vec<_> = a
        .store
        .files(a.folder(), LOCAL_DEVICE)
        .unwrap()
        .into_iter()
        .map(|f| f.name)
        .collect();
    assert_eq!(
        names,
        vec!["keep.txt", "secret.txt", "src", "src/build", "src/build/y"]
    );
    let got: Vec<_> = tree(b.root()).into_keys().collect();
    assert_eq!(got, vec!["keep.txt", "src", "src/build", "src/build/y"]);
}

#[tokio::test]
async fn versioning_keeps_newest_n() {
    // verifies REQ-SYN-008
    let keep = 2;
    let (a, b) = pair(Setup {
        keep,
        ..Setup::default()
    });
    a.write("f.txt", b"v0", 1);
    round(&a, &b).await;
    for i in 1..=3u64 {
        a.write("f.txt", format!("v{i}").as_bytes(), 1 + i);
        round(&a, &b).await;
    }
    let versions = b.engine.list_versions("f.txt").unwrap();
    assert_eq!(versions.len(), usize::try_from(keep).unwrap());
    assert_eq!(fs::read(&versions[0].path).unwrap(), b"v2");
    assert_eq!(fs::read(&versions[1].path).unwrap(), b"v1");
    b.engine
        .restore_version("f.txt", &versions[1].stamp)
        .unwrap();
    assert_eq!(b.read("f.txt"), b"v1");
}

#[tokio::test]
async fn traversal_and_symlinked_parents_are_refused() {
    // verifies REQ-SYN-011
    let (a, b) = pair(Setup::default());
    let outside = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(outside.path(), b.root().join("link")).unwrap();
    a.write("payload", b"evil", 1);
    a.engine.scan().await.unwrap();
    let good = a.local("payload").unwrap();
    let mut bad = Vec::new();
    for name in [
        "../escape.txt",
        "a/../../escape.txt",
        "/abs.txt",
        "link/x.txt",
        ".plaza/tmp/x",
    ] {
        let mut f = good.clone();
        f.name = name.to_string();
        bad.push(f);
    }
    let attacker = DeviceId::new([66; 32]);
    b.store
        .apply_remote_index(b.folder(), attacker, &bad, true, IndexState::default())
        .unwrap();
    let report = b.engine.pull(&a.source()).await.unwrap();
    let expected = if cfg!(unix) { 4 } else { 3 };
    assert_eq!(report.errors.len(), expected, "{:?}", report.errors);
    assert!(
        fs::read_dir(outside.path()).unwrap().next().is_none(),
        "nothing written through the symlink"
    );
    assert!(!b.root().parent().unwrap().join("escape.txt").exists());
}

#[tokio::test]
async fn local_change_since_scan_is_not_overwritten() {
    // verifies REQ-SYN-005
    let (a, b) = pair(Setup::default());
    a.write("f.txt", b"one", 1);
    round(&a, &b).await;
    a.write("f.txt", b"two", 2);
    a.engine.scan().await.unwrap();
    announce(&a, &b);
    b.write("f.txt", b"unscanned local edit", 3);
    let report = b.engine.pull(&a.source()).await.unwrap();
    assert!(matches!(
        report.errors[0].error,
        SyncError::ChangedSinceScan(_)
    ));
    assert_eq!(b.read("f.txt"), b"unscanned local edit");
}

#[tokio::test]
async fn write_delete_and_status() {
    let (a, b) = pair(Setup::default());
    let report = a.engine.write_file("d/new.txt", b"hi").unwrap();
    assert_eq!(report.changed, 2, "the directory and the file");
    assert!(a.engine.write_file("../x", b"no").is_err());
    let s = a.engine.status().unwrap();
    assert_eq!((s.local_files, s.local_bytes, s.global_files), (2, 2, 2));
    assert_eq!(s.last_scan, None);
    announce(&a, &b);
    let s = b.engine.status().unwrap();
    assert_eq!((s.need_files, s.need_bytes, s.local_files), (2, 2, 0));
    assert_eq!(b.engine.global_list("d").unwrap().len(), 2);
    let report = a.engine.delete_file("d/new.txt").unwrap();
    assert_eq!(report.deleted, 1);
    a.engine.scan_blocking().unwrap();
    assert!(a.engine.status().unwrap().last_scan.is_some());
}
