use plaza_fs::mvp;
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UiStatus {
    repository_id: String,
    folder: String,
    files: usize,
    peers: usize,
}

fn state_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|error| error.to_string())
}

fn ensure_demo(app: &AppHandle) -> Result<PathBuf, String> {
    let state = state_dir(app)?;
    if mvp::status(&state).is_ok() {
        return Ok(state);
    }
    let folder = state.join("Plaza Demo");
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    mvp::initialize(&state, "plaza-demo".to_owned(), folder).map_err(|error| error.to_string())?;
    Ok(state)
}

#[tauri::command]
fn status(app: AppHandle) -> Result<UiStatus, String> {
    let state = ensure_demo(&app)?;
    let status = mvp::status(&state).map_err(|error| error.to_string())?;
    Ok(UiStatus {
        repository_id: status.repository_id,
        folder: status.folder.display().to_string(),
        files: status.files,
        peers: status.peers,
    })
}

#[tauri::command]
async fn identity(app: AppHandle) -> Result<String, String> {
    mvp::identity(ensure_demo(&app)?)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn add_peer(app: AppHandle, address: String) -> Result<(), String> {
    mvp::add_peer(&ensure_demo(&app)?, &address).map_err(|error| error.to_string())
}

#[tauri::command]
async fn sync_now(app: AppHandle, address: String) -> Result<(), String> {
    mvp::synchronize(ensure_demo(&app)?, &address)
        .await
        .map_err(|error| error.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            status, identity, add_peer, sync_now
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
