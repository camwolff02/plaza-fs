// SPDX-License-Identifier: AGPL-3.0-only
//! The node's device key, persona, device certificate and profile (identity-v1 section 3).

use std::fs;
use std::path::{Path, PathBuf};

use plaza_proto::identity::{issue_device_cert, verify_device_cert};
use plaza_proto::ids::{DeviceId, PersonaId};
use plaza_proto::keys::{SecretKey, load_or_create};
use plaza_proto::sign::{self, Context};
use plaza_proto::v1;
use prost::Message;

use crate::config::write_atomic;
use crate::error::{NodeError, Result};
use crate::telemetry::unix_now;

/// File name of the device key in the state directory.
pub const DEVICE_KEY_FILE: &str = "device.key";
/// File name of the persona key in the state directory.
pub const PERSONA_KEY_FILE: &str = "persona.key";
const CERT_FILE: &str = "device.cert";
const PROFILE_FILE: &str = "persona.profile";

/// The persona this device acts for, with its signed documents.
#[derive(Clone, Debug)]
pub struct Persona {
    /// The persona secret key.
    pub secret: SecretKey,
    /// The persona id.
    pub id: PersonaId,
    /// The display name in the profile.
    pub display_name: String,
    /// The encoded `Signed(DeviceCertificate)` for this device.
    pub certificate: Vec<u8>,
    /// The encoded `Signed(PersonaProfile)`.
    pub profile: Vec<u8>,
}

/// Loads the device key, creating it on first start. Fails on an I/O or key format error.
pub fn load_device_key(state_dir: &Path) -> Result<SecretKey> {
    Ok(load_or_create(&state_dir.join(DEVICE_KEY_FILE))?)
}

/// Loads the persona, creating a fresh one on first start, and makes sure the device
/// certificate names `device` and `device_name`. Fails on an I/O or key format error.
// REQ-SEC-001, REQ-SHR-001
pub fn load_persona(state_dir: &Path, device: DeviceId, device_name: &str) -> Result<Persona> {
    let secret = load_or_create(&state_dir.join(PERSONA_KEY_FILE))?;
    let id = PersonaId::new(secret.public());
    let profile = read_signed(&state_dir.join(PROFILE_FILE))
        .and_then(|s| verified_profile(&s, id).map(|p| (s, p)));
    let (profile, display_name) = match profile {
        Some((signed, p)) => (signed.encode_to_vec(), p.display_name),
        None => {
            let signed = sign_profile(&secret, device_name);
            save_signed(&state_dir.join(PROFILE_FILE), &signed)?;
            (signed.encode_to_vec(), device_name.to_owned())
        }
    };
    let mut persona = Persona {
        secret,
        id,
        display_name,
        certificate: Vec::new(),
        profile,
    };
    persona.certificate = ensure_cert(state_dir, &persona.secret, device, device_name)?;
    Ok(persona)
}

/// Re-signs the profile with `display_name` and stores it. Fails on an I/O error.
pub fn set_display_name(state_dir: &Path, persona: &mut Persona, display_name: &str) -> Result<()> {
    let signed = sign_profile(&persona.secret, display_name);
    save_signed(&state_dir.join(PROFILE_FILE), &signed)?;
    persona.profile = signed.encode_to_vec();
    display_name.clone_into(&mut persona.display_name);
    Ok(())
}

/// Issues a new device certificate for `device_name` and stores it. Fails on an I/O error.
pub fn reissue_cert(
    state_dir: &Path,
    persona: &mut Persona,
    device: DeviceId,
    device_name: &str,
) -> Result<()> {
    let signed = issue_device_cert(
        &persona.secret,
        *device.as_bytes(),
        device_name,
        unix_now(),
        0,
    );
    save_signed(&state_dir.join(CERT_FILE), &signed)?;
    persona.certificate = signed.encode_to_vec();
    Ok(())
}

/// Replaces the persona with one received over a device link and stores it.
///
/// Fails when the certificate does not name `device` under the received persona, or on I/O.
// REQ-SHR-008
pub fn adopt_persona(
    state_dir: &Path,
    device: DeviceId,
    seed: &[u8],
    certificate: &[u8],
    profile: &[u8],
) -> Result<Persona> {
    let seed = <[u8; 32]>::try_from(seed)
        .map_err(|_| NodeError::BadRequest("persona seed is not 32 bytes".into()))?;
    let secret = SecretKey::from_seed(seed);
    let id = PersonaId::new(secret.public());
    let cert_env = v1::Signed::decode(certificate)
        .map_err(|e| NodeError::BadRequest(format!("certificate: {e}")))?;
    let cert = verify_device_cert(&cert_env, unix_now())?;
    if cert.persona != id.as_bytes().as_slice() || cert.device != device.as_bytes().as_slice() {
        return Err(NodeError::BadRequest(
            "certificate does not name this device".into(),
        ));
    }
    let profile_env =
        v1::Signed::decode(profile).map_err(|e| NodeError::BadRequest(format!("profile: {e}")))?;
    let display_name = verified_profile(&profile_env, id)
        .map(|p| p.display_name)
        .ok_or_else(|| NodeError::BadRequest("profile does not verify".into()))?;
    let key_path = state_dir.join(PERSONA_KEY_FILE);
    back_up(&key_path)?;
    write_atomic(&key_path, &seed, Some(0o600))
        .map_err(NodeError::io(format!("write {}", key_path.display())))?;
    save_signed(&state_dir.join(CERT_FILE), &cert_env)?;
    save_signed(&state_dir.join(PROFILE_FILE), &profile_env)?;
    Ok(Persona {
        secret,
        id,
        display_name,
        certificate: certificate.to_vec(),
        profile: profile.to_vec(),
    })
}

/// Verifies a peer's Hello certificate for the TLS-authenticated `remote` at `now`.
///
/// Returns the certificate. Fails when it does not decode, does not verify, has expired,
/// or names another device (pxp-v1 section 4).
// REQ-SEC-001
pub fn verify_peer_cert(
    encoded: &[u8],
    remote: DeviceId,
    now: i64,
) -> Result<v1::DeviceCertificate> {
    let signed = v1::Signed::decode(encoded)
        .map_err(|e| NodeError::BadRequest(format!("certificate: {e}")))?;
    let cert = verify_device_cert(&signed, now)?;
    if cert.device != remote.as_bytes().as_slice() {
        return Err(NodeError::Forbidden(
            "certificate names another device".into(),
        ));
    }
    Ok(cert)
}

/// The display name in an encoded profile signed by `persona`, if it verifies.
pub fn profile_name(encoded: &[u8], persona: PersonaId) -> Option<String> {
    let signed = v1::Signed::decode(encoded).ok()?;
    verified_profile(&signed, persona).map(|p| p.display_name)
}

fn back_up(path: &Path) -> Result<()> {
    let old = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(NodeError::io(format!("read {}", path.display()))(e)),
    };
    let stamp = unix_now();
    let free = (0u32..1000)
        .map(|n| {
            let mut name = path.as_os_str().to_owned();
            name.push(format!(".{stamp}-{n}.bak"));
            PathBuf::from(name)
        })
        .find(|p| !p.exists())
        .ok_or_else(|| NodeError::Conflict("no free backup name for the persona key".into()))?;
    write_atomic(&free, &old, Some(0o600))
        .map_err(NodeError::io(format!("write {}", free.display())))
}

fn ensure_cert(
    state_dir: &Path,
    persona: &SecretKey,
    device: DeviceId,
    name: &str,
) -> Result<Vec<u8>> {
    let path = state_dir.join(CERT_FILE);
    if let Some(signed) = read_signed(&path)
        && let Ok(cert) = verify_device_cert(&signed, unix_now())
        && cert.persona == persona.public().as_slice()
        && cert.device == device.as_bytes().as_slice()
        && cert.device_name == name
    {
        return Ok(signed.encode_to_vec());
    }
    let signed = issue_device_cert(persona, *device.as_bytes(), name, unix_now(), 0);
    save_signed(&path, &signed)?;
    Ok(signed.encode_to_vec())
}

fn sign_profile(secret: &SecretKey, display_name: &str) -> v1::Signed {
    let profile = v1::PersonaProfile {
        persona: secret.public().to_vec(),
        display_name: display_name.to_owned(),
        updated_at: unix_now(),
    };
    sign::sign_message(Context::PersonaProfile, secret, &profile)
}

fn verified_profile(signed: &v1::Signed, persona: PersonaId) -> Option<v1::PersonaProfile> {
    let (profile, signer): (v1::PersonaProfile, _) =
        sign::open(Context::PersonaProfile, signed).ok()?;
    (signer == *persona.as_bytes() && profile.persona == persona.as_bytes().as_slice())
        .then_some(profile)
}

fn read_signed(path: &PathBuf) -> Option<v1::Signed> {
    let bytes = fs::read(path).ok()?;
    v1::Signed::decode(bytes.as_slice()).ok()
}

fn save_signed(path: &Path, signed: &v1::Signed) -> Result<()> {
    write_atomic(path, &signed.encode_to_vec(), Some(0o600))
        .map_err(NodeError::io(format!("write {}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    // verifies REQ-SEC-001
    #[test]
    fn persona_is_stable_and_cert_follows_the_name() {
        let dir = tempfile::tempdir().unwrap();
        let device = DeviceId::new(load_device_key(dir.path()).unwrap().public());
        let a = load_persona(dir.path(), device, "laptop").unwrap();
        let b = load_persona(dir.path(), device, "laptop").unwrap();
        assert_eq!(a.id, b.id);
        assert_eq!(a.certificate, b.certificate);
        let renamed = load_persona(dir.path(), device, "desk").unwrap();
        let cert = verify_peer_cert(&renamed.certificate, device, unix_now()).unwrap();
        assert_eq!(cert.device_name, "desk");
        assert_eq!(profile_name(&a.profile, a.id).as_deref(), Some("laptop"));
    }

    // verifies REQ-SHR-008
    #[test]
    fn adopting_a_persona_keeps_a_backup_of_the_old_key() {
        let dir = tempfile::tempdir().unwrap();
        let device = DeviceId::new(load_device_key(dir.path()).unwrap().public());
        let old = load_persona(dir.path(), device, "laptop").unwrap();
        let other = tempfile::tempdir().unwrap();
        let theirs = load_persona(other.path(), device, "laptop").unwrap();
        let adopted = adopt_persona(
            dir.path(),
            device,
            &theirs.secret.seed(),
            &theirs.certificate,
            &theirs.profile,
        )
        .unwrap();
        assert_eq!(adopted.id, theirs.id);
        let backups: Vec<Vec<u8>> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "bak"))
            .map(|p| fs::read(p).unwrap())
            .collect();
        assert_eq!(backups, vec![old.secret.seed().to_vec()]);
    }

    #[test]
    fn peer_cert_must_name_the_authenticated_device() {
        let dir = tempfile::tempdir().unwrap();
        let device = DeviceId::new(load_device_key(dir.path()).unwrap().public());
        let p = load_persona(dir.path(), device, "laptop").unwrap();
        let other = DeviceId::new([9; 32]);
        assert!(matches!(
            verify_peer_cert(&p.certificate, other, unix_now()),
            Err(NodeError::Forbidden(_))
        ));
    }
}
