//! Temporary desktop development channel (tickets pf-oirg and pf-gz91).
//!
//! Enabled only by the `dev-channel` cargo feature. Serves a flashed frontend
//! from the `plazadev://` custom protocol, verifies and applies signed dev
//! updates, and swaps the backend binary. Release builds do not compile this
//! module.

use plaza_fs::dev_channel::{
    self, DevConfig, Manifest, backend_pending, confirm_backend, current_frontend, fetch_manifest,
    load_config, previous_frontend, rollback_backend, rollback_frontend, safe_relative_path,
    save_config, verify_signed_manifest,
};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Manager, Url};

pub const DEV_ORIGIN: &str = "plazadev://localhost";

#[derive(Clone, Default)]
pub struct DevState {
    inner: Arc<DevStateInner>,
}

#[derive(Default)]
struct DevStateInner {
    busy: AtomicBool,
    last_check: Mutex<Option<String>>,
    available: Mutex<Option<Manifest>>,
    applied_version: Mutex<Option<String>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DevStatus {
    pub enabled: bool,
    pub endpoint: Option<String>,
    pub public_key: Option<String>,
    pub auto: bool,
    pub current_frontend: Option<String>,
    pub previous_frontend: Option<String>,
    pub available_version: Option<String>,
    pub applied_version: Option<String>,
    pub backend_pending: bool,
    pub current_exe: String,
    pub message: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckResult {
    pub version: String,
    pub notes: String,
    pub frontend: bool,
    pub backend: bool,
    pub up_to_date: bool,
}

fn dev_root(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|directory| directory.join("dev-channel"))
        .map_err(|error| error.to_string())
}

fn current_exe() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|error| error.to_string())
}

fn handle_error(state: &DevState, message: String) -> String {
    if let Ok(mut last) = state.inner.last_check.lock() {
        *last = Some(message.clone());
    }
    message
}

pub fn status(app: &AppHandle, state: &DevState) -> Result<DevStatus, String> {
    let root = dev_root(app)?;
    let config = load_config(&root).map_err(|error| error.to_string())?;
    let exe = current_exe()?;
    Ok(DevStatus {
        enabled: true,
        endpoint: config.endpoint,
        public_key: config.public_key,
        auto: config.auto,
        current_frontend: current_frontend(&root).map(|(version, _)| version),
        previous_frontend: previous_frontend(&root),
        available_version: state
            .inner
            .available
            .lock()
            .map_err(|error| error.to_string())?
            .as_ref()
            .map(|manifest| manifest.version.clone()),
        applied_version: state
            .inner
            .applied_version
            .lock()
            .map_err(|error| error.to_string())?
            .clone(),
        backend_pending: backend_pending(&exe),
        current_exe: exe.display().to_string(),
        message: state
            .inner
            .last_check
            .lock()
            .map_err(|error| error.to_string())?
            .clone(),
    })
}

pub fn configure(
    app: &AppHandle,
    state: &DevState,
    endpoint: Option<String>,
    public_key: Option<String>,
    auto: bool,
) -> Result<DevStatus, String> {
    let root = dev_root(app)?;
    let mut config = load_config(&root).map_err(|error| error.to_string())?;
    config.endpoint = endpoint.and_then(|value| {
        let trimmed = value.trim().to_owned();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    });
    config.public_key = public_key.and_then(|value| {
        let trimmed = value.trim().to_owned();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    });
    config.auto = auto;
    save_config(&root, &config).map_err(|error| error.to_string())?;
    status(app, state)
}

fn require_key(app: &AppHandle) -> Result<(PathBuf, DevConfig, String, String), String> {
    let root = dev_root(app)?;
    let config = load_config(&root).map_err(|error| error.to_string())?;
    let endpoint = config
        .endpoint
        .clone()
        .ok_or_else(|| "set the development endpoint first".to_owned())?;
    let public_key = config
        .public_key
        .clone()
        .ok_or_else(|| "set the development public key first".to_owned())?;
    Ok((root, config, endpoint, public_key))
}

/// Downloads and verifies the manifest, returning it when it names a version
/// that is not yet applied.
pub async fn check(app: &AppHandle, state: &DevState) -> Result<CheckResult, String> {
    let (root, config, endpoint, public_key) = require_key(app)?;
    let bytes = fetch_manifest(&endpoint)
        .await
        .map_err(|error| error.to_string())?;
    let manifest =
        verify_signed_manifest(&bytes, &public_key).map_err(|error| error.to_string())?;
    let current = current_frontend(&root).map(|(version, _)| version);
    let last_applied = std::fs::read_to_string(root.join("applied-version")).ok();
    let up_to_date = current.as_deref() == Some(manifest.version.as_str())
        || last_applied.as_deref() == Some(manifest.version.as_str());
    let result = CheckResult {
        version: manifest.version.clone(),
        notes: manifest.notes.clone(),
        frontend: manifest.frontend.is_some(),
        backend: manifest.backend.is_some(),
        up_to_date,
    };
    if let Ok(mut available) = state.inner.available.lock() {
        *available = if up_to_date { None } else { Some(manifest) };
    }
    if let Ok(mut last) = state.inner.last_check.lock() {
        *last = Some(if up_to_date {
            format!(
                "up to date on {}",
                current.unwrap_or_else(|| "unknown".to_owned())
            )
        } else {
            format!("update {} available", result.version)
        });
    }
    let _ = config;
    Ok(result)
}

/// Downloads the pending manifest artifacts, verifies their digests, installs
/// the frontend and/or backend, and returns the installed version.
pub async fn apply(app: &AppHandle, state: &DevState) -> Result<String, String> {
    if state
        .inner
        .busy
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("a development update is already running".to_owned());
    }
    let outcome = apply_inner(app, state).await;
    state.inner.busy.store(false, Ordering::SeqCst);
    if let Err(error) = &outcome {
        return Err(handle_error(state, error.clone()));
    }
    outcome
}

async fn apply_inner(app: &AppHandle, state: &DevState) -> Result<String, String> {
    let (root, _config, endpoint, public_key) = require_key(app)?;
    let exe = current_exe()?;
    let manifest = dev_channel::flash_update(&root, &endpoint, &public_key, Some(&exe))
        .await
        .map_err(|error| error.to_string())?;
    let _ = std::fs::write(root.join("applied-version"), &manifest.version);
    if let Ok(mut applied) = state.inner.applied_version.lock() {
        *applied = Some(manifest.version.clone());
    }
    if let Ok(mut last) = state.inner.last_check.lock() {
        *last = Some(format!("applied {}", manifest.version));
    }
    Ok(manifest.version)
}

/// Reloads the window against the active frontend.
pub fn reload(app: &AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "main window is not available".to_owned())?;
    let root = dev_root(app)?;
    if current_frontend(&root).is_some() {
        let url =
            Url::parse(&format!("{DEV_ORIGIN}/index.html")).map_err(|error| error.to_string())?;
        window.navigate(url).map_err(|error| error.to_string())
    } else {
        window.reload().map_err(|error| error.to_string())
    }
}

/// Rolls the frontend back to the previous installed version.
pub fn rollback(app: &AppHandle, state: &DevState) -> Result<Option<String>, String> {
    let root = dev_root(app)?;
    let result = rollback_frontend(&root).map_err(|error| error.to_string())?;
    if result.is_some() {
        let _ = std::fs::remove_file(root.join("applied-version"));
    }
    if let Ok(mut last) = state.inner.last_check.lock() {
        *last = Some(match &result {
            Some(version) => format!("rolled frontend back to {version}"),
            None => "nothing to roll back".to_owned(),
        });
    }
    Ok(result)
}

/// Serves `plazadev://localhost/<path>` from the active installed frontend.
pub fn serve(root: &Path, path: &str) -> Option<Vec<u8>> {
    let relative = if path.is_empty() { "index.html" } else { path };
    safe_relative_path(relative).ok()?;
    let (_, directory) = current_frontend(root)?;
    let target = directory.join(relative);
    if target.is_file() {
        std::fs::read(target).ok()
    } else {
        // SPA fallback.
        std::fs::read(directory.join("index.html")).ok()
    }
}

/// Watches the private development state directory for local CLI requests.
pub fn spawn_control(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio_sleep(Duration::from_secs(1)).await;
            let Ok(root) = dev_root(&app) else { continue };
            let path = root.join("reload.request");
            let Ok(metadata) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if !metadata.file_type().is_file() || metadata.len() > 16 {
                continue;
            }
            let Ok(request) = std::fs::read(&path) else {
                continue;
            };
            if std::fs::remove_file(&path).is_err() {
                continue;
            }
            match request.as_slice() {
                b"reload\n" => {
                    if reload(&app).is_ok() {
                        let _ = std::fs::write(root.join("reload.ack"), b"reloaded\n");
                    }
                }
                b"restart\n" => {
                    if std::fs::write(root.join("restart.pending"), b"pending\n").is_ok() {
                        app.restart();
                    }
                }
                _ => {}
            }
        }
    });
}

/// Background task: periodically checks and, when enabled, applies updates.
pub fn spawn_auto(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio_sleep(Duration::from_secs(15)).await;
            let state = app.state::<DevState>().inner().clone();
            let enabled = match dev_root(&app) {
                Ok(root) => load_config(&root)
                    .map(|config| config.auto && config.endpoint.is_some())
                    .unwrap_or(false),
                Err(_) => false,
            };
            if !enabled {
                continue;
            }
            if check(&app, &state).await.is_ok() {
                let has_update = state
                    .inner
                    .available
                    .lock()
                    .map(|available| available.is_some())
                    .unwrap_or(false);
                if has_update && apply(&app, &state).await.is_ok() {
                    if current_exe()
                        .map(|exe| backend_pending(&exe))
                        .unwrap_or(false)
                    {
                        app.restart();
                    }
                    let _ = reload(&app);
                }
            }
        }
    });
}

async fn tokio_sleep(duration: Duration) {
    tauri::async_runtime::spawn_blocking(move || std::thread::sleep(duration))
        .await
        .ok();
}

/// Called once at startup: confirm a healthy backend swap, or roll back a
/// pending one that did not start.
pub fn startup_check(app: &AppHandle) {
    if let Ok(exe) = current_exe() {
        if backend_pending(&exe) {
            confirm_backend(&exe);
        } else if exe.with_extension("old").exists() {
            let _ = rollback_backend(&exe);
        }
    }
    if let Ok(root) = dev_root(app) {
        let _ = std::fs::create_dir_all(&root);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700));
        }
        if current_frontend(&root).is_some() {
            let _ = reload(app);
        }
        if root.join("restart.pending").is_file() {
            let _ = std::fs::remove_file(root.join("restart.pending"));
            let _ = std::fs::write(root.join("reload.ack"), b"restarted\n");
        }
    }
}

/// Marks the window as a development build so it is never mistaken for a
/// production install.
pub fn mark_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if let Ok(title) = window.title() {
            if !title.contains("dev") {
                let _ = window.set_title(&format!("{title} (dev)"));
            }
        }
    }
}
