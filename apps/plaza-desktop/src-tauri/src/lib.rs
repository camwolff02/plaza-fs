// SPDX-License-Identifier: AGPL-3.0-only
//! Thin desktop shell: starts the embedded node and hands the UI its Control API address.

use serde::Serialize;
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

#[derive(Clone, Serialize)]
struct Connection {
    url: String,
    token: String,
}

/// What startup produced: a connection, or the reason there is none.
struct NodeState(Result<Connection, String>);

#[tauri::command]
fn connection(state: State<'_, NodeState>) -> Result<Connection, String> {
    state.0.clone()
}

#[tauri::command]
fn reveal(app: tauri::AppHandle, path: String) -> Result<(), String> {
    app.opener().open_path(path, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
async fn pick_folder(
    app: tauri::AppHandle,
    default_path: Option<String>,
) -> Result<Option<String>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut dialog = app.dialog().file().set_title("Choose a folder");
    if let Some(dir) = default_path {
        let dir = std::path::PathBuf::from(dir);
        if dir.is_dir() {
            dialog = dialog.set_directory(dir);
        }
    }
    dialog.pick_folder(move |picked| {
        let _ = tx.send(picked);
    });
    let picked = rx.await.map_err(|e| e.to_string())?;
    picked
        .map(|p| p.into_path().map(|p| p.to_string_lossy().into_owned()))
        .transpose()
        .map_err(|e| e.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let started = app
                .path()
                .app_data_dir()
                .map_err(|e| e.to_string())
                .and_then(|dir| {
                    tauri::async_runtime::block_on(plaza_node::embedded::start(dir))
                        .map_err(|e| e.to_string())
                })
                .map(|n| Connection { url: n.url, token: n.token });
            app.manage(NodeState(started));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![connection, reveal, pick_folder])
        .run(tauri::generate_context!())
        .expect("error while running Plaza");
}
