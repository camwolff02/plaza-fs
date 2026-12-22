use plaza_fs::mvp;
use serde::Serialize;
use std::path::PathBuf;
#[cfg(feature = "dev-channel")]
mod dev_channel;
#[cfg(feature = "dev-channel")]
use dev_channel::DevState;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, State};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UiStatus {
    repository_id: String,
    folder: String,
    files: usize,
    peers: usize,
    receiving: bool,
    diagnostics_path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UiPeer {
    device_id: String,
    address: String,
}

#[derive(Default)]
struct ReceiverState(Arc<Mutex<Option<Arc<mvp::Receiver>>>>);

fn state_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|error| error.to_string())
}

fn diagnostics_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(state_dir(app)?.join("diagnostics.log"))
}

fn default_folder(app: &AppHandle) -> Result<PathBuf, String> {
    let documents = app
        .path()
        .document_dir()
        .map_err(|error| error.to_string())?;
    Ok(documents.join("Plaza"))
}

fn ensure_demo(app: &AppHandle) -> Result<PathBuf, String> {
    let state = state_dir(app)?;
    if mvp::status(&state).is_ok() {
        return Ok(state);
    }
    let folder = default_folder(app)?;
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    mvp::initialize(&state, "plaza-mvp".to_owned(), folder).map_err(|error| error.to_string())?;
    Ok(state)
}

fn receiver_is_running(receiver: &ReceiverState) -> Result<bool, String> {
    receiver
        .0
        .lock()
        .map(|current| current.is_some())
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn status(app: AppHandle, receiver: State<'_, ReceiverState>) -> Result<UiStatus, String> {
    let state = ensure_demo(&app)?;
    let status = mvp::status(&state).map_err(|error| error.to_string())?;
    Ok(UiStatus {
        repository_id: status.repository_id,
        folder: status.folder.display().to_string(),
        files: status.files,
        peers: status.peers,
        receiving: receiver_is_running(&receiver)?,
        diagnostics_path: diagnostics_path(&app)?.display().to_string(),
    })
}

#[tauri::command]
fn select_folder(app: AppHandle, folder: String) -> Result<(), String> {
    mvp::set_folder(&ensure_demo(&app)?, PathBuf::from(folder)).map_err(|error| error.to_string())
}

#[tauri::command]
async fn receiver_start(
    app: AppHandle,
    receiver: State<'_, ReceiverState>,
) -> Result<String, String> {
    let next = Arc::new(
        mvp::receiver(ensure_demo(&app)?)
            .await
            .map_err(|error| error.to_string())?,
    );
    let address = next.address().map_err(|error| error.to_string())?;
    let previous = receiver
        .0
        .lock()
        .map_err(|error| error.to_string())?
        .replace(next.clone());
    if let Some(previous) = previous {
        previous.close().await;
    }
    let app_handle = app.clone();
    let receiver_state = receiver.inner().0.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            if let Err(error) = next.serve_once().await {
                if let Ok(path) = diagnostics_path(&app_handle) {
                    let message = format!("receiver stopped: {error}");
                    let _ = plaza_fs::observability::append_desktop_diagnostic(&path, &message);
                }
                if let Ok(mut current) = receiver_state.lock() {
                    if current
                        .as_ref()
                        .is_some_and(|active| Arc::ptr_eq(active, &next))
                    {
                        *current = None;
                    }
                }
                break;
            }
        }
    });
    plaza_fs::observability::append_desktop_diagnostic(
        &diagnostics_path(&app)?,
        "receiver started",
    )?;
    Ok(address)
}

#[tauri::command]
fn add_peer(app: AppHandle, address: String) -> Result<(), String> {
    mvp::add_peer(&ensure_demo(&app)?, &address).map_err(|error| error.to_string())
}

#[tauri::command]
fn peers(app: AppHandle) -> Result<Vec<UiPeer>, String> {
    mvp::paired_peers(&ensure_demo(&app)?)
        .map(|peers| {
            peers
                .into_iter()
                .map(|peer| UiPeer {
                    device_id: peer.device_id,
                    address: peer.address,
                })
                .collect()
        })
        .map_err(|error| error.to_string())
}

#[tauri::command]
async fn sync_now(app: AppHandle, address: String) -> Result<(), String> {
    let state = ensure_demo(&app)?;
    let result = mvp::synchronize(state, &address)
        .await
        .map_err(|error| error.to_string());
    let outcome = if result.is_ok() {
        "sync completed"
    } else {
        "sync failed"
    };
    plaza_fs::observability::append_desktop_diagnostic(&diagnostics_path(&app)?, outcome)?;
    result
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(all(feature = "otel-export", debug_assertions))]
    let telemetry = tauri::async_runtime::block_on(async { plaza_fs::telemetry::init_from_env() });
    let builder = tauri::Builder::default()
        .manage(ReceiverState::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init());
    #[cfg(feature = "dev-channel")]
    let builder = builder
        .manage(DevState::default())
        .register_uri_scheme_protocol("plazadev", |context, request| {
            let root = context
                .app_handle()
                .path()
                .app_data_dir()
                .map(|directory| directory.join("dev-channel"));
            let path = request.uri().path().trim_start_matches('/').to_owned();
            match root {
                Ok(root) => match dev_channel::serve(&root, &path) {
                    Some(bytes) => tauri::http::Response::builder()
                        .header("content-type", content_type(&path))
                        .body(bytes),
                    None => tauri::http::Response::builder()
                        .status(404)
                        .body(Vec::new()),
                },
                Err(_) => tauri::http::Response::builder()
                    .status(500)
                    .body(Vec::new()),
            }
            .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
        });
    let builder = builder.setup(|app| {
        #[cfg(not(all(feature = "otel-export", debug_assertions)))]
        plaza_fs::observability::init_local();
        let path = diagnostics_path(app.handle()).map_err(|error| error.to_string())?;
        plaza_fs::observability::append_desktop_diagnostic(&path, "Plaza desktop app started")
            .map_err(|error| error.to_string())?;
        #[cfg(feature = "dev-channel")]
        {
            dev_channel::startup_check(app.handle());
            dev_channel::mark_window(app.handle());
            dev_channel::spawn_auto(app.handle().clone());
            dev_channel::spawn_control(app.handle().clone());
            plaza_fs::observability::append_desktop_diagnostic(
                &path,
                "development channel enabled",
            )
            .map_err(|error| error.to_string())?;
        }
        Ok(())
    });

    #[cfg(feature = "dev-channel")]
    {
        builder
            .invoke_handler(tauri::generate_handler![
                status,
                select_folder,
                receiver_start,
                add_peer,
                peers,
                sync_now,
                dev_status,
                dev_configure,
                dev_check,
                dev_apply,
                dev_reload,
                dev_rollback
            ])
            .run(tauri::generate_context!())
            .expect("error while running tauri application");
    }
    #[cfg(not(feature = "dev-channel"))]
    {
        builder
            .invoke_handler(tauri::generate_handler![
                status,
                select_folder,
                receiver_start,
                add_peer,
                peers,
                sync_now
            ])
            .run(tauri::generate_context!())
            .expect("error while running tauri application");
    }
    #[cfg(all(feature = "otel-export", debug_assertions))]
    if let Some(telemetry) = telemetry {
        telemetry.shutdown();
    }
}

#[cfg(feature = "dev-channel")]
#[tauri::command]
fn dev_status(
    app: AppHandle,
    state: State<'_, DevState>,
) -> Result<dev_channel::DevStatus, String> {
    dev_channel::status(&app, &state)
}

#[cfg(feature = "dev-channel")]
#[tauri::command]
fn dev_configure(
    app: AppHandle,
    state: State<'_, DevState>,
    endpoint: Option<String>,
    public_key: Option<String>,
    auto: bool,
) -> Result<dev_channel::DevStatus, String> {
    dev_channel::configure(&app, &state, endpoint, public_key, auto)
}

#[cfg(feature = "dev-channel")]
#[tauri::command]
async fn dev_check(app: AppHandle) -> Result<dev_channel::CheckResult, String> {
    let state = app.state::<DevState>().inner().clone();
    dev_channel::check(&app, &state).await
}

#[cfg(feature = "dev-channel")]
#[tauri::command]
async fn dev_apply(app: AppHandle) -> Result<String, String> {
    let state = app.state::<DevState>().inner().clone();
    dev_channel::apply(&app, &state).await
}

#[cfg(feature = "dev-channel")]
#[tauri::command]
fn dev_reload(app: AppHandle) -> Result<(), String> {
    dev_channel::reload(&app)
}

#[cfg(feature = "dev-channel")]
#[tauri::command]
fn dev_rollback(app: AppHandle, state: State<'_, DevState>) -> Result<Option<String>, String> {
    dev_channel::rollback(&app, &state)
}

#[cfg(feature = "dev-channel")]
fn content_type(path: &str) -> &'static str {
    if path.ends_with(".html") || path.is_empty() {
        "text/html; charset=utf-8"
    } else if path.ends_with(".js") {
        "text/javascript"
    } else if path.ends_with(".css") {
        "text/css"
    } else if path.ends_with(".json") {
        "application/json"
    } else if path.ends_with(".png") {
        "image/png"
    } else if path.ends_with(".svg") {
        "image/svg+xml"
    } else if path.ends_with(".woff2") {
        "font/woff2"
    } else {
        "application/octet-stream"
    }
}
