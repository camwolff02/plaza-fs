// SPDX-License-Identifier: AGPL-3.0-only
//! File indexes per (folder, device), the local sequence table and the block table.

use std::collections::BTreeSet;

use plaza_proto::ids::{DeviceId, FolderId};
use plaza_proto::v1;
use prost::Message;
use redb::{ReadableDatabase, ReadableTable, Table};
use serde::{Deserialize, Serialize};

use crate::error::{Result, StoreError, db};
use crate::{
    BLOCKS, COUNTERS, FILES, LOCAL_DEVICE, SEQUENCES, STATES, Store, concat, prefixed,
    prefixed_keys,
};

const ID_LEN: usize = 32;

/// What a peer announced about its index of one folder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexState {
    /// The index id; a new id means the peer's sequence numbers restarted.
    pub index_id: u64,
    /// The highest sequence number received.
    pub max_sequence: i64,
}

impl Store {
    /// Records local changes, giving each the next local sequence number of the folder.
    ///
    /// Returns the entries as stored. The sequence and block tables are updated in the
    /// same transaction (REQ-SYN-003, REQ-PRF-001).
    pub fn put_local(
        &self,
        folder: FolderId,
        files: Vec<v1::FileInfo>,
    ) -> Result<Vec<v1::FileInfo>> {
        let txn = self.db.begin_write().map_err(db)?;
        let mut out = Vec::with_capacity(files.len());
        {
            let mut ft = txn.open_table(FILES).map_err(db)?;
            let mut st = txn.open_table(SEQUENCES).map_err(db)?;
            let mut bt = txn.open_table(BLOCKS).map_err(db)?;
            let mut ct = txn.open_table(COUNTERS).map_err(db)?;
            let mut next = ct
                .get(folder.as_bytes().as_slice())
                .map_err(db)?
                .map(|g| g.value())
                .unwrap_or(0);
            for mut f in files {
                let key = file_key(folder, LOCAL_DEVICE, &f.name);
                let old = match ft.get(key.as_slice()).map_err(db)? {
                    Some(g) => Some(decode(g.value())?),
                    None => None,
                };
                if let Some(old) = old {
                    if let Ok(seq) = u64::try_from(old.sequence) {
                        st.remove(seq_key(folder, seq).as_slice()).map_err(db)?;
                    }
                    remove_blocks(&mut bt, folder, &old)?;
                }
                next = next
                    .checked_add(1)
                    .ok_or(StoreError::SequenceOverflow(folder))?;
                f.sequence =
                    i64::try_from(next).map_err(|_| StoreError::SequenceOverflow(folder))?;
                ft.insert(key.as_slice(), f.encode_to_vec().as_slice())
                    .map_err(db)?;
                st.insert(seq_key(folder, next).as_slice(), f.name.as_bytes())
                    .map_err(db)?;
                insert_blocks(&mut bt, folder, &f)?;
                out.push(f);
            }
            ct.insert(folder.as_bytes().as_slice(), next).map_err(db)?;
        }
        txn.commit().map_err(db)?;
        Ok(out)
    }

    /// Removes the local entry for `name`, so the next pull fetches the global version.
    pub fn remove_local(&self, folder: FolderId, name: &str) -> Result<()> {
        let txn = self.db.begin_write().map_err(db)?;
        {
            let mut ft = txn.open_table(FILES).map_err(db)?;
            let key = file_key(folder, LOCAL_DEVICE, name);
            let old = match ft.remove(key.as_slice()).map_err(db)? {
                Some(g) => Some(decode(g.value())?),
                None => None,
            };
            if let Some(old) = old {
                if let Ok(seq) = u64::try_from(old.sequence) {
                    txn.open_table(SEQUENCES)
                        .map_err(db)?
                        .remove(seq_key(folder, seq).as_slice())
                        .map_err(db)?;
                }
                remove_blocks(&mut txn.open_table(BLOCKS).map_err(db)?, folder, &old)?;
            }
        }
        txn.commit().map_err(db)
    }

    /// The entry `name` in `device`'s index of `folder`.
    pub fn file(
        &self,
        folder: FolderId,
        device: DeviceId,
        name: &str,
    ) -> Result<Option<v1::FileInfo>> {
        let txn = self.db.begin_read().map_err(db)?;
        let table = txn.open_table(FILES).map_err(db)?;
        let key = file_key(folder, device, name);
        match table.get(key.as_slice()).map_err(db)? {
            Some(g) => decode(g.value()).map(Some),
            None => Ok(None),
        }
    }

    /// Every entry in `device`'s index of `folder`, sorted by name.
    pub fn files(&self, folder: FolderId, device: DeviceId) -> Result<Vec<v1::FileInfo>> {
        let txn = self.db.begin_read().map_err(db)?;
        let table = txn.open_table(FILES).map_err(db)?;
        let prefix = concat(&[folder.as_bytes(), device.as_bytes()]);
        prefixed(&table, &prefix)?
            .iter()
            .map(|(_, v)| decode(v))
            .collect()
    }

    /// Every name in any device's index of `folder`, sorted.
    pub fn names(&self, folder: FolderId) -> Result<Vec<String>> {
        let txn = self.db.begin_read().map_err(db)?;
        let table = txn.open_table(FILES).map_err(db)?;
        let mut names = BTreeSet::new();
        for key in prefixed_keys(&table, folder.as_bytes())? {
            let name = key
                .get(ID_LEN.saturating_mul(2)..)
                .ok_or(StoreError::CorruptKey("files"))?;
            names.insert(
                String::from_utf8(name.to_vec()).map_err(|_| StoreError::CorruptKey("files"))?,
            );
        }
        Ok(names.into_iter().collect())
    }

    /// The entries for `name` from the local index and every remote index, local first.
    pub fn entries(&self, folder: FolderId, name: &str) -> Result<Vec<(DeviceId, v1::FileInfo)>> {
        let mut out = Vec::new();
        for device in std::iter::once(LOCAL_DEVICE).chain(self.remote_devices(folder)?) {
            if let Some(f) = self.file(folder, device, name)? {
                out.push((device, f));
            }
        }
        Ok(out)
    }

    /// Up to `limit` local entries with a sequence number above `after`, in sequence order.
    pub fn local_since(
        &self,
        folder: FolderId,
        after: i64,
        limit: usize,
    ) -> Result<Vec<v1::FileInfo>> {
        let start = u64::try_from(after).unwrap_or(0).saturating_add(1);
        let txn = self.db.begin_read().map_err(db)?;
        let st = txn.open_table(SEQUENCES).map_err(db)?;
        let ft = txn.open_table(FILES).map_err(db)?;
        let mut out = Vec::new();
        for item in st.range(seq_key(folder, start).as_slice()..).map_err(db)? {
            if out.len() >= limit {
                break;
            }
            let (k, v) = item.map_err(db)?;
            if !k.value().starts_with(folder.as_bytes()) {
                break;
            }
            let name =
                std::str::from_utf8(v.value()).map_err(|_| StoreError::CorruptKey("sequences"))?;
            if let Some(g) = ft
                .get(file_key(folder, LOCAL_DEVICE, name).as_slice())
                .map_err(db)?
            {
                out.push(decode(g.value())?);
            }
        }
        Ok(out)
    }

    /// The highest local sequence number of `folder`, zero when nothing was recorded.
    pub fn local_sequence(&self, folder: FolderId) -> Result<i64> {
        let txn = self.db.begin_read().map_err(db)?;
        let ct = txn.open_table(COUNTERS).map_err(db)?;
        let n = ct
            .get(folder.as_bytes().as_slice())
            .map_err(db)?
            .map(|g| g.value())
            .unwrap_or(0);
        i64::try_from(n).map_err(|_| StoreError::SequenceOverflow(folder))
    }

    /// Local files holding a block with `hash`, as (folder, name, block index).
    pub fn find_block(&self, hash: &[u8; 32]) -> Result<Vec<(FolderId, String, u32)>> {
        let txn = self.db.begin_read().map_err(db)?;
        let table = txn.open_table(BLOCKS).map_err(db)?;
        let mut out = Vec::new();
        for key in prefixed_keys(&table, hash)? {
            let rest = key.get(ID_LEN..).ok_or(StoreError::CorruptKey("blocks"))?;
            let (folder, rest) = rest
                .split_at_checked(ID_LEN)
                .ok_or(StoreError::CorruptKey("blocks"))?;
            let (index, name) = rest
                .split_first_chunk::<4>()
                .ok_or(StoreError::CorruptKey("blocks"))?;
            let folder =
                FolderId::from_bytes(folder).map_err(|_| StoreError::CorruptKey("blocks"))?;
            let name =
                String::from_utf8(name.to_vec()).map_err(|_| StoreError::CorruptKey("blocks"))?;
            out.push((folder, name, u32::from_be_bytes(*index)));
        }
        Ok(out)
    }

    /// Stores a remote device's index entries and its announced state.
    ///
    /// With `full_replace` the device's previous entries for the folder are dropped first.
    /// Fails when `device` is [`LOCAL_DEVICE`].
    pub fn apply_remote_index(
        &self,
        folder: FolderId,
        device: DeviceId,
        files: &[v1::FileInfo],
        full_replace: bool,
        state: IndexState,
    ) -> Result<()> {
        if device == LOCAL_DEVICE {
            return Err(StoreError::LocalDeviceAsRemote);
        }
        let state_bytes = serde_json::to_vec(&state).map_err(|source| StoreError::Json {
            table: "index_states",
            source,
        })?;
        let txn = self.db.begin_write().map_err(db)?;
        {
            let mut ft = txn.open_table(FILES).map_err(db)?;
            if full_replace {
                let prefix = concat(&[folder.as_bytes(), device.as_bytes()]);
                for key in prefixed_keys(&ft, &prefix)? {
                    ft.remove(key.as_slice()).map_err(db)?;
                }
            }
            for f in files {
                ft.insert(
                    file_key(folder, device, &f.name).as_slice(),
                    f.encode_to_vec().as_slice(),
                )
                .map_err(db)?;
            }
            let key = concat(&[folder.as_bytes(), device.as_bytes()]);
            txn.open_table(STATES)
                .map_err(db)?
                .insert(key.as_slice(), state_bytes.as_slice())
                .map_err(db)?;
        }
        txn.commit().map_err(db)
    }

    /// The last index state stored for `device` in `folder`.
    pub fn remote_state(&self, folder: FolderId, device: DeviceId) -> Result<Option<IndexState>> {
        let txn = self.db.begin_read().map_err(db)?;
        let table = txn.open_table(STATES).map_err(db)?;
        let key = concat(&[folder.as_bytes(), device.as_bytes()]);
        match table.get(key.as_slice()).map_err(db)? {
            Some(g) => serde_json::from_slice(g.value())
                .map(Some)
                .map_err(|source| StoreError::Json {
                    table: "index_states",
                    source,
                }),
            None => Ok(None),
        }
    }

    /// The remote devices with an index of `folder`, ordered by id.
    pub fn remote_devices(&self, folder: FolderId) -> Result<Vec<DeviceId>> {
        let txn = self.db.begin_read().map_err(db)?;
        let table = txn.open_table(STATES).map_err(db)?;
        prefixed_keys(&table, folder.as_bytes())?
            .iter()
            .map(|k| {
                let id = k
                    .get(ID_LEN..)
                    .ok_or(StoreError::CorruptKey("index_states"))?;
                DeviceId::from_bytes(id).map_err(|_| StoreError::CorruptKey("index_states"))
            })
            .collect()
    }
}

pub(crate) fn remove_blocks(
    table: &mut Table<'_, &'static [u8], &'static [u8]>,
    folder: FolderId,
    f: &v1::FileInfo,
) -> Result<()> {
    for key in block_keys(folder, f) {
        table.remove(key.as_slice()).map_err(db)?;
    }
    Ok(())
}

fn insert_blocks(
    table: &mut Table<'_, &'static [u8], &'static [u8]>,
    folder: FolderId,
    f: &v1::FileInfo,
) -> Result<()> {
    if f.deleted || f.kind != i32::from(v1::FileKind::File) {
        return Ok(());
    }
    for key in block_keys(folder, f) {
        table.insert(key.as_slice(), [].as_slice()).map_err(db)?;
    }
    Ok(())
}

fn block_keys(folder: FolderId, f: &v1::FileInfo) -> Vec<Vec<u8>> {
    f.blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| b.hash.len() == ID_LEN)
        .filter_map(|(i, b)| {
            let index = u32::try_from(i).ok()?.to_be_bytes();
            Some(concat(&[
                &b.hash,
                folder.as_bytes(),
                &index,
                f.name.as_bytes(),
            ]))
        })
        .collect()
}

fn file_key(folder: FolderId, device: DeviceId, name: &str) -> Vec<u8> {
    concat(&[folder.as_bytes(), device.as_bytes(), name.as_bytes()])
}

fn seq_key(folder: FolderId, seq: u64) -> Vec<u8> {
    concat(&[folder.as_bytes(), &seq.to_be_bytes()])
}

fn decode(bytes: &[u8]) -> Result<v1::FileInfo> {
    v1::FileInfo::decode(bytes).map_err(|source| StoreError::Decode {
        table: "files",
        source,
    })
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
    use super::*;

    const F: FolderId = FolderId::new([1; 32]);
    const G: FolderId = FolderId::new([2; 32]);
    const REMOTE: DeviceId = DeviceId::new([9; 32]);

    fn file(name: &str, hashes: &[[u8; 32]]) -> v1::FileInfo {
        v1::FileInfo {
            name: name.into(),
            kind: i32::from(v1::FileKind::File),
            blocks: hashes
                .iter()
                .map(|h| v1::BlockInfo {
                    hash: h.to_vec(),
                    size: 1,
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn put_local_assigns_increasing_sequences() {
        // verifies REQ-SYN-003
        let s = Store::open_temporary().unwrap();
        let out = s
            .put_local(F, vec![file("a", &[]), file("b", &[])])
            .unwrap();
        assert_eq!(
            out.iter().map(|f| f.sequence).collect::<Vec<_>>(),
            vec![1, 2]
        );
        let again = s.put_local(F, vec![file("a", &[])]).unwrap();
        assert_eq!(again[0].sequence, 3);
        let other = s.put_local(G, vec![file("x", &[])]).unwrap();
        assert_eq!(other[0].sequence, 1);
        assert_eq!(s.local_sequence(F).unwrap(), 3);
        let since: Vec<_> = s
            .local_since(F, 0, 10)
            .unwrap()
            .into_iter()
            .map(|f| f.name)
            .collect();
        assert_eq!(since, vec!["b", "a"]);
        let since: Vec<_> = s
            .local_since(F, 2, 10)
            .unwrap()
            .into_iter()
            .map(|f| f.name)
            .collect();
        assert_eq!(since, vec!["a"]);
        assert_eq!(s.local_since(F, 0, 1).unwrap().len(), 1);
    }

    #[test]
    fn block_table_follows_local_entries() {
        // verifies REQ-PRF-001
        let s = Store::open_temporary().unwrap();
        let (h1, h2) = ([5; 32], [6; 32]);
        s.put_local(F, vec![file("dir/a", &[h1, h2])]).unwrap();
        assert_eq!(
            s.find_block(&h2).unwrap(),
            vec![(F, "dir/a".to_string(), 1)]
        );
        s.put_local(F, vec![file("dir/a", &[h2])]).unwrap();
        assert!(s.find_block(&h1).unwrap().is_empty());
        assert_eq!(
            s.find_block(&h2).unwrap(),
            vec![(F, "dir/a".to_string(), 0)]
        );
        let mut gone = file("dir/a", &[h2]);
        gone.deleted = true;
        s.put_local(F, vec![gone]).unwrap();
        assert!(s.find_block(&h2).unwrap().is_empty());
        s.put_local(F, vec![file("b", &[h1])]).unwrap();
        s.remove_local(F, "b").unwrap();
        assert!(s.find_block(&h1).unwrap().is_empty());
        assert_eq!(s.file(F, LOCAL_DEVICE, "b").unwrap(), None);
    }

    #[test]
    fn remote_index_replace_and_update() {
        let s = Store::open_temporary().unwrap();
        let st = IndexState {
            index_id: 4,
            max_sequence: 2,
        };
        s.apply_remote_index(F, REMOTE, &[file("a", &[]), file("b", &[])], true, st)
            .unwrap();
        s.apply_remote_index(F, REMOTE, &[file("c", &[])], false, st)
            .unwrap();
        assert_eq!(s.files(F, REMOTE).unwrap().len(), 3);
        s.apply_remote_index(
            F,
            REMOTE,
            &[file("z", &[])],
            true,
            IndexState {
                index_id: 5,
                max_sequence: 1,
            },
        )
        .unwrap();
        let names: Vec<_> = s
            .files(F, REMOTE)
            .unwrap()
            .into_iter()
            .map(|f| f.name)
            .collect();
        assert_eq!(names, vec!["z"]);
        assert_eq!(
            s.remote_state(F, REMOTE).unwrap(),
            Some(IndexState {
                index_id: 5,
                max_sequence: 1
            })
        );
        assert_eq!(s.remote_devices(F).unwrap(), vec![REMOTE]);
        assert!(s.remote_devices(G).unwrap().is_empty());
        assert!(matches!(
            s.apply_remote_index(F, LOCAL_DEVICE, &[], true, st),
            Err(StoreError::LocalDeviceAsRemote)
        ));
    }

    #[test]
    fn names_union_and_entries() {
        let s = Store::open_temporary().unwrap();
        s.put_local(F, vec![file("b", &[])]).unwrap();
        s.apply_remote_index(
            F,
            REMOTE,
            &[file("a", &[]), file("b", &[])],
            true,
            IndexState::default(),
        )
        .unwrap();
        assert_eq!(s.names(F).unwrap(), vec!["a", "b"]);
        let devices: Vec<_> = s
            .entries(F, "b")
            .unwrap()
            .into_iter()
            .map(|(d, _)| d)
            .collect();
        assert_eq!(devices, vec![LOCAL_DEVICE, REMOTE]);
        assert_eq!(s.files(F, LOCAL_DEVICE).unwrap().len(), 1);
    }
}
