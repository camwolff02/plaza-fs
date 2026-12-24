// SPDX-License-Identifier: AGPL-3.0-only
//! Signed binary updates: offer verification, staging and the install record (fleet-v1 section 4).

use std::fs;
use std::path::{Path, PathBuf};

use data_encoding::BASE64;
use plaza_proto::ProtoError;
use plaza_proto::keys::SecretKey;
use plaza_proto::sign::{self, Context};
use plaza_proto::v1;
use prost::Message;
use serde::{Deserialize, Serialize};

use crate::config::write_atomic;

/// The daemon exit code that asks the supervisor to swap in the pending release.
pub const EXIT_UPDATE: i32 = 75;
/// The daemon exit code that asks the supervisor to restart it unchanged.
pub const EXIT_RESTART: i32 = 76;
/// The largest binary a node accepts, in bytes.
pub const MAX_BINARY_SIZE: u64 = 256 * 1024 * 1024;
/// Name of the daemon binary inside a release directory.
pub const BINARY_NAME: &str = "plazad";
/// Name of the symlink to the running release.
pub const CURRENT_LINK: &str = "current";
/// Name of the symlink to the release before the last swap.
pub const PREVIOUS_LINK: &str = "previous";

const MANIFEST_FILE: &str = "manifest";
const PENDING_FILE: &str = "pending";
const LAST_UPDATE_FILE: &str = "last-update";
const HEALTH_FILE: &str = "health";

/// Why an offer was rejected or an update step failed.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    /// The signature does not verify.
    #[error("manifest signature does not verify")]
    BadSignature,
    /// The signer is not one of the node's release keys.
    #[error("manifest signer is not a configured release key")]
    UnknownReleaseKey,
    /// The envelope or manifest does not decode.
    #[error("manifest does not decode: {0}")]
    BadManifest(String),
    /// The manifest is for another target.
    #[error("manifest target is {got:?}, this node is {expected:?}")]
    WrongTarget {
        /// This node's target.
        expected: String,
        /// The manifest's target.
        got: String,
    },
    /// The binary length differs from the manifest.
    #[error("binary is {actual} bytes, manifest says {manifest}")]
    SizeMismatch {
        /// Size in the manifest.
        manifest: u64,
        /// Size received.
        actual: u64,
    },
    /// The binary's BLAKE3 hash differs from the manifest.
    #[error("binary hash does not match the manifest")]
    HashMismatch,
    /// The release number is not above the installed one.
    #[error("release {offered} is not newer than installed release {installed}")]
    NotNewer {
        /// Offered release number.
        offered: u64,
        /// Installed release number.
        installed: u64,
    },
    /// The binary exceeds `MAX_BINARY_SIZE`.
    #[error("binary of {size} bytes exceeds the {MAX_BINARY_SIZE} byte limit")]
    TooLarge {
        /// Declared size.
        size: u64,
    },
    /// A file operation failed.
    #[error("{path}: {source}")]
    Io {
        /// The path concerned.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// A state file holds invalid JSON.
    #[error("{path}: {source}")]
    Json {
        /// The path concerned.
        path: PathBuf,
        /// The cause.
        source: serde_json::Error,
    },
}

/// How an update ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateResult {
    /// The new daemon reported healthy.
    Installed,
    /// The new daemon failed and the previous release runs again.
    RolledBack,
    /// The offer was refused before staging.
    Rejected,
}

/// The last update outcome, shown in `StatusQuery`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateRecord {
    /// The release concerned.
    pub release_number: u64,
    /// The outcome.
    pub result: UpdateResult,
    /// Why, in one line.
    pub reason: String,
    /// Unix time in seconds.
    pub time: i64,
}

/// The `<state>/bin/pending` file: the release to swap in at the next exit 75.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingUpdate {
    /// The release to install.
    pub release_number: u64,
    /// The encoded signed manifest, base64.
    pub manifest_b64: String,
}

/// This build's target triple, for the tier-1 targets; `unknown` elsewhere.
pub fn own_target() -> &'static str {
    if cfg!(all(target_arch = "aarch64", target_os = "macos")) {
        "aarch64-apple-darwin"
    } else if cfg!(all(target_arch = "x86_64", target_os = "macos")) {
        "x86_64-apple-darwin"
    } else if cfg!(all(target_arch = "x86_64", target_os = "linux")) {
        "x86_64-unknown-linux-gnu"
    } else if cfg!(all(target_arch = "aarch64", target_os = "linux")) {
        "aarch64-unknown-linux-gnu"
    } else if cfg!(all(target_arch = "x86_64", target_os = "windows")) {
        "x86_64-pc-windows-msvc"
    } else {
        "unknown"
    }
}

/// Checks an `UpdateOffer` against every rule of fleet-v1 section 4 and returns the manifest.
///
/// Fails with one distinct `UpdateError` per rule. REQ-FLT-002
pub fn verify_offer(
    signed_manifest_bytes: &[u8],
    binary: &[u8],
    release_keys: &[[u8; 32]],
    own_target: &str,
    installed_release: u64,
) -> Result<v1::ReleaseManifest, UpdateError> {
    let manifest = verify_manifest(
        signed_manifest_bytes,
        release_keys,
        own_target,
        installed_release,
    )?;
    let actual = u64::try_from(binary.len()).unwrap_or(u64::MAX);
    check_binary(&manifest, actual, blake3::hash(binary).as_bytes())?;
    Ok(manifest)
}

/// Checks the rules of fleet-v1 section 4 that need only the manifest: signature, release
/// key, target, size limit and release number.
///
/// Fails with one distinct `UpdateError` per rule. REQ-FLT-002
pub fn verify_manifest(
    signed_manifest_bytes: &[u8],
    release_keys: &[[u8; 32]],
    own_target: &str,
    installed_release: u64,
) -> Result<v1::ReleaseManifest, UpdateError> {
    // REQ-FLT-002
    let signed = v1::Signed::decode(signed_manifest_bytes)
        .map_err(|e| UpdateError::BadManifest(e.to_string()))?;
    let (manifest, signer) =
        sign::open::<v1::ReleaseManifest>(Context::Release, &signed).map_err(|e| {
            if matches!(e, ProtoError::BadSignature) {
                UpdateError::BadSignature
            } else {
                UpdateError::BadManifest(e.to_string())
            }
        })?;
    if !release_keys.contains(&signer) {
        return Err(UpdateError::UnknownReleaseKey);
    }
    if manifest.target != own_target {
        return Err(UpdateError::WrongTarget {
            expected: own_target.to_owned(),
            got: manifest.target,
        });
    }
    if manifest.binary_size > MAX_BINARY_SIZE {
        return Err(UpdateError::TooLarge {
            size: manifest.binary_size,
        });
    }
    if manifest.release_number <= installed_release {
        return Err(UpdateError::NotNewer {
            offered: manifest.release_number,
            installed: installed_release,
        });
    }
    Ok(manifest)
}

fn check_binary(
    manifest: &v1::ReleaseManifest,
    size: u64,
    hash: &[u8; 32],
) -> Result<(), UpdateError> {
    if size != manifest.binary_size {
        return Err(UpdateError::SizeMismatch {
            manifest: manifest.binary_size,
            actual: size,
        });
    }
    if hash.as_slice() != manifest.binary_hash.as_slice() {
        return Err(UpdateError::HashMismatch);
    }
    Ok(())
}

/// Signs a release manifest for `binary` and returns the encoded `Signed`. Release tooling only.
pub fn sign_release(
    release_sk: &SecretKey,
    version: &str,
    release_number: u64,
    target: &str,
    binary: &[u8],
    notes: &str,
    now: i64,
) -> Vec<u8> {
    let manifest = v1::ReleaseManifest {
        version: version.to_owned(),
        release_number,
        target: target.to_owned(),
        binary_hash: blake3::hash(binary).as_bytes().to_vec(),
        binary_size: u64::try_from(binary.len()).unwrap_or(u64::MAX),
        published_at: now,
        notes: notes.to_owned(),
    };
    sign::sign_message(Context::Release, release_sk, &manifest).encode_to_vec()
}

/// `<state>/bin`.
pub fn bin_dir(state_dir: &Path) -> PathBuf {
    state_dir.join("bin")
}

/// `<state>/bin/<release>`.
pub fn release_dir(state_dir: &Path, name: &str) -> PathBuf {
    bin_dir(state_dir).join(name)
}

/// `<state>/health`, written by the daemon once it runs well.
pub fn health_path(state_dir: &Path) -> PathBuf {
    state_dir.join(HEALTH_FILE)
}

fn io_err(path: &Path) -> impl FnOnce(std::io::Error) -> UpdateError + '_ {
    move |source| UpdateError::Io {
        path: path.to_owned(),
        source,
    }
}

/// Writes the offered binary and manifest under `<state>/bin/<n>/` and the pending file.
/// Returns the path of the staged binary. REQ-FLT-002
pub fn stage(
    state_dir: &Path,
    manifest: &v1::ReleaseManifest,
    signed_bytes: &[u8],
    binary: &[u8],
) -> Result<PathBuf, UpdateError> {
    // REQ-FLT-002
    let dir = release_dir(state_dir, &manifest.release_number.to_string());
    fs::create_dir_all(&dir).map_err(io_err(&dir))?;
    let bin = dir.join(BINARY_NAME);
    write_atomic(&bin, binary, Some(0o755)).map_err(io_err(&bin))?;
    write_pending(state_dir, manifest, signed_bytes)?;
    Ok(bin)
}

fn write_pending(
    state_dir: &Path,
    manifest: &v1::ReleaseManifest,
    signed_bytes: &[u8],
) -> Result<(), UpdateError> {
    let dir = release_dir(state_dir, &manifest.release_number.to_string());
    let mf = dir.join(MANIFEST_FILE);
    write_atomic(&mf, signed_bytes, None).map_err(io_err(&mf))?;
    let pending = PendingUpdate {
        release_number: manifest.release_number,
        manifest_b64: BASE64.encode(signed_bytes),
    };
    write_json(&bin_dir(state_dir).join(PENDING_FILE), &pending)
}

/// A binary being received in chunks for a verified manifest, hashed as it is written.
///
/// Nothing is staged until [`Staging::finish`] has checked the size and the hash.
// REQ-FLT-002
#[derive(Debug)]
pub struct Staging {
    state_dir: PathBuf,
    manifest: v1::ReleaseManifest,
    signed: Vec<u8>,
    part: PathBuf,
    file: fs::File,
    hasher: blake3::Hasher,
    size: u64,
}

impl Staging {
    /// Opens `<state>/bin/<n>/plazad.part` for a manifest that [`verify_manifest`] accepted.
    ///
    /// Fails when the file cannot be created.
    pub fn create(
        state_dir: &Path,
        manifest: v1::ReleaseManifest,
        signed_bytes: &[u8],
    ) -> Result<Self, UpdateError> {
        let dir = release_dir(state_dir, &manifest.release_number.to_string());
        fs::create_dir_all(&dir).map_err(io_err(&dir))?;
        let part = dir.join(format!("{BINARY_NAME}.part"));
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o755);
        let file = opts.open(&part).map_err(io_err(&part))?;
        Ok(Self {
            state_dir: state_dir.to_owned(),
            manifest,
            signed: signed_bytes.to_vec(),
            part,
            file,
            hasher: blake3::Hasher::new(),
            size: 0,
        })
    }

    /// The release number of the manifest.
    pub fn release_number(&self) -> u64 {
        self.manifest.release_number
    }

    /// Appends `chunk`.
    ///
    /// Fails when the binary grows past the manifest's size or the write fails.
    pub fn write(&mut self, chunk: &[u8]) -> Result<(), UpdateError> {
        use std::io::Write as _;
        let len = u64::try_from(chunk.len()).unwrap_or(u64::MAX);
        let size = self.size.saturating_add(len);
        if size > self.manifest.binary_size {
            return Err(UpdateError::SizeMismatch {
                manifest: self.manifest.binary_size,
                actual: size,
            });
        }
        self.file.write_all(chunk).map_err(io_err(&self.part))?;
        self.hasher.update(chunk);
        self.size = size;
        Ok(())
    }

    /// Checks size and hash, then places the binary and writes the pending file.
    ///
    /// Returns the path of the staged binary. Fails, and stages nothing, when the size or
    /// hash differs from the manifest or a file operation fails.
    pub fn finish(self) -> Result<PathBuf, UpdateError> {
        check_binary(&self.manifest, self.size, self.hasher.finalize().as_bytes())?;
        self.file.sync_all().map_err(io_err(&self.part))?;
        let bin = self.part.with_file_name(BINARY_NAME);
        fs::rename(&self.part, &bin).map_err(io_err(&bin))?;
        write_pending(&self.state_dir, &self.manifest, &self.signed)?;
        Ok(bin)
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        // Absent after a successful finish; otherwise an unfinished part is worthless.
        let _ = fs::remove_file(&self.part);
    }
}

/// Reads `<state>/bin/pending`, if any.
pub fn read_pending(state_dir: &Path) -> Result<Option<PendingUpdate>, UpdateError> {
    read_json(&bin_dir(state_dir).join(PENDING_FILE))
}

/// Deletes `<state>/bin/pending`; absent is fine.
pub fn clear_pending(state_dir: &Path) -> Result<(), UpdateError> {
    let p = bin_dir(state_dir).join(PENDING_FILE);
    match fs::remove_file(&p) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io_err(&p)(e)),
        _ => Ok(()),
    }
}

/// The release number of the manifest in the `current` release, 0 if there is none.
pub fn installed_release(state_dir: &Path) -> u64 {
    let Some(name) = link_name(state_dir, CURRENT_LINK) else {
        return 0;
    };
    let Ok(bytes) = fs::read(release_dir(state_dir, &name).join(MANIFEST_FILE)) else {
        return 0;
    };
    // The file was written by `stage` after verification.
    v1::Signed::decode(bytes.as_slice())
        .ok()
        .and_then(|s| v1::ReleaseManifest::decode(s.body.as_slice()).ok())
        .map_or(0, |m| m.release_number)
}

/// Tells the supervisor the daemon is healthy: writes `release_number` to `<state>/health`.
pub fn write_health(state_dir: &Path, release_number: u64) -> Result<(), UpdateError> {
    let p = health_path(state_dir);
    write_atomic(&p, release_number.to_string().as_bytes(), None).map_err(io_err(&p))
}

/// The release number in `<state>/health`, if the file is there and well formed.
pub fn read_health(state_dir: &Path) -> Option<u64> {
    fs::read_to_string(health_path(state_dir))
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// The last update outcome, or `None` if there is none or it cannot be read.
pub fn last_update(state_dir: &Path) -> Option<UpdateRecord> {
    read_json(&bin_dir(state_dir).join(LAST_UPDATE_FILE))
        .ok()
        .flatten()
}

/// Replaces the last update outcome. REQ-FLT-003
pub fn record_update(state_dir: &Path, record: &UpdateRecord) -> Result<(), UpdateError> {
    // REQ-FLT-003
    fs::create_dir_all(bin_dir(state_dir)).map_err(io_err(&bin_dir(state_dir)))?;
    write_json(&bin_dir(state_dir).join(LAST_UPDATE_FILE), record)
}

/// The release directory name that link `<state>/bin/<link>` points at.
pub fn link_name(state_dir: &Path, link: &str) -> Option<String> {
    let path = bin_dir(state_dir).join(link);
    #[cfg(unix)]
    let target = fs::read_link(path).ok()?;
    #[cfg(not(unix))]
    let target = PathBuf::from(fs::read_to_string(path).ok()?.trim());
    target.file_name().map(|n| n.to_string_lossy().into_owned())
}

/// Atomically points link `<state>/bin/<link>` at release directory `name`.
/// On non-unix systems the link is a text file holding `name`.
pub fn set_link(state_dir: &Path, link: &str, name: &str) -> Result<(), UpdateError> {
    let path = bin_dir(state_dir).join(link);
    #[cfg(unix)]
    {
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(format!(".{}.tmp", std::process::id()));
        let tmp = PathBuf::from(tmp);
        // A stale temporary from a crash; absent is the normal case.
        let _ = fs::remove_file(&tmp);
        std::os::unix::fs::symlink(name, &tmp).map_err(io_err(&tmp))?;
        fs::rename(&tmp, &path).map_err(io_err(&path))
    }
    #[cfg(not(unix))]
    {
        write_atomic(&path, name.as_bytes(), None).map_err(io_err(&path))
    }
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), UpdateError> {
    let bytes = serde_json::to_vec(value).map_err(|source| UpdateError::Json {
        path: path.to_owned(),
        source,
    })?;
    write_atomic(path, &bytes, None).map_err(io_err(path))
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<Option<T>, UpdateError> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|source| UpdateError::Json {
                path: path.to_owned(),
                source,
            }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io_err(path)(e)),
    }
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

    const TARGET: &str = "test-target";
    const BINARY: &[u8] = b"#!/bin/sh\nexit 0\n";

    fn key() -> SecretKey {
        SecretKey::from_seed([9; 32])
    }

    fn signed(n: u64, target: &str, binary: &[u8]) -> Vec<u8> {
        sign_release(&key(), "0.1.0", n, target, binary, "notes", 1_700_000_000)
    }

    // verifies REQ-FLT-002
    #[test]
    fn chunked_binary_is_hashed_as_it_arrives_and_staged_only_when_it_matches() {
        let dir = tempfile::tempdir().unwrap();
        let bytes = signed(4, TARGET, BINARY);
        let m = verify_manifest(&bytes, &[key().public()], TARGET, 0).unwrap();
        let mut tampered = BINARY.to_vec();
        tampered[0] ^= 1;
        let mut bad = Staging::create(dir.path(), m.clone(), &bytes).unwrap();
        for chunk in tampered.chunks(5) {
            bad.write(chunk).unwrap();
        }
        assert!(matches!(bad.finish(), Err(UpdateError::HashMismatch)));
        assert!(read_pending(dir.path()).unwrap().is_none());
        assert!(!dir.path().join("bin/4/plazad.part").exists());

        let mut long = Staging::create(dir.path(), m.clone(), &bytes).unwrap();
        long.write(BINARY).unwrap();
        assert!(matches!(
            long.write(b"x"),
            Err(UpdateError::SizeMismatch { .. })
        ));
        drop(long);

        let mut good = Staging::create(dir.path(), m, &bytes).unwrap();
        for chunk in BINARY.chunks(5) {
            good.write(chunk).unwrap();
        }
        let bin = good.finish().unwrap();
        assert_eq!(fs::read(&bin).unwrap(), BINARY);
        assert_eq!(read_pending(dir.path()).unwrap().unwrap().release_number, 4);
    }

    // verifies REQ-FLT-002
    #[test]
    fn accepts_a_good_offer() {
        let bytes = signed(3, TARGET, BINARY);
        let m = verify_offer(&bytes, BINARY, &[key().public()], TARGET, 2).unwrap();
        assert_eq!(m.release_number, 3);
        assert_eq!(m.version, "0.1.0");
        assert_eq!(m.binary_hash, blake3::hash(BINARY).as_bytes().to_vec());
    }

    // verifies REQ-FLT-002
    #[test]
    fn every_rule_has_its_own_error() {
        let keys = [key().public()];
        let good = signed(3, TARGET, BINARY);

        let mut tampered = good.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 1;
        assert!(matches!(
            verify_offer(&tampered, BINARY, &keys, TARGET, 0),
            Err(UpdateError::BadSignature)
        ));
        assert!(matches!(
            verify_offer(b"\xff\xff", BINARY, &keys, TARGET, 0),
            Err(UpdateError::BadManifest(_))
        ));

        let other = [SecretKey::from_seed([1; 32]).public()];
        assert!(matches!(
            verify_offer(&good, BINARY, &other, TARGET, 0),
            Err(UpdateError::UnknownReleaseKey)
        ));
        assert!(matches!(
            verify_offer(&good, BINARY, &[], TARGET, 0),
            Err(UpdateError::UnknownReleaseKey)
        ));

        assert!(matches!(
            verify_offer(&good, BINARY, &keys, "other", 0),
            Err(UpdateError::WrongTarget { .. })
        ));

        assert!(matches!(
            verify_offer(&good, b"shorter", &keys, TARGET, 0),
            Err(UpdateError::SizeMismatch { .. })
        ));

        let mut same_len = BINARY.to_vec();
        same_len[0] ^= 1;
        assert!(matches!(
            verify_offer(&good, &same_len, &keys, TARGET, 0),
            Err(UpdateError::HashMismatch)
        ));

        assert!(matches!(
            verify_offer(&good, BINARY, &keys, TARGET, 3),
            Err(UpdateError::NotNewer {
                offered: 3,
                installed: 3
            })
        ));
        assert!(matches!(
            verify_offer(&good, BINARY, &keys, TARGET, 4),
            Err(UpdateError::NotNewer {
                offered: 3,
                installed: 4
            })
        ));
    }

    // verifies REQ-FLT-002
    #[test]
    fn rejects_oversized_binary() {
        let manifest = v1::ReleaseManifest {
            version: "1".into(),
            release_number: 5,
            target: TARGET.into(),
            binary_hash: vec![0; 32],
            binary_size: MAX_BINARY_SIZE + 1,
            published_at: 0,
            notes: String::new(),
        };
        let bytes = sign::sign_message(Context::Release, &key(), &manifest).encode_to_vec();
        assert!(matches!(
            verify_offer(&bytes, BINARY, &[key().public()], TARGET, 0),
            Err(UpdateError::TooLarge { size }) if size == MAX_BINARY_SIZE + 1
        ));
    }

    #[test]
    fn manifest_signed_in_another_context_is_rejected() {
        let manifest = v1::ReleaseManifest {
            release_number: 9,
            target: TARGET.into(),
            ..Default::default()
        };
        let bytes = sign::sign_message(Context::Announce, &key(), &manifest).encode_to_vec();
        assert!(matches!(
            verify_offer(&bytes, BINARY, &[key().public()], TARGET, 0),
            Err(UpdateError::BadSignature)
        ));
    }

    // verifies REQ-FLT-002
    #[test]
    fn stage_layout_and_installed_release() {
        let dir = tempfile::tempdir().unwrap();
        let bytes = signed(4, TARGET, BINARY);
        let m = verify_offer(&bytes, BINARY, &[key().public()], TARGET, 0).unwrap();
        let bin = stage(dir.path(), &m, &bytes, BINARY).unwrap();
        assert_eq!(bin, dir.path().join("bin/4/plazad"));
        assert_eq!(fs::read(&bin).unwrap(), BINARY);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&bin).unwrap().permissions().mode() & 0o777,
                0o755
            );
        }
        let pending = read_pending(dir.path()).unwrap().unwrap();
        assert_eq!(pending.release_number, 4);
        assert_eq!(
            BASE64.decode(pending.manifest_b64.as_bytes()).unwrap(),
            bytes
        );

        assert_eq!(installed_release(dir.path()), 0);
        set_link(dir.path(), CURRENT_LINK, "4").unwrap();
        assert_eq!(link_name(dir.path(), CURRENT_LINK).as_deref(), Some("4"));
        assert_eq!(installed_release(dir.path()), 4);
        // Anti-rollback now refuses the same release.
        assert!(matches!(
            verify_offer(
                &bytes,
                BINARY,
                &[key().public()],
                TARGET,
                installed_release(dir.path())
            ),
            Err(UpdateError::NotNewer { .. })
        ));
        clear_pending(dir.path()).unwrap();
        assert!(read_pending(dir.path()).unwrap().is_none());
        clear_pending(dir.path()).unwrap();
    }

    #[test]
    fn set_link_replaces_existing_link() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(bin_dir(dir.path())).unwrap();
        set_link(dir.path(), CURRENT_LINK, "0").unwrap();
        set_link(dir.path(), CURRENT_LINK, "1").unwrap();
        assert_eq!(link_name(dir.path(), CURRENT_LINK).as_deref(), Some("1"));
    }

    // verifies REQ-FLT-003
    #[test]
    fn update_record_and_health_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        assert!(last_update(dir.path()).is_none());
        let rec = UpdateRecord {
            release_number: 2,
            result: UpdateResult::RolledBack,
            reason: "no health".into(),
            time: 5,
        };
        record_update(dir.path(), &rec).unwrap();
        assert_eq!(last_update(dir.path()), Some(rec));
        let raw = fs::read_to_string(dir.path().join("bin/last-update")).unwrap();
        assert!(raw.contains("\"rolled_back\""), "{raw}");

        assert_eq!(read_health(dir.path()), None);
        write_health(dir.path(), 7).unwrap();
        assert_eq!(read_health(dir.path()), Some(7));
    }

    #[test]
    fn own_target_is_a_known_triple_here() {
        assert_ne!(own_target(), "unknown");
    }
}
