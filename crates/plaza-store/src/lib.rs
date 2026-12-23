// SPDX-License-Identifier: AGPL-3.0-only
//! The local index of a Plaza node, kept in one redb file.
//!
//! The store holds folders, devices, one file index per (folder, device), the local
//! sequence and block tables, ACL ops and small config blobs. It makes no sync decisions.

mod error;
mod files;
mod records;

use std::fmt;
use std::path::Path;
use std::sync::Arc;

use plaza_proto::ids::{DeviceId, FolderId, OpId};
use redb::backends::InMemoryBackend;
use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition};
use serde::Serialize;
use serde::de::DeserializeOwned;

pub use error::{Result, StoreError};
pub use files::IndexState;
pub use records::{DEFAULT_VERSIONS_KEEP, DeviceRecord, FolderKind, FolderRecord, WriteMode};

use crate::error::db;

/// The device id under which the local device's own index is kept.
pub const LOCAL_DEVICE: DeviceId = DeviceId::new([0; 32]);

type Bytes = TableDefinition<'static, &'static [u8], &'static [u8]>;

const FOLDERS: Bytes = TableDefinition::new("folders");
const DEVICES: Bytes = TableDefinition::new("devices");
const FILES: Bytes = TableDefinition::new("files");
const SEQUENCES: Bytes = TableDefinition::new("sequences");
const BLOCKS: Bytes = TableDefinition::new("blocks");
const STATES: Bytes = TableDefinition::new("index_states");
const ACL: Bytes = TableDefinition::new("acl_ops");
const KV: Bytes = TableDefinition::new("kv");
const COUNTERS: TableDefinition<'static, &'static [u8], u64> = TableDefinition::new("counters");

/// A handle to the index database. Clones share one database.
#[derive(Clone)]
pub struct Store {
    db: Arc<Database>,
}

impl fmt::Debug for Store {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Store(..)")
    }
}

impl Store {
    /// Opens or creates the database at `path`. Fails when the file cannot be opened.
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Database::create(path).map_err(db)?)
    }

    /// Opens an empty in-memory database.
    pub fn open_temporary() -> Result<Self> {
        Self::init(
            Database::builder()
                .create_with_backend(InMemoryBackend::new())
                .map_err(db)?,
        )
    }

    fn init(database: Database) -> Result<Self> {
        let txn = database.begin_write().map_err(db)?;
        for def in [FOLDERS, DEVICES, FILES, SEQUENCES, BLOCKS, STATES, ACL, KV] {
            txn.open_table(def).map_err(db)?;
        }
        txn.open_table(COUNTERS).map_err(db)?;
        txn.commit().map_err(db)?;
        Ok(Self {
            db: Arc::new(database),
        })
    }

    /// Stores a folder record, replacing one with the same id.
    pub fn put_folder(&self, record: &FolderRecord) -> Result<()> {
        self.put_json(FOLDERS, "folders", record.id.as_bytes(), record)
    }

    /// The folder record with `id`.
    pub fn folder(&self, id: FolderId) -> Result<Option<FolderRecord>> {
        self.get_json(FOLDERS, "folders", id.as_bytes())
    }

    /// Every folder record, ordered by id.
    pub fn folders(&self) -> Result<Vec<FolderRecord>> {
        self.list_json(FOLDERS, "folders")
    }

    /// Removes a folder record and every index entry, state and ACL op of the folder.
    pub fn remove_folder(&self, id: FolderId) -> Result<()> {
        let local = self.files(id, LOCAL_DEVICE)?;
        let txn = self.db.begin_write().map_err(db)?;
        {
            txn.open_table(FOLDERS)
                .map_err(db)?
                .remove(id.as_bytes().as_slice())
                .map_err(db)?;
            let mut blocks = txn.open_table(BLOCKS).map_err(db)?;
            for f in &local {
                files::remove_blocks(&mut blocks, id, f)?;
            }
            for def in [FILES, SEQUENCES, STATES, ACL] {
                let mut table = txn.open_table(def).map_err(db)?;
                for key in prefixed_keys(&table, id.as_bytes())? {
                    table.remove(key.as_slice()).map_err(db)?;
                }
            }
            txn.open_table(COUNTERS)
                .map_err(db)?
                .remove(id.as_bytes().as_slice())
                .map_err(db)?;
        }
        txn.commit().map_err(db)
    }

    /// Stores a device record, replacing one with the same id.
    pub fn put_device(&self, record: &DeviceRecord) -> Result<()> {
        self.put_json(DEVICES, "devices", record.id.as_bytes(), record)
    }

    /// The device record with `id`.
    pub fn device(&self, id: DeviceId) -> Result<Option<DeviceRecord>> {
        self.get_json(DEVICES, "devices", id.as_bytes())
    }

    /// Every device record, ordered by id.
    pub fn devices(&self) -> Result<Vec<DeviceRecord>> {
        self.list_json(DEVICES, "devices")
    }

    /// Stores an encoded `Signed(AclOp)`. Returns false when the op was already stored.
    pub fn put_acl_op(&self, folder: FolderId, op: OpId, encoded: &[u8]) -> Result<bool> {
        let key = concat(&[folder.as_bytes(), op.as_bytes()]);
        let txn = self.db.begin_write().map_err(db)?;
        let added = {
            let mut table = txn.open_table(ACL).map_err(db)?;
            let known = table.get(key.as_slice()).map_err(db)?.is_some();
            if !known {
                table.insert(key.as_slice(), encoded).map_err(db)?;
            }
            !known
        };
        txn.commit().map_err(db)?;
        Ok(added)
    }

    /// Every stored ACL op of `folder`, ordered by op id.
    pub fn acl_ops(&self, folder: FolderId) -> Result<Vec<Vec<u8>>> {
        let txn = self.db.begin_read().map_err(db)?;
        let table = txn.open_table(ACL).map_err(db)?;
        Ok(prefixed(&table, folder.as_bytes())?
            .into_iter()
            .map(|(_, v)| v)
            .collect())
    }

    /// Stores a config blob under `key`.
    pub fn put_kv(&self, key: &str, value: &[u8]) -> Result<()> {
        let txn = self.db.begin_write().map_err(db)?;
        txn.open_table(KV)
            .map_err(db)?
            .insert(key.as_bytes(), value)
            .map_err(db)?;
        txn.commit().map_err(db)
    }

    /// The config blob under `key`.
    pub fn kv(&self, key: &str) -> Result<Option<Vec<u8>>> {
        let txn = self.db.begin_read().map_err(db)?;
        let table = txn.open_table(KV).map_err(db)?;
        Ok(table
            .get(key.as_bytes())
            .map_err(db)?
            .map(|g| g.value().to_vec()))
    }

    /// Removes the config blob under `key`.
    pub fn remove_kv(&self, key: &str) -> Result<()> {
        let txn = self.db.begin_write().map_err(db)?;
        txn.open_table(KV)
            .map_err(db)?
            .remove(key.as_bytes())
            .map_err(db)?;
        txn.commit().map_err(db)
    }

    fn put_json<T: Serialize>(
        &self,
        def: Bytes,
        name: &'static str,
        key: &[u8],
        value: &T,
    ) -> Result<()> {
        let bytes = serde_json::to_vec(value).map_err(|source| StoreError::Json {
            table: name,
            source,
        })?;
        let txn = self.db.begin_write().map_err(db)?;
        txn.open_table(def)
            .map_err(db)?
            .insert(key, bytes.as_slice())
            .map_err(db)?;
        txn.commit().map_err(db)
    }

    fn get_json<T: DeserializeOwned>(
        &self,
        def: Bytes,
        name: &'static str,
        key: &[u8],
    ) -> Result<Option<T>> {
        let txn = self.db.begin_read().map_err(db)?;
        let table = txn.open_table(def).map_err(db)?;
        let Some(guard) = table.get(key).map_err(db)? else {
            return Ok(None);
        };
        serde_json::from_slice(guard.value())
            .map(Some)
            .map_err(|source| StoreError::Json {
                table: name,
                source,
            })
    }

    fn list_json<T: DeserializeOwned>(&self, def: Bytes, name: &'static str) -> Result<Vec<T>> {
        let txn = self.db.begin_read().map_err(db)?;
        let table = txn.open_table(def).map_err(db)?;
        prefixed(&table, &[])?
            .into_iter()
            .map(|(_, v)| {
                serde_json::from_slice(&v).map_err(|source| StoreError::Json {
                    table: name,
                    source,
                })
            })
            .collect()
    }
}

fn concat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

fn prefixed<T: ReadableTable<&'static [u8], &'static [u8]>>(
    table: &T,
    prefix: &[u8],
) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
    let mut out = Vec::new();
    for item in table.range(prefix..).map_err(db)? {
        let (k, v) = item.map_err(db)?;
        if !k.value().starts_with(prefix) {
            break;
        }
        out.push((k.value().to_vec(), v.value().to_vec()));
    }
    Ok(out)
}

fn prefixed_keys<T: ReadableTable<&'static [u8], &'static [u8]>>(
    table: &T,
    prefix: &[u8],
) -> Result<Vec<Vec<u8>>> {
    Ok(prefixed(table, prefix)?
        .into_iter()
        .map(|(k, _)| k)
        .collect())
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

    fn folder(id: u8) -> FolderRecord {
        FolderRecord {
            id: FolderId::new([id; 32]),
            label: "F".into(),
            path: "/tmp/f".into(),
            kind: FolderKind::SendReceive,
            write_mode: WriteMode::Open,
            genesis: vec![1, 2, 3],
            local_index_id: 7,
            versions_keep: DEFAULT_VERSIONS_KEEP,
            paused: false,
        }
    }

    #[test]
    fn folders_round_trip_and_remove() {
        let s = Store::open_temporary().unwrap();
        s.put_folder(&folder(2)).unwrap();
        s.put_folder(&folder(1)).unwrap();
        assert_eq!(s.folder(FolderId::new([1; 32])).unwrap(), Some(folder(1)));
        let ids: Vec<_> = s.folders().unwrap().into_iter().map(|f| f.id).collect();
        assert_eq!(ids, vec![FolderId::new([1; 32]), FolderId::new([2; 32])]);
        s.remove_folder(FolderId::new([1; 32])).unwrap();
        assert_eq!(s.folder(FolderId::new([1; 32])).unwrap(), None);
        assert_eq!(s.folders().unwrap().len(), 1);
    }

    #[test]
    fn devices_round_trip() {
        let s = Store::open_temporary().unwrap();
        let d = DeviceRecord {
            id: DeviceId::new([3; 32]),
            name: "laptop".into(),
            persona: None,
            certificate: Some(vec![9]),
            addresses: vec!["a".into()],
            last_seen: 5,
        };
        s.put_device(&d).unwrap();
        assert_eq!(s.device(d.id).unwrap(), Some(d.clone()));
        assert_eq!(s.devices().unwrap(), vec![d]);
    }

    #[test]
    fn acl_ops_idempotent() {
        let s = Store::open_temporary().unwrap();
        let f = FolderId::new([1; 32]);
        assert!(s.put_acl_op(f, OpId::new([2; 32]), b"b").unwrap());
        assert!(!s.put_acl_op(f, OpId::new([2; 32]), b"other").unwrap());
        assert!(s.put_acl_op(f, OpId::new([1; 32]), b"a").unwrap());
        assert!(
            s.put_acl_op(FolderId::new([2; 32]), OpId::new([1; 32]), b"x")
                .unwrap()
        );
        assert_eq!(s.acl_ops(f).unwrap(), vec![b"a".to_vec(), b"b".to_vec()]);
    }

    #[test]
    fn kv_round_trip() {
        let s = Store::open_temporary().unwrap();
        s.put_kv("config", b"{}").unwrap();
        assert_eq!(s.kv("config").unwrap(), Some(b"{}".to_vec()));
        s.remove_kv("config").unwrap();
        assert_eq!(s.kv("config").unwrap(), None);
    }

    #[test]
    fn file_backed_store_persists() {
        let dir = std::env::temp_dir().join(format!("plaza-store-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("index.redb");
        {
            let s = Store::open(&path).unwrap();
            s.put_kv("k", b"v").unwrap();
        }
        let s = Store::open(&path).unwrap();
        assert_eq!(s.kv("k").unwrap(), Some(b"v".to_vec()));
        drop(s);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
