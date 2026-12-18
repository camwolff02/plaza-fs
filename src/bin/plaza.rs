//! Command-line two-peer folder synchronization MVP.

use plaza_fs::folder_sync::{
    FolderError, FolderSnapshot, FolderSyncState, ReconcileAction, SnapshotEntry, install_received,
    load_state, reconcile, save_state, snapshot,
};
use plaza_fs::transport::{
    IrohTransport, MAX_FRAME_BYTES, TransportConfig, TransportError, TransportRequest,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

const CONFIG_FILE: &str = "mvp-config.json";
const MAX_FILE_BYTES: u64 = 256 * 1024;

#[derive(Clone, Debug, Deserialize, Serialize)]
struct MvpConfig {
    repository_id: String,
    folder: PathBuf,
    allowed_peers: BTreeSet<String>,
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

fn argument(
    arguments: &mut impl Iterator<Item = String>,
    name: &'static str,
) -> Result<String, String> {
    arguments.next().ok_or_else(|| format!("missing {name}"))
}

fn config_path(state_dir: &Path) -> PathBuf {
    state_dir.join(CONFIG_FILE)
}

fn save_config(state_dir: &Path, config: &MvpConfig) -> Result<(), String> {
    fs::create_dir_all(state_dir).map_err(|error| error.to_string())?;
    let bytes = serde_json::to_vec(config).map_err(|error| error.to_string())?;
    fs::write(config_path(state_dir), bytes).map_err(|error| error.to_string())
}

fn load_config(state_dir: &Path) -> Result<MvpConfig, String> {
    let bytes = fs::read(config_path(state_dir)).map_err(|error| error.to_string())?;
    serde_json::from_slice(&bytes).map_err(|error| error.to_string())
}

fn state_or_empty(root: &Path) -> Result<FolderSnapshot, String> {
    match load_state(root) {
        Ok(state) => Ok(state.base),
        Err(FolderError::StateMissing) => Ok(FolderSnapshot::default()),
        Err(error) => Err(error.to_string()),
    }
}

fn wire_files(root: &Path, folder: &FolderSnapshot) -> Result<Vec<WireFile>, String> {
    let mut files = Vec::new();
    for entry in &folder.entries {
        if entry.size > MAX_FILE_BYTES {
            return Err(format!(
                "{} exceeds the MVP {} byte transfer limit",
                entry.path.as_str(),
                MAX_FILE_BYTES
            ));
        }
        let bytes = fs::read(root.join(entry.path.as_str())).map_err(|error| error.to_string())?;
        files.push(WireFile {
            entry: entry.clone(),
            bytes,
        });
    }
    Ok(files)
}

fn encode_request(root: &Path) -> Result<Vec<u8>, String> {
    let snapshot = snapshot(root, MAX_FILE_BYTES).map_err(|error| error.to_string())?;
    let request = SyncRequest {
        base: state_or_empty(root)?,
        files: wire_files(root, &snapshot)?,
        snapshot,
    };
    #[cfg(feature = "otel-export")]
    plaza_fs::telemetry_metrics::metrics()
        .bytes_transferred_total
        .record(
            request
                .files
                .iter()
                .map(|file| u64::try_from(file.bytes.len()).unwrap_or(u64::MAX))
                .fold(0, u64::saturating_add),
            &[],
        );
    let bytes = serde_json::to_vec(&request).map_err(|error| error.to_string())?;
    if bytes.len() > MAX_FRAME_BYTES {
        return Err("MVP sync request exceeds the 1 MiB frame limit".to_owned());
    }
    Ok(bytes)
}

fn files_by_path(files: Vec<WireFile>) -> BTreeMap<String, WireFile> {
    files
        .into_iter()
        .map(|file| (file.entry.path.as_str().to_owned(), file))
        .collect()
}

fn apply_remote(
    root: &Path,
    base: &FolderSnapshot,
    remote: &FolderSnapshot,
    files: Vec<WireFile>,
    remote_device_id: &str,
) -> Result<(), String> {
    let local = snapshot(root, MAX_FILE_BYTES).map_err(|error| error.to_string())?;
    let apply_span = tracing::info_span!(target: "plaza_fs::cli", "plaza.apply");
    let _entered = apply_span.enter();
    #[cfg(feature = "otel-export")]
    let (mut installed, mut conflicts) = (0_u64, 0_u64);
    let files = files_by_path(files);
    for action in
        reconcile(base, &local, remote, remote_device_id).map_err(|error| error.to_string())?
    {
        match action {
            ReconcileAction::Upload { .. } => {}
            ReconcileAction::Download { path, entry } => {
                #[cfg(feature = "otel-export")]
                {
                    installed = installed.saturating_add(1);
                }
                let file = files
                    .get(path.as_str())
                    .ok_or_else(|| format!("missing remote bytes for {}", path.as_str()))?;
                install_received(root, &path, &entry, &file.bytes, true)
                    .map_err(|error| error.to_string())?;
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
                let conflict_span = tracing::info_span!(target: "plaza_fs::cli", "plaza.conflict");
                let _entered = conflict_span.enter();
                let file = files
                    .get(entry.path.as_str())
                    .ok_or_else(|| format!("missing remote bytes for {}", entry.path.as_str()))?;
                install_received(root, &conflict_path, &entry, &file.bytes, false)
                    .map_err(|error| error.to_string())?;
            }
        }
    }
    #[cfg(feature = "otel-export")]
    {
        plaza_fs::telemetry_metrics::metrics()
            .files_synced_total
            .record(installed, &[]);
        plaza_fs::telemetry_metrics::metrics()
            .conflicts_preserved_total
            .record(conflicts, &[]);
    }
    let final_snapshot = snapshot(root, MAX_FILE_BYTES).map_err(|error| error.to_string())?;
    save_state(
        root,
        &FolderSyncState {
            base: final_snapshot,
        },
    )
    .map_err(|error| error.to_string())
}

fn transport_error(error: String) -> TransportError {
    TransportError::Json(error)
}

fn handle_sync(root: &Path, request: TransportRequest) -> Result<Vec<u8>, TransportError> {
    let remote_id = request.remote_id;
    let request: SyncRequest = serde_json::from_slice(&request.payload)
        .map_err(|error| TransportError::Json(error.to_string()))?;
    let local_before =
        snapshot(root, MAX_FILE_BYTES).map_err(|error| transport_error(error.to_string()))?;
    let base = state_or_empty(root).map_err(transport_error)?;
    apply_remote(root, &base, &request.snapshot, request.files, &remote_id)
        .map_err(transport_error)?;
    let response = SyncResponse {
        base,
        files: wire_files(root, &local_before).map_err(transport_error)?,
        snapshot: local_before,
    };
    #[cfg(feature = "otel-export")]
    {
        plaza_fs::telemetry_metrics::metrics()
            .bytes_transferred_total
            .record(
                response
                    .files
                    .iter()
                    .map(|file| u64::try_from(file.bytes.len()).unwrap_or(u64::MAX))
                    .fold(0, u64::saturating_add),
                &[],
            );
        plaza_fs::telemetry_metrics::metrics()
            .files_synced_total
            .record(u64::try_from(response.files.len()).unwrap_or(u64::MAX), &[]);
    }
    let bytes =
        serde_json::to_vec(&response).map_err(|error| TransportError::Json(error.to_string()))?;
    if bytes.len() > MAX_FRAME_BYTES {
        return Err(TransportError::LimitExceeded);
    }
    Ok(bytes)
}

async fn serve(state_dir: PathBuf) -> Result<String, String> {
    let config = load_config(&state_dir)?;
    let transport = IrohTransport::open(TransportConfig {
        state_dir,
        repository_id: config.repository_id,
        allowed_peers: config.allowed_peers,
    })
    .await
    .map_err(|error| error.to_string())?;
    println!(
        "{}",
        transport
            .node_address()
            .map_err(|error| error.to_string())?
    );
    let folder = config.folder;
    transport
        .serve_once(|request| handle_sync(&folder, request))
        .await
        .map_err(|error| error.to_string())?;
    transport.close().await;
    Ok("synchronized one peer session".to_owned())
}

async fn synchronize(state_dir: PathBuf, address: String) -> Result<String, String> {
    use tracing::Instrument as _;
    #[cfg(feature = "otel-export")]
    let started = std::time::Instant::now();
    let span = tracing::info_span!(target: "plaza_fs::cli", "plaza.sync", operation = "sync", outcome = tracing::field::Empty);
    let result = synchronize_inner(state_dir, address)
        .instrument(span.clone())
        .await;
    span.record("outcome", if result.is_ok() { "ok" } else { "error" });
    #[cfg(feature = "otel-export")]
    {
        plaza_fs::telemetry::record_sync_result(result.is_ok());
        plaza_fs::telemetry_metrics::metrics().sync_duration.record(
            started.elapsed().as_secs_f64(),
            &[plaza_fs::telemetry_metrics::outcome_attribute(
                if result.is_ok() { "ok" } else { "error" },
            )],
        );
    }
    result
}

async fn synchronize_inner(state_dir: PathBuf, address: String) -> Result<String, String> {
    let config = load_config(&state_dir)?;
    let request = encode_request(&config.folder)?;
    let transport = IrohTransport::open(TransportConfig {
        state_dir: state_dir.clone(),
        repository_id: config.repository_id,
        allowed_peers: config.allowed_peers,
    })
    .await
    .map_err(|error| error.to_string())?;
    let address = IrohTransport::parse_node_address(&address).map_err(|error| error.to_string())?;
    let remote_id = address.id.to_string();
    let response = transport
        .request(address, request)
        .await
        .map_err(|error| error.to_string())?;
    transport.close().await;
    let response: SyncResponse =
        serde_json::from_slice(&response).map_err(|error| error.to_string())?;
    let config = load_config(&state_dir)?;
    apply_remote(
        &config.folder,
        &response.base,
        &response.snapshot,
        response.files,
        &remote_id,
    )?;
    Ok("synchronized".to_owned())
}

async fn run(mut arguments: impl Iterator<Item = String>) -> Result<String, String> {
    let command = argument(&mut arguments, "command")?;
    match command.as_str() {
        "init" => {
            let state_dir = PathBuf::from(argument(&mut arguments, "state directory")?);
            let repository_id = argument(&mut arguments, "repository id")?;
            let folder = PathBuf::from(argument(&mut arguments, "folder")?);
            if !fs::metadata(&folder)
                .map_err(|error| error.to_string())?
                .is_dir()
            {
                return Err("folder must be an existing directory".to_owned());
            }
            save_config(
                &state_dir,
                &MvpConfig {
                    repository_id,
                    folder,
                    allowed_peers: BTreeSet::new(),
                },
            )?;
            Ok("initialized".to_owned())
        }
        "identity" => {
            let state_dir = PathBuf::from(argument(&mut arguments, "state directory")?);
            let config = load_config(&state_dir)?;
            let transport = IrohTransport::open(TransportConfig {
                state_dir,
                repository_id: config.repository_id,
                allowed_peers: config.allowed_peers,
            })
            .await
            .map_err(|error| error.to_string())?;
            let address = transport
                .node_address()
                .map_err(|error| error.to_string())?;
            transport.close().await;
            Ok(address)
        }
        "peer-add" => {
            let state_dir = PathBuf::from(argument(&mut arguments, "state directory")?);
            let address = argument(&mut arguments, "peer node address")?;
            let endpoint =
                IrohTransport::parse_node_address(&address).map_err(|error| error.to_string())?;
            let mut config = load_config(&state_dir)?;
            config.allowed_peers.insert(endpoint.id.to_string());
            save_config(&state_dir, &config)?;
            Ok("peer added".to_owned())
        }
        "serve" => serve(PathBuf::from(argument(&mut arguments, "state directory")?)).await,
        "sync" => {
            synchronize(
                PathBuf::from(argument(&mut arguments, "state directory")?),
                argument(&mut arguments, "peer node address")?,
            )
            .await
        }
        "status" => {
            let state_dir = PathBuf::from(argument(&mut arguments, "state directory")?);
            let config = load_config(&state_dir)?;
            let current =
                snapshot(&config.folder, MAX_FILE_BYTES).map_err(|error| error.to_string())?;
            Ok(format!(
                "repository={} folder={} files={} peers={}",
                config.repository_id,
                config.folder.display(),
                current.entries.len(),
                config.allowed_peers.len()
            ))
        }
        _ => Err("commands: init, identity, peer-add, serve, sync, status".to_owned()),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    #[cfg(all(feature = "otel-export", debug_assertions))]
    let telemetry = plaza_fs::telemetry::init_from_env();
    let result = match run(std::env::args().skip(1)).await {
        Ok(output) => {
            println!("{output}");
            Ok(())
        }
        Err(error) => Err(error.into()),
    };
    #[cfg(all(feature = "otel-export", debug_assertions))]
    if let Some(telemetry) = telemetry {
        telemetry.shutdown();
    }
    result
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
        let directory = std::env::temp_dir().join(format!("plaza-cli-{label}-{nanos}"));
        fs::create_dir_all(&directory).expect("create temporary directory");
        directory
    }

    async fn open_pair(
        first_state: PathBuf,
        second_state: PathBuf,
    ) -> (IrohTransport, IrohTransport) {
        let first_probe = IrohTransport::open(TransportConfig {
            state_dir: first_state.clone(),
            repository_id: "repository".to_owned(),
            allowed_peers: BTreeSet::new(),
        })
        .await
        .expect("open first probe");
        let second_probe = IrohTransport::open(TransportConfig {
            state_dir: second_state.clone(),
            repository_id: "repository".to_owned(),
            allowed_peers: BTreeSet::new(),
        })
        .await
        .expect("open second probe");
        let mut first_peers = BTreeSet::new();
        first_peers.insert(second_probe.device_id());
        let mut second_peers = BTreeSet::new();
        second_peers.insert(first_probe.device_id());
        first_probe.close().await;
        second_probe.close().await;
        let first = IrohTransport::open(TransportConfig {
            state_dir: first_state,
            repository_id: "repository".to_owned(),
            allowed_peers: first_peers,
        })
        .await
        .expect("open first");
        let second = IrohTransport::open(TransportConfig {
            state_dir: second_state,
            repository_id: "repository".to_owned(),
            allowed_peers: second_peers,
        })
        .await
        .expect("open second");
        (first, second)
    }

    async fn exchange(
        first: &IrohTransport,
        first_folder: &Path,
        second: &IrohTransport,
        second_folder: &Path,
    ) {
        let address =
            IrohTransport::parse_node_address(&second.node_address().expect("second node address"))
                .expect("parse second address");
        let remote_id = address.id.to_string();
        let server = second.serve_once(|request| handle_sync(second_folder, request));
        let client = async {
            let response = first
                .request(
                    address,
                    encode_request(first_folder).expect("encode request"),
                )
                .await
                .expect("request");
            let response: SyncResponse =
                serde_json::from_slice(&response).expect("decode response");
            apply_remote(
                first_folder,
                &response.base,
                &response.snapshot,
                response.files,
                &remote_id,
            )
            .expect("apply response");
        };
        let (server_result, ()) = tokio::join!(server, client);
        server_result.expect("serve request");
    }

    #[tokio::test]
    async fn two_peers_sync_both_directions_and_preserve_a_conflict() {
        let first_root = temporary_directory("first-root");
        let second_root = temporary_directory("second-root");
        fs::write(first_root.join("first.txt"), b"first").expect("write first");
        fs::write(second_root.join("second.txt"), b"second").expect("write second");
        let (first, second) = open_pair(
            temporary_directory("first-state"),
            temporary_directory("second-state"),
        )
        .await;
        exchange(&first, &first_root, &second, &second_root).await;
        assert_eq!(
            fs::read(first_root.join("second.txt")).expect("first copy"),
            b"second"
        );
        assert_eq!(
            fs::read(second_root.join("first.txt")).expect("second copy"),
            b"first"
        );

        fs::write(first_root.join("first.txt"), b"first edit").expect("edit first");
        fs::write(second_root.join("first.txt"), b"second edit").expect("edit second");
        exchange(&first, &first_root, &second, &second_root).await;
        let first_conflicts = fs::read_dir(&first_root)
            .expect("read first root")
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .contains("plaza-conflict")
            })
            .count();
        let second_conflicts = fs::read_dir(&second_root)
            .expect("read second root")
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .contains("plaza-conflict")
            })
            .count();
        assert_eq!(first_conflicts, 1);
        assert_eq!(second_conflicts, 1);
        first.close().await;
        second.close().await;
        fs::remove_dir_all(first_root).expect("cleanup first");
        fs::remove_dir_all(second_root).expect("cleanup second");
    }
}
