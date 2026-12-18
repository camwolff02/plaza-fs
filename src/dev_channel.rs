//! Temporary development channel for the multi-platform iteration workflow.
//!
//! This module implements signed development updates: a manifest signed with an
//! ed25519 key named in the app configuration, a frontend bundle that can be
//! installed and rolled back, and a backend binary swap. It is scaffolding for
//! the development channel (tickets pf-oirg and pf-gz91) and is intended to be
//! retired when distribution and telemetry move onto Plaza's own architecture.
//!
//! The feature is gated behind the `dev-channel` cargo feature. Release builds
//! compile without it and behave exactly as before.

use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

pub const CONFIG_FILE: &str = "dev-channel.json";
pub const MANIFEST_FILE: &str = "manifest.json";
pub const MAX_BUNDLE_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_ARTIFACT_BYTES: usize = 128 * 1024 * 1024;
pub const MAX_MANIFEST_BYTES: usize = 64 * 1024;
pub const CURRENT_FILE: &str = "current";
pub const PREVIOUS_FILE: &str = "previous";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DevError(String);

impl Display for DevError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for DevError {}

impl From<String> for DevError {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl From<std::io::Error> for DevError {
    fn from(error: std::io::Error) -> Self {
        Self(error.to_string())
    }
}

fn error(message: impl Into<String>) -> DevError {
    DevError(message.into())
}

/// Configuration persisted in the application data directory.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DevConfig {
    #[serde(default)]
    pub endpoint: Option<String>,
    #[serde(default)]
    pub public_key: Option<String>,
    #[serde(default)]
    pub auto: bool,
}

/// One downloadable artifact named by a manifest.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Artifact {
    /// Relative file name inside the update endpoint, for example `bundle.json`.
    pub path: String,
    /// BLAKE3 digest as lowercase hex.
    pub blake3: String,
    /// Exact byte length.
    pub size: u64,
}

/// A development update manifest.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub schema: u32,
    pub channel: String,
    pub version: String,
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub frontend: Option<Artifact>,
    #[serde(default)]
    pub backend: Option<Artifact>,
}

/// The signed envelope stored at `manifest.json`.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SignedManifest {
    pub manifest: Manifest,
    /// Base64 ed25519 signature over the compact JSON serialization of `manifest`.
    pub signature: String,
}

/// One file inside a frontend bundle.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct BundleFile {
    pub path: String,
    /// Base64 contents.
    pub content: String,
}

/// The JSON frontend bundle stored at the endpoint.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct FrontendBundle {
    pub files: Vec<BundleFile>,
}

pub fn load_config(state_dir: &Path) -> Result<DevConfig, DevError> {
    let path = state_dir.join(CONFIG_FILE);
    match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| error.to_string().into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(DevConfig::default()),
        Err(error) => Err(error.to_string().into()),
    }
}

pub fn save_config(state_dir: &Path, config: &DevConfig) -> Result<(), DevError> {
    fs::create_dir_all(state_dir).map_err(|error| error.to_string())?;
    let bytes = serde_json::to_vec_pretty(config).map_err(|error| error.to_string())?;
    let target = state_dir.join(CONFIG_FILE);
    let staging = state_dir.join(format!("{CONFIG_FILE}.tmp"));
    fs::write(&staging, bytes).map_err(|error| error.to_string())?;
    fs::rename(staging, target).map_err(|error| error.to_string().into())
}

fn decode_hex(value: &str) -> Result<Vec<u8>, DevError> {
    let trimmed = value.trim();
    if !trimmed.len().is_multiple_of(2) {
        return Err(error("hex value has odd length"));
    }
    let mut bytes = Vec::with_capacity(trimmed.len() / 2);
    let mut characters = trimmed.bytes();
    let digit = |byte: u8| -> Result<u8, DevError> {
        match byte {
            b'0'..=b'9' => Ok(byte - b'0'),
            b'a'..=b'f' => Ok(byte - b'a' + 10),
            b'A'..=b'F' => Ok(byte - b'A' + 10),
            _ => Err(error("invalid hex digit")),
        }
    };
    while let Some(high) = characters.next() {
        let low = characters.next().ok_or_else(|| error("truncated hex"))?;
        bytes.push((digit(high)? << 4) | digit(low)?);
    }
    Ok(bytes)
}

fn encode_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let high = usize::from(byte >> 4);
        let low = usize::from(byte & 0x0f);
        out.push(char::from(DIGITS[high]));
        out.push(char::from(DIGITS[low]));
    }
    out
}

fn blake3_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

fn manifest_message(manifest: &Manifest) -> Result<Vec<u8>, DevError> {
    serde_json::to_vec(manifest).map_err(|error| error.to_string().into())
}

/// Signs a manifest with a 32-byte ed25519 seed in hex and returns the signed envelope bytes.
pub fn sign_manifest(manifest: &Manifest, signing_key_hex: &str) -> Result<Vec<u8>, DevError> {
    use base64::Engine;
    use ed25519_dalek::{Signer, SigningKey};

    let seed = decode_hex(signing_key_hex)?;
    let seed: [u8; 32] = seed
        .try_into()
        .map_err(|_| error("signing key must be 32 bytes of hex"))?;
    let signing_key = SigningKey::from_bytes(&seed);
    let message = manifest_message(manifest)?;
    let signature = signing_key.sign(&message);
    let envelope = SignedManifest {
        manifest: manifest.clone(),
        signature: base64::engine::general_purpose::STANDARD.encode(signature.to_bytes()),
    };
    serde_json::to_vec_pretty(&envelope).map_err(|error| error.to_string().into())
}

/// The public key (32 bytes, hex) corresponding to a signing key.
pub fn public_key_hex(signing_key_hex: &str) -> Result<String, DevError> {
    use ed25519_dalek::SigningKey;

    let seed = decode_hex(signing_key_hex)?;
    let seed: [u8; 32] = seed
        .try_into()
        .map_err(|_| error("signing key must be 32 bytes of hex"))?;
    let signing_key = SigningKey::from_bytes(&seed);
    Ok(encode_hex(signing_key.verifying_key().as_bytes()))
}

/// Parses and verifies a signed manifest with the pinned public key.
pub fn verify_signed_manifest(bytes: &[u8], public_key_hex: &str) -> Result<Manifest, DevError> {
    use base64::Engine;
    use ed25519_dalek::{Signature, VerifyingKey};

    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err(error("manifest exceeds the size limit"));
    }
    let envelope: SignedManifest =
        serde_json::from_slice(bytes).map_err(|error| format!("invalid manifest: {error}"))?;
    let key_bytes = decode_hex(public_key_hex)?;
    let key_bytes: [u8; 32] = key_bytes
        .try_into()
        .map_err(|_| error("public key must be 32 bytes of hex"))?;
    let verifying_key =
        VerifyingKey::from_bytes(&key_bytes).map_err(|_| error("invalid public key"))?;
    let signature_bytes = base64::engine::general_purpose::STANDARD
        .decode(envelope.signature.trim())
        .map_err(|_| error("signature is not valid base64"))?;
    let signature =
        Signature::from_slice(&signature_bytes).map_err(|_| error("invalid signature length"))?;
    let message = manifest_message(&envelope.manifest)?;
    verifying_key
        .verify_strict(&message, &signature)
        .map_err(|_| error("manifest signature does not verify"))?;
    if envelope.manifest.channel != "dev" {
        return Err(error("manifest is not for the dev channel"));
    }
    if envelope.manifest.schema != 1 {
        return Err(error("unsupported manifest schema"));
    }
    Ok(envelope.manifest)
}

/// Rejects any bundle path that could escape the install directory.
pub fn safe_relative_path(path: &str) -> Result<PathBuf, DevError> {
    if path.is_empty() || path.contains('\\') || path.contains('\0') {
        return Err(error("invalid bundle path"));
    }
    let candidate = Path::new(path);
    if candidate.is_absolute() {
        return Err(error("bundle path must be relative"));
    }
    let mut result = PathBuf::new();
    for component in candidate.components() {
        match component {
            Component::Normal(part) => result.push(part),
            _ => return Err(error("bundle path contains an unsafe component")),
        }
    }
    if result.as_os_str().is_empty() {
        return Err(error("bundle path is empty"));
    }
    Ok(result)
}

/// Serializes a built frontend directory into a bundle.
pub fn encode_frontend_bundle(frontend_dir: &Path) -> Result<Vec<u8>, DevError> {
    let mut files = Vec::new();
    collect_bundle_files(frontend_dir, frontend_dir, &mut files)?;
    files.sort_by(|left, right| left.path.cmp(&right.path));
    let bundle = FrontendBundle { files };
    serde_json::to_vec(&bundle).map_err(|error| error.to_string().into())
}

fn collect_bundle_files(
    root: &Path,
    directory: &Path,
    files: &mut Vec<BundleFile>,
) -> Result<(), DevError> {
    use base64::Engine;

    let entries = fs::read_dir(directory).map_err(|error| error.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        let metadata = entry.metadata().map_err(|error| error.to_string())?;
        if metadata.is_dir() {
            collect_bundle_files(root, &path, files)?;
        } else if metadata.is_file() {
            let relative = path
                .strip_prefix(root)
                .map_err(|error| error.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            let bytes = fs::read(&path).map_err(|error| error.to_string())?;
            files.push(BundleFile {
                path: relative,
                content: base64::engine::general_purpose::STANDARD.encode(bytes),
            });
        } else {
            return Err(error("frontend bundle contains a non-regular file"));
        }
    }
    Ok(())
}

/// Decodes a bundle and validates every path.
pub fn decode_frontend_bundle(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, DevError> {
    use base64::Engine;

    if bytes.len() > MAX_BUNDLE_BYTES {
        return Err(error("frontend bundle exceeds the size limit"));
    }
    let bundle: FrontendBundle =
        serde_json::from_slice(bytes).map_err(|error| format!("invalid bundle: {error}"))?;
    let mut decoded = Vec::with_capacity(bundle.files.len());
    for file in bundle.files {
        safe_relative_path(&file.path)?;
        let contents = base64::engine::general_purpose::STANDARD
            .decode(file.content.trim())
            .map_err(|_| error("bundle file is not valid base64"))?;
        decoded.push((file.path, contents));
    }
    Ok(decoded)
}

fn read_pointer(directory: &Path, name: &str) -> Option<String> {
    let value = fs::read_to_string(directory.join(name)).ok()?;
    let trimmed = value.trim().to_owned();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn write_pointer(directory: &Path, name: &str, value: &str) -> Result<(), DevError> {
    fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    let staging = directory.join(format!("{name}.tmp"));
    fs::write(&staging, value).map_err(|error| error.to_string())?;
    fs::rename(&staging, directory.join(name)).map_err(|error| error.to_string().into())
}

fn safe_version_dir(version: &str) -> Result<String, DevError> {
    if version.is_empty()
        || version.len() > 64
        || !version.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_')
        })
        || version.starts_with('.')
    {
        return Err(error("invalid version name"));
    }
    Ok(version.to_owned())
}

fn frontend_root(state_dir: &Path) -> PathBuf {
    state_dir.join("frontend")
}

/// Installs a decoded frontend bundle under the versioned frontend directory.
///
/// The previous pointer is retained so that `rollback_frontend` can restore the
/// previously active frontend. On any error the staging directory is removed and
/// the current pointer is left untouched.
pub fn install_frontend(
    state_dir: &Path,
    version: &str,
    files: &[(String, Vec<u8>)],
) -> Result<(), DevError> {
    let version = safe_version_dir(version)?;
    let root = frontend_root(state_dir);
    fs::create_dir_all(&root).map_err(|error| error.to_string())?;
    let staging = root.join(format!(".staging-{version}"));
    if staging.exists() {
        fs::remove_dir_all(&staging).map_err(|error| error.to_string())?;
    }
    let write_result: Result<(), DevError> = (|| {
        for (path, contents) in files {
            let relative = safe_relative_path(path)?;
            let target = staging.join(&relative);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
            fs::write(&target, contents).map_err(|error| error.to_string())?;
        }
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    let target = root.join(&version);
    if target.exists() {
        fs::remove_dir_all(&target).map_err(|error| error.to_string())?;
    }
    fs::rename(&staging, &target).map_err(|error| error.to_string())?;
    let previous = read_pointer(&root, CURRENT_FILE);
    if let Some(previous) = previous
        && previous != version
    {
        write_pointer(&root, PREVIOUS_FILE, &previous)?;
    }
    write_pointer(&root, CURRENT_FILE, &version)?;
    Ok(())
}

/// Returns the active frontend version and directory, if one is installed.
pub fn current_frontend(state_dir: &Path) -> Option<(String, PathBuf)> {
    let root = frontend_root(state_dir);
    let version = read_pointer(&root, CURRENT_FILE)?;
    let directory = root.join(&version);
    if directory.is_dir() {
        Some((version, directory))
    } else {
        None
    }
}

/// The previous frontend version, if any.
pub fn previous_frontend(state_dir: &Path) -> Option<String> {
    read_pointer(&frontend_root(state_dir), PREVIOUS_FILE)
}

/// Swaps the `current` pointer back to the `previous` frontend.
pub fn rollback_frontend(state_dir: &Path) -> Result<Option<String>, DevError> {
    let root = frontend_root(state_dir);
    let previous = match read_pointer(&root, PREVIOUS_FILE) {
        Some(previous) => previous,
        None => return Ok(None),
    };
    if !root.join(&previous).is_dir() {
        return Ok(None);
    }
    let current = read_pointer(&root, CURRENT_FILE);
    write_pointer(&root, CURRENT_FILE, &previous)?;
    match current {
        Some(current) if current != previous => write_pointer(&root, PREVIOUS_FILE, &current)?,
        _ => {
            let staging = root.join(PREVIOUS_FILE);
            let _ = fs::remove_file(staging);
        }
    }
    Ok(Some(previous))
}

fn looks_like_executable(bytes: &[u8]) -> bool {
    let elf = bytes.starts_with(b"\x7fELF");
    let macho = bytes.len() >= 4
        && matches!(
            &bytes[..4],
            [0xcf, 0xfa, 0xed, 0xfe] | [0xce, 0xfa, 0xed, 0xfe] | [0xca, 0xfe, 0xba, 0xbe]
        );
    elf || macho
}

/// Replaces a backend executable with new bytes, keeping the previous binary
/// beside it as `<name>.old` and recording a pending marker until the new
/// binary confirms a healthy startup.
pub fn apply_backend(exe: &Path, bytes: &[u8]) -> Result<(), DevError> {
    if bytes.len() > MAX_ARTIFACT_BYTES {
        return Err(error("backend artifact exceeds the size limit"));
    }
    if !looks_like_executable(bytes) {
        return Err(error("backend artifact is not an executable"));
    }
    let old = exe.with_extension("old");
    let staging = exe.with_extension("new");
    fs::write(&staging, bytes).map_err(|error| error.to_string())?;
    set_executable(&staging)?;
    if old.exists() {
        fs::remove_file(&old).map_err(|error| error.to_string())?;
    }
    fs::rename(exe, &old).map_err(|error| error.to_string())?;
    if let Err(error) = fs::rename(&staging, exe) {
        let _ = fs::rename(&old, exe);
        return Err(error.to_string().into());
    }
    let marker = exe.with_extension("pending");
    let _ = fs::write(&marker, b"pending");
    Ok(())
}

#[cfg(unix)]
fn set_executable(path: &Path) -> Result<(), DevError> {
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = fs::metadata(path)
        .map_err(|error| error.to_string())?
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).map_err(|error| error.to_string().into())
}

#[cfg(not(unix))]
fn set_executable(_path: &Path) -> Result<(), DevError> {
    Ok(())
}

/// True while a freshly swapped backend has not yet confirmed a healthy start.
pub fn backend_pending(exe: &Path) -> bool {
    exe.with_extension("pending").exists()
}

/// Clears the pending marker and discards the backup after a healthy start.
pub fn confirm_backend(exe: &Path) {
    let marker = exe.with_extension("pending");
    let old = exe.with_extension("old");
    if marker.exists() {
        let _ = fs::remove_file(&marker);
        let _ = fs::remove_file(&old);
    }
}

/// Restores the previous backend binary if a pending update exists.
pub fn rollback_backend(exe: &Path) -> Result<bool, DevError> {
    let old = exe.with_extension("old");
    let marker = exe.with_extension("pending");
    if !old.exists() {
        return Ok(false);
    }
    let current = exe.to_path_buf();
    fs::rename(&current, exe.with_extension("failed")).map_err(|error| error.to_string())?;
    if let Err(error) = fs::rename(&old, &current) {
        let _ = fs::rename(exe.with_extension("failed"), &current);
        return Err(error.to_string().into());
    }
    let _ = fs::remove_file(&marker);
    let _ = fs::remove_file(exe.with_extension("failed"));
    Ok(true)
}

/// Joins an artifact path or URL against the endpoint base URL.
pub fn resolve_artifact_url(endpoint: &str, path: &str) -> String {
    if path.starts_with("http://") || path.starts_with("https://") {
        return path.to_owned();
    }
    format!(
        "{}/{}",
        endpoint.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

/// Fetches a URL with a size cap. Uses the blocking reqwest client inside a
/// blocking-friendly helper because the desktop app calls it from async tasks.
pub async fn download(url: &str, limit: usize) -> Result<Vec<u8>, DevError> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|error| error.to_string())?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(error(format!(
            "request failed with status {}",
            response.status()
        )));
    }
    let bytes = response.bytes().await.map_err(|error| error.to_string())?;
    if bytes.len() > limit {
        return Err(error("download exceeds the size limit"));
    }
    Ok(bytes.to_vec())
}

/// Downloads a manifest from `{endpoint}/manifest.json`.
pub async fn fetch_manifest(endpoint: &str) -> Result<Vec<u8>, DevError> {
    let url = resolve_artifact_url(endpoint, MANIFEST_FILE);
    download(&url, MAX_MANIFEST_BYTES).await
}

/// Downloads an artifact, verifying its declared size and BLAKE3 digest.
pub async fn fetch_artifact(endpoint: &str, artifact: &Artifact) -> Result<Vec<u8>, DevError> {
    let url = resolve_artifact_url(endpoint, &artifact.path);
    let bytes = download(&url, MAX_ARTIFACT_BYTES).await?;
    if bytes.len() as u64 != artifact.size {
        return Err(error("artifact size does not match the manifest"));
    }
    if blake3_hex(&bytes) != artifact.blake3.trim().to_lowercase() {
        return Err(error("artifact digest does not match the manifest"));
    }
    Ok(bytes)
}

/// Fetches and verifies a signed update before installing its artifacts.
/// If the frontend installation fails after a backend swap, restores the backend.
pub async fn flash_update(
    state_dir: &Path,
    endpoint: &str,
    public_key: &str,
    backend_path: Option<&Path>,
) -> Result<Manifest, DevError> {
    let bytes = fetch_manifest(endpoint).await?;
    let manifest = verify_signed_manifest(&bytes, public_key)?;
    let frontend = match &manifest.frontend {
        Some(artifact) => Some(decode_frontend_bundle(
            &fetch_artifact(endpoint, artifact).await?,
        )?),
        None => None,
    };
    let backend = match &manifest.backend {
        Some(artifact) => Some(fetch_artifact(endpoint, artifact).await?),
        None => None,
    };
    let swapped = if let Some(bytes) = backend {
        apply_backend(
            backend_path
                .ok_or_else(|| error("backend update requires an explicit executable path"))?,
            &bytes,
        )?;
        true
    } else {
        false
    };
    if let Some(files) = frontend {
        if let Err(failure) = install_frontend(state_dir, &manifest.version, &files) {
            if swapped {
                if let Some(path) = backend_path {
                    rollback_backend(path)?;
                }
            }
            return Err(failure);
        }
    }
    Ok(manifest)
}

/// Builds a manifest for a publish directory.
pub fn build_manifest(
    version: &str,
    notes: &str,
    frontend_bundle: Option<&[u8]>,
    backend_bytes: Option<&[u8]>,
) -> Manifest {
    Manifest {
        schema: 1,
        channel: "dev".to_owned(),
        version: version.to_owned(),
        published_at: String::new(),
        notes: notes.to_owned(),
        frontend: frontend_bundle.map(|bytes| Artifact {
            path: "bundle.json".to_owned(),
            blake3: blake3_hex(bytes),
            size: bytes.len() as u64,
        }),
        backend: backend_bytes.map(|bytes| Artifact {
            path: "backend.bin".to_owned(),
            blake3: blake3_hex(bytes),
            size: bytes.len() as u64,
        }),
    }
}

/// Writes a manifest to a file.
pub fn write_file(path: &Path, bytes: &[u8]) -> Result<(), DevError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let mut file = fs::File::create(path).map_err(|error| error.to_string())?;
    file.write_all(bytes)
        .map_err(|error| error.to_string().into())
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
        let directory = std::env::temp_dir().join(format!("plaza-dev-channel-{label}-{nanos}"));
        fs::create_dir_all(&directory).expect("create temporary directory");
        directory
    }

    const TEST_KEY: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

    fn sample_manifest() -> Manifest {
        Manifest {
            schema: 1,
            channel: "dev".to_owned(),
            version: "0.2.0-dev.1".to_owned(),
            published_at: "2026-12-18T00:00:00Z".to_owned(),
            notes: "test".to_owned(),
            frontend: Some(Artifact {
                path: "bundle.json".to_owned(),
                blake3: "abc".to_owned(),
                size: 3,
            }),
            backend: None,
        }
    }

    #[tokio::test]
    async fn signed_update_is_fetched_and_installed_over_http() {
        use std::io::{Read, Write};
        let root = temporary_directory("http-flash");
        let input = root.join("input");
        fs::create_dir_all(&input).expect("input");
        fs::write(input.join("index.html"), b"new frontend").expect("asset");
        let bundle = encode_frontend_bundle(&input).expect("bundle");
        let manifest = build_manifest("0.2.0-dev.1", "", Some(&bundle), None);
        let signed = sign_manifest(&manifest, TEST_KEY).expect("sign");
        let key = public_key_hex(TEST_KEY).expect("key");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("listen");
        let endpoint = format!("http://{}", listener.local_addr().expect("address"));
        let server = std::thread::spawn(move || {
            for body in [signed, bundle] {
                let (mut stream, _) = listener.accept().expect("accept");
                let mut request = [0_u8; 4096];
                let _ = stream.read(&mut request).expect("read request");
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .expect("headers");
                stream.write_all(&body).expect("body");
            }
        });
        let state = root.join("state");
        let result = flash_update(&state, &endpoint, &key, Some(&root.join("backend")))
            .await
            .expect("flash");
        assert_eq!(result.version, "0.2.0-dev.1");
        let (_, directory) = current_frontend(&state).expect("active frontend");
        assert_eq!(
            fs::read(directory.join("index.html")).expect("installed asset"),
            b"new frontend"
        );
        server.join().expect("server");
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn signed_manifest_round_trip_verifies_and_detects_tampering() {
        let manifest = sample_manifest();
        let signed = sign_manifest(&manifest, TEST_KEY).expect("sign");
        let public = public_key_hex(TEST_KEY).expect("public key");
        let verified = verify_signed_manifest(&signed, &public).expect("verify");
        assert_eq!(verified, manifest);

        let mut tampered = signed.clone();
        let position = tampered
            .windows(6)
            .position(|window| window == b"dev.1\"")
            .expect("find version");
        tampered[position] = b'2';
        assert!(verify_signed_manifest(&tampered, &public).is_err());
    }

    #[test]
    fn unsafe_bundle_paths_are_rejected() {
        assert!(safe_relative_path("index.html").is_ok());
        assert!(safe_relative_path("_app/immutable/entry/app.js").is_ok());
        assert!(safe_relative_path("../escape").is_err());
        assert!(safe_relative_path("/absolute").is_err());
        assert!(safe_relative_path("a/../../b").is_err());
        assert!(safe_relative_path("").is_err());
    }

    #[test]
    fn frontend_install_switches_pointer_and_rolls_back() {
        let state = temporary_directory("state");
        let files_v1 = vec![("index.html".to_owned(), b"v1".to_vec())];
        let files_v2 = vec![
            ("index.html".to_owned(), b"v2".to_vec()),
            ("_app/app.js".to_owned(), b"console.log(2)".to_vec()),
        ];
        install_frontend(&state, "0.1.0-dev.1", &files_v1).expect("install v1");
        let (version, directory) = current_frontend(&state).expect("current v1");
        assert_eq!(version, "0.1.0-dev.1");
        assert_eq!(
            fs::read(directory.join("index.html")).expect("read v1"),
            b"v1"
        );

        install_frontend(&state, "0.2.0-dev.1", &files_v2).expect("install v2");
        let (version, directory) = current_frontend(&state).expect("current v2");
        assert_eq!(version, "0.2.0-dev.1");
        assert_eq!(
            fs::read(directory.join("_app/app.js")).expect("read v2 asset"),
            b"console.log(2)"
        );

        let rolled = rollback_frontend(&state)
            .expect("rollback")
            .expect("previous");
        assert_eq!(rolled, "0.1.0-dev.1");
        let (version, _) = current_frontend(&state).expect("current after rollback");
        assert_eq!(version, "0.1.0-dev.1");
        fs::remove_dir_all(state).expect("cleanup state");
    }

    #[test]
    fn failed_frontend_install_leaves_current_unchanged() {
        let state = temporary_directory("state-fail");
        let files_v1 = vec![("index.html".to_owned(), b"v1".to_vec())];
        install_frontend(&state, "0.1.0-dev.1", &files_v1).expect("install v1");
        let bad = vec![("..".to_owned(), b"nope".to_vec())];
        assert!(install_frontend(&state, "0.2.0-dev.1", &bad).is_err());
        let (version, _) = current_frontend(&state).expect("current after failure");
        assert_eq!(version, "0.1.0-dev.1");
        assert!(!frontend_root(&state).join(".staging-0.2.0-dev.1").exists());
        fs::remove_dir_all(state).expect("cleanup state");
    }

    #[test]
    fn bundle_round_trip_and_digest_check() {
        let frontend = temporary_directory("frontend");
        fs::create_dir_all(frontend.join("_app")).expect("create nested");
        fs::write(frontend.join("index.html"), b"<html></html>").expect("write index");
        fs::write(frontend.join("_app/app.js"), b"console.log(1)").expect("write app");
        let bundle = encode_frontend_bundle(&frontend).expect("encode");
        let decoded = decode_frontend_bundle(&bundle).expect("decode");
        assert_eq!(decoded.len(), 2);
        assert!(decoded.iter().any(|(path, _)| path == "index.html"));
        assert!(decoded.iter().any(|(path, _)| path == "_app/app.js"));
        fs::remove_dir_all(frontend).expect("cleanup frontend");

        let manifest = build_manifest("0.1.0-dev.1", "note", Some(&bundle), None);
        let artifact = manifest.frontend.expect("frontend artifact");
        assert_eq!(artifact.size, bundle.len() as u64);
        assert_eq!(artifact.blake3, blake3_hex(&bundle));
    }

    #[test]
    fn backend_swap_keeps_backup_until_confirmed_and_can_roll_back() {
        let directory = temporary_directory("backend");
        let exe = directory.join("plaza-ui");
        fs::write(&exe, b"\x7fELFold-content").expect("write old backend");
        let new_bytes = b"\x7fELFnew-content";
        apply_backend(&exe, new_bytes).expect("apply backend");
        assert!(backend_pending(&exe));
        assert_eq!(fs::read(&exe).expect("read new"), new_bytes);
        assert_eq!(
            fs::read(exe.with_extension("old")).expect("read backup"),
            b"\x7fELFold-content"
        );
        let rolled = rollback_backend(&exe).expect("rollback");
        assert!(rolled);
        assert_eq!(fs::read(&exe).expect("restored"), b"\x7fELFold-content");
        assert!(!backend_pending(&exe));

        apply_backend(&exe, new_bytes).expect("apply again");
        confirm_backend(&exe);
        assert!(!backend_pending(&exe));
        assert!(!exe.with_extension("old").exists());
        assert!(apply_backend(&exe, b"not-an-executable").is_err());
        fs::remove_dir_all(directory).expect("cleanup backend");
    }

    #[test]
    fn config_round_trip() {
        let state = temporary_directory("config");
        let config = DevConfig {
            endpoint: Some("http://127.0.0.1:8787".to_owned()),
            public_key: Some("00".repeat(32)),
            auto: true,
        };
        save_config(&state, &config).expect("save");
        assert_eq!(load_config(&state).expect("load"), config);
        fs::remove_dir_all(state).expect("cleanup config");
    }

    #[test]
    fn artifact_url_resolution_handles_relative_and_absolute_paths() {
        assert_eq!(
            resolve_artifact_url("http://127.0.0.1:8787/", "bundle.json"),
            "http://127.0.0.1:8787/bundle.json"
        );
        assert_eq!(
            resolve_artifact_url("http://127.0.0.1:8787", "/stage/bundle.json"),
            "http://127.0.0.1:8787/stage/bundle.json"
        );
        assert_eq!(
            resolve_artifact_url("http://127.0.0.1:8787", "https://example.test/x"),
            "https://example.test/x"
        );
    }
}
