//! Platform-neutral orchestration for the bounded two-peer folder-sync MVP.
//!
//! Native shells decide when to call these operations. In particular, an Android shell should
//! schedule a foreground or resumable job rather than assuming a permanent daemon.

use crate::folder_sync::{
    FolderError, FolderSnapshot, FolderSyncState, ReconcileAction, SnapshotEntry, install_received,
    load_state, reconcile, save_state, snapshot,
};
use crate::transport::{
    IrohTransport, MAX_FRAME_BYTES, TransportConfig, TransportError, TransportRequest,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{Display, Formatter};
use std::fs;
use std::path::{Path, PathBuf};

const CONFIG_FILE: &str = "mvp-config.json";
pub const MAX_FILE_BYTES: u64 = 256 * 1024;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct MvpConfig {
    pub repository_id: String,
    pub folder: PathBuf,
    pub allowed_peers: BTreeSet<String>,
    #[serde(default)]
    pub peer_addresses: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MvpStatus {
    pub repository_id: String,
    pub folder: PathBuf,
    pub files: usize,
    pub peers: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MvpPeer {
    pub device_id: String,
    pub address: String,
}

/// A receiver which remains reachable until its owner closes it.
///
/// Native shells own its lifetime and may serve one request at a time in a task.
pub struct Receiver {
    transport: IrohTransport,
    folder: PathBuf,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MvpError(String);

impl Display for MvpError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for MvpError {}

impl From<String> for MvpError {
    fn from(value: String) -> Self {
        Self(value)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct WireFile {
    entry: SnapshotEntry,
    bytes: Vec<u8>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct SyncRequest {
    base: FolderSnapshot,
    snapshot: FolderSnapshot,
    files: Vec<WireFile>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct SyncResponse {
    base: FolderSnapshot,
    snapshot: FolderSnapshot,
    files: Vec<WireFile>,
}

pub fn initialize(
    state_dir: &Path,
    repository_id: String,
    folder: PathBuf,
) -> Result<(), MvpError> {
    if !fs::metadata(&folder)
        .map_err(|error| MvpError(error.to_string()))?
        .is_dir()
    {
        return Err(MvpError("folder must be an existing directory".to_owned()));
    }
    save_config(
        state_dir,
        &MvpConfig {
            repository_id,
            folder,
            allowed_peers: BTreeSet::new(),
            peer_addresses: BTreeMap::new(),
        },
    )
}

pub async fn identity(state_dir: PathBuf) -> Result<String, MvpError> {
    let config = load_config(&state_dir)?;
    let transport = open_transport(state_dir, &config).await?;
    let address = transport.node_address().map_err(transport_error)?;
    transport.close().await;
    Ok(address)
}

pub fn add_peer(state_dir: &Path, address: &str) -> Result<(), MvpError> {
    let endpoint = IrohTransport::parse_node_address(address).map_err(transport_error)?;
    let mut config = load_config(state_dir)?;
    let device_id = endpoint.id.to_string();
    config.allowed_peers.insert(device_id.clone());
    config.peer_addresses.insert(device_id, address.to_owned());
    save_config(state_dir, &config)
}

pub fn paired_peers(state_dir: &Path) -> Result<Vec<MvpPeer>, MvpError> {
    let config = load_config(state_dir)?;
    Ok(config
        .peer_addresses
        .into_iter()
        .map(|(device_id, address)| MvpPeer { device_id, address })
        .collect())
}

pub fn set_folder(state_dir: &Path, folder: PathBuf) -> Result<(), MvpError> {
    if !fs::metadata(&folder)
        .map_err(|error| MvpError(error.to_string()))?
        .is_dir()
    {
        return Err(MvpError("folder must be an existing directory".to_owned()));
    }
    let mut config = load_config(state_dir)?;
    config.folder = folder;
    save_config(state_dir, &config)
}

pub async fn receiver(state_dir: PathBuf) -> Result<Receiver, MvpError> {
    let config = load_config(&state_dir)?;
    let transport = open_transport(state_dir, &config).await?;
    Ok(Receiver {
        transport,
        folder: config.folder,
    })
}

impl Receiver {
    pub fn address(&self) -> Result<String, MvpError> {
        self.transport.node_address().map_err(transport_error)
    }

    pub async fn serve_once(&self) -> Result<(), MvpError> {
        self.transport
            .serve_once(|request| handle_sync(&self.folder, request))
            .await
            .map_err(transport_error)
    }

    pub async fn close(&self) {
        self.transport.close().await;
    }
}

pub async fn serve_once(state_dir: PathBuf) -> Result<(), MvpError> {
    let receiver = receiver(state_dir).await?;
    let result = receiver.serve_once().await;
    receiver.close().await;
    result
}

pub async fn synchronize(state_dir: PathBuf, address: &str) -> Result<(), MvpError> {
    #[cfg(feature = "otel-export")]
    let started = std::time::Instant::now();
    let span = tracing::info_span!(
        "plaza.sync",
        operation = "sync",
        outcome = tracing::field::Empty
    );
    use tracing::Instrument as _;
    let result = async {
        let config = load_config(&state_dir)?;
        let request = encode_request(&config.folder)?;
        let transport = open_transport(state_dir.clone(), &config).await?;
        let address = IrohTransport::parse_node_address(address).map_err(transport_error)?;
        let remote_id = address.id.to_string();
        let response = transport
            .request(address, request)
            .await
            .map_err(transport_error)?;
        transport.close().await;
        let response: SyncResponse =
            serde_json::from_slice(&response).map_err(|error| MvpError(error.to_string()))?;
        let config = load_config(&state_dir)?;
        apply_remote(
            &config.folder,
            &response.base,
            &response.snapshot,
            response.files,
            &remote_id,
        )
    }
    .instrument(span.clone())
    .await;
    span.record("outcome", if result.is_ok() { "ok" } else { "error" });
    #[cfg(feature = "otel-export")]
    crate::telemetry::record_sync_result(result.is_ok());
    #[cfg(feature = "otel-export")]
    {
        use crate::telemetry_metrics::{OUTCOME_OK, metrics, outcome_attribute};
        let outcome = if result.is_ok() { OUTCOME_OK } else { "error" };
        metrics().sync_duration.record(
            started.elapsed().as_secs_f64(),
            &[outcome_attribute(outcome)],
        );
    }
    result
}

pub fn status(state_dir: &Path) -> Result<MvpStatus, MvpError> {
    let config = load_config(state_dir)?;
    let current = snapshot(&config.folder, MAX_FILE_BYTES).map_err(folder_error)?;
    Ok(MvpStatus {
        repository_id: config.repository_id,
        folder: config.folder,
        files: current.entries.len(),
        peers: config.allowed_peers.len(),
    })
}

fn config_path(state_dir: &Path) -> PathBuf {
    state_dir.join(CONFIG_FILE)
}

fn save_config(state_dir: &Path, config: &MvpConfig) -> Result<(), MvpError> {
    fs::create_dir_all(state_dir).map_err(|error| MvpError(error.to_string()))?;
    let bytes = serde_json::to_vec(config).map_err(|error| MvpError(error.to_string()))?;
    fs::write(config_path(state_dir), bytes).map_err(|error| MvpError(error.to_string()))
}

fn load_config(state_dir: &Path) -> Result<MvpConfig, MvpError> {
    let bytes = fs::read(config_path(state_dir)).map_err(|error| MvpError(error.to_string()))?;
    serde_json::from_slice(&bytes).map_err(|error| MvpError(error.to_string()))
}

fn state_or_empty(root: &Path) -> Result<FolderSnapshot, MvpError> {
    match load_state(root) {
        Ok(state) => Ok(state.base),
        Err(FolderError::StateMissing) => Ok(FolderSnapshot::default()),
        Err(error) => Err(folder_error(error)),
    }
}

fn wire_files(root: &Path, folder: &FolderSnapshot) -> Result<Vec<WireFile>, MvpError> {
    let mut files = Vec::new();
    for entry in &folder.entries {
        if entry.size > MAX_FILE_BYTES {
            return Err(MvpError(format!(
                "{} exceeds the MVP {} byte transfer limit",
                entry.path.as_str(),
                MAX_FILE_BYTES
            )));
        }
        let bytes = fs::read(root.join(entry.path.as_str()))
            .map_err(|error| MvpError(error.to_string()))?;
        files.push(WireFile {
            entry: entry.clone(),
            bytes,
        });
    }
    Ok(files)
}

fn encode_request(root: &Path) -> Result<Vec<u8>, MvpError> {
    let snapshot = snapshot(root, MAX_FILE_BYTES).map_err(folder_error)?;
    let request = SyncRequest {
        base: state_or_empty(root)?,
        files: wire_files(root, &snapshot)?,
        snapshot,
    };
    #[cfg(feature = "otel-export")]
    {
        use crate::telemetry_metrics::metrics;
        metrics().bytes_transferred_total.record(
            request
                .files
                .iter()
                .map(|file| u64::try_from(file.bytes.len()).unwrap_or(u64::MAX))
                .fold(0_u64, u64::saturating_add),
            &[],
        );
    }
    encode(&request)
}

fn apply_remote(
    root: &Path,
    base: &FolderSnapshot,
    remote: &FolderSnapshot,
    files: Vec<WireFile>,
    remote_device_id: &str,
) -> Result<(), MvpError> {
    let local = snapshot(root, MAX_FILE_BYTES).map_err(folder_error)?;
    #[cfg(feature = "otel-export")]
    let apply_span = tracing::info_span!(
        "plaza.apply",
        operation = "apply",
        outcome = tracing::field::Empty
    );
    #[cfg(feature = "otel-export")]
    let _entered_apply = apply_span.enter();
    let files = files
        .into_iter()
        .map(|file| (file.entry.path.as_str().to_owned(), file))
        .collect::<BTreeMap<_, _>>();
    let actions = reconcile(base, &local, remote, remote_device_id).map_err(folder_error)?;
    #[cfg(feature = "otel-export")]
    let mut installed: u64 = 0;
    #[cfg(feature = "otel-export")]
    let mut conflicts: u64 = 0;
    for action in actions {
        match action {
            ReconcileAction::Upload { .. } => {}
            ReconcileAction::Download { path, entry } => {
                #[cfg(feature = "otel-export")]
                {
                    installed = installed.saturating_add(1);
                }
                let file = files.get(path.as_str()).ok_or_else(|| {
                    MvpError(format!("missing remote bytes for {}", path.as_str()))
                })?;
                install_received(root, &path, &entry, &file.bytes, true).map_err(folder_error)?;
            }
            ReconcileAction::ConflictDownload {
                conflict_path,
                entry,
                ..
            } => {
                #[cfg(feature = "otel-export")]
                {
                    installed = installed.saturating_add(1);
                    conflicts = conflicts.saturating_add(1);
                }
                let conflict_span = tracing::info_span!("plaza.conflict");
                let _entered_conflict = conflict_span.enter();
                let file = files.get(entry.path.as_str()).ok_or_else(|| {
                    MvpError(format!("missing remote bytes for {}", entry.path.as_str()))
                })?;
                install_received(root, &conflict_path, &entry, &file.bytes, false)
                    .map_err(folder_error)?;
            }
        }
    }
    #[cfg(feature = "otel-export")]
    {
        use crate::telemetry_metrics::{OUTCOME_OK, metrics, outcome_attribute};
        metrics()
            .conflicts_preserved_total
            .record(conflicts, &[outcome_attribute(OUTCOME_OK)]);
        metrics()
            .files_synced_total
            .record(installed, &[outcome_attribute(OUTCOME_OK)]);
    }
    #[cfg(feature = "otel-export")]
    apply_span.record("outcome", "ok");
    let final_snapshot = snapshot(root, MAX_FILE_BYTES).map_err(folder_error)?;
    save_state(
        root,
        &FolderSyncState {
            base: final_snapshot,
        },
    )
    .map_err(folder_error)
}

fn handle_sync(root: &Path, request: TransportRequest) -> Result<Vec<u8>, TransportError> {
    let remote_id = request.remote_id;
    let request: SyncRequest = serde_json::from_slice(&request.payload)
        .map_err(|error| TransportError::Json(error.to_string()))?;
    let local_before = {
        let fetch_span = tracing::info_span!(
            "plaza.snapshot",
            operation = "snapshot",
            role = "receiver",
            files = tracing::field::Empty,
            outcome = tracing::field::Empty
        );
        let _entered_fetch = fetch_span.enter();
        let taken = snapshot(root, MAX_FILE_BYTES)
            .map_err(|error| TransportError::Json(error.to_string()))?;
        fetch_span.record("files", taken.entries.len());
        fetch_span.record("outcome", "ok");
        taken
    };
    let base = state_or_empty(root).map_err(|error| TransportError::Json(error.to_string()))?;
    apply_remote(root, &base, &request.snapshot, request.files, &remote_id)
        .map_err(|error| TransportError::Json(error.to_string()))?;
    let response_files =
        wire_files(root, &local_before).map_err(|error| TransportError::Json(error.to_string()))?;
    #[cfg(feature = "otel-export")]
    {
        use crate::telemetry_metrics::metrics;
        metrics().bytes_transferred_total.record(
            response_files
                .iter()
                .map(|file| u64::try_from(file.bytes.len()).unwrap_or(u64::MAX))
                .fold(0_u64, u64::saturating_add),
            &[],
        );
        metrics()
            .files_synced_total
            .record(u64::try_from(response_files.len()).unwrap_or(u64::MAX), &[]);
    }
    let response = SyncResponse {
        base,
        files: response_files,
        snapshot: local_before,
    };
    encode_transport(&response)
}

async fn open_transport(state_dir: PathBuf, config: &MvpConfig) -> Result<IrohTransport, MvpError> {
    IrohTransport::open(TransportConfig {
        state_dir,
        repository_id: config.repository_id.clone(),
        allowed_peers: config.allowed_peers.clone(),
    })
    .await
    .map_err(transport_error)
}

fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>, MvpError> {
    let bytes = serde_json::to_vec(value).map_err(|error| MvpError(error.to_string()))?;
    if bytes.len() > MAX_FRAME_BYTES {
        return Err(MvpError(
            "MVP sync request exceeds the 1 MiB frame limit".to_owned(),
        ));
    }
    Ok(bytes)
}

fn encode_transport<T: Serialize>(value: &T) -> Result<Vec<u8>, TransportError> {
    let bytes =
        serde_json::to_vec(value).map_err(|error| TransportError::Json(error.to_string()))?;
    if bytes.len() > MAX_FRAME_BYTES {
        return Err(TransportError::LimitExceeded);
    }
    Ok(bytes)
}

fn folder_error(error: FolderError) -> MvpError {
    MvpError(error.to_string())
}

fn transport_error(error: TransportError) -> MvpError {
    MvpError(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temporary_directory(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!("plaza-mvp-{label}-{nanos}"));
        fs::create_dir_all(&directory).expect("create temporary directory");
        directory
    }

    #[test]
    fn initialized_configuration_is_available_to_a_native_shell() {
        let state = temporary_directory("state");
        let folder = temporary_directory("folder");
        initialize(&state, "repository".to_owned(), folder.clone()).expect("initialize");
        let current = status(&state).expect("status");
        assert_eq!(current.repository_id, "repository");
        assert_eq!(current.folder, folder);
        fs::remove_dir_all(state).expect("cleanup state");
        fs::remove_dir_all(folder).expect("cleanup folder");
    }

    #[test]
    fn native_shell_can_remember_peer_addresses_and_change_its_folder() {
        let state = temporary_directory("pair-state");
        let first_folder = temporary_directory("first-folder");
        let second_folder = temporary_directory("second-folder");
        initialize(&state, "repository".to_owned(), first_folder.clone()).expect("initialize");
        let device_id = "device".to_owned();
        let address = "remembered-address".to_owned();
        let mut addresses = BTreeMap::new();
        addresses.insert(device_id.clone(), address.clone());
        let mut allowed_peers = BTreeSet::new();
        allowed_peers.insert(device_id.clone());
        save_config(
            &state,
            &MvpConfig {
                repository_id: "repository".to_owned(),
                folder: second_folder.clone(),
                allowed_peers,
                peer_addresses: addresses,
            },
        )
        .expect("save peer");
        set_folder(&state, second_folder.clone()).expect("change folder");
        assert_eq!(
            status(&state).expect("status").folder,
            second_folder.clone()
        );
        assert_eq!(
            paired_peers(&state).expect("peers"),
            vec![MvpPeer { device_id, address }]
        );
        fs::remove_dir_all(state).expect("cleanup state");
        fs::remove_dir_all(first_folder).expect("cleanup first folder");
        fs::remove_dir_all(second_folder).expect("cleanup folder");
    }
}
