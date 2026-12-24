// SPDX-License-Identifier: AGPL-3.0-only
use plaza_core::blocks::MIN_BLOCK_SIZE;

use super::*;

#[tokio::test]
async fn send_only_never_applies_remote_changes() {
    // verifies REQ-SYN-007
    let (a, b) = pair(Setup {
        kinds: [FolderKind::SendReceive, FolderKind::SendOnly],
        ..Setup::default()
    });
    a.write("from-a.txt", b"a", 1);
    b.write("from-b.txt", b"b", 1);
    round(&a, &b).await;
    assert!(b.engine.need().unwrap().is_empty());
    assert!(!b.root().join("from-a.txt").exists());
    assert_eq!(a.read("from-b.txt"), b"b");
}

#[tokio::test]
async fn receive_only_changes_are_not_announced_as_newer() {
    // verifies REQ-SYN-007
    let (a, b) = pair(Setup {
        kinds: [FolderKind::SendReceive, FolderKind::ReceiveOnly],
        ..Setup::default()
    });
    a.write("f.txt", b"original", 1);
    round(&a, &b).await;
    assert_eq!(b.read("f.txt"), b"original");
    b.write("f.txt", b"local edit", 5);
    b.engine.scan().await.unwrap();
    assert!(
        b.local("f.txt").unwrap().invalid,
        "receive-only change is marked invalid"
    );
    announce(&b, &a);
    assert!(a.engine.need().unwrap().is_empty());
    assert_eq!(
        a.engine.global("f.txt").unwrap().unwrap().blocks_hash,
        a.local("f.txt").unwrap().blocks_hash
    );
    assert_eq!(a.read("f.txt"), b"original");
}

#[tokio::test]
async fn on_demand_reads_without_full_copy() {
    // verifies REQ-SYN-007, REQ-SYN-002, REQ-RMT-001
    let (a, b) = pair(Setup {
        kinds: [FolderKind::SendReceive, FolderKind::OnDemand],
        ..Setup::default()
    });
    let min = usize::try_from(MIN_BLOCK_SIZE).unwrap();
    let data = pattern(min + 100, 9);
    a.write("dir/f.bin", &data, 1);
    round(&a, &b).await;
    assert!(b.root().join("dir").is_dir(), "directories are applied");
    assert!(
        !b.root().join("dir/f.bin").exists(),
        "content is not pulled"
    );
    assert_eq!(b.engine.global_list("").unwrap().len(), 2);

    let source = a.source();
    let got = b
        .engine
        .read_range("dir/f.bin", (min - 5) as u64, 10, &source)
        .await
        .unwrap();
    assert_eq!(got, data[min - 5..min + 5].to_vec());
    assert_eq!(source.fetches(), 2, "both covering blocks fetched");

    let cached = b.engine.materialize("dir/f.bin", &source).await.unwrap();
    assert_eq!(fs::read(&cached).unwrap(), data);
    let before = source.fetches();
    let tail = b
        .engine
        .read_range("dir/f.bin", (min + 90) as u64, 1000, &source)
        .await
        .unwrap();
    assert_eq!(tail, data[min + 90..].to_vec());
    assert_eq!(source.fetches(), before, "served from the cache");
    assert!(b.engine.read_range("missing", 0, 1, &source).await.is_err());
}
