// SPDX-License-Identifier: AGPL-3.0-only
//! The node configuration file, `<state>/config.toml`.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use plaza_proto::ids::PersonaId;
use serde::{Deserialize, Serialize};

/// File name of the configuration inside the state directory.
pub const CONFIG_FILE: &str = "config.toml";
/// The smallest allowed rescan interval in seconds.
pub const MIN_RESCAN_INTERVAL_S: u64 = 5;

/// Why a configuration could not be loaded, saved or accepted.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// A file operation failed.
    #[error("config file {path}: {source}")]
    Io {
        /// The file concerned.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// The file is not valid TOML for this schema.
    #[error("config file {path}: {source}")]
    Parse {
        /// The file concerned.
        path: PathBuf,
        /// The cause.
        source: toml::de::Error,
    },
    /// The configuration could not be written as TOML.
    #[error("config could not be serialized: {0}")]
    Serialize(#[from] toml::ser::Error),
    /// `device_name` is empty.
    #[error("device_name must not be empty")]
    EmptyDeviceName,
    /// `sync.rescan_interval_s` is below the minimum.
    #[error("sync.rescan_interval_s is {value}, the minimum is {min}")]
    RescanTooSmall {
        /// The configured value.
        value: u64,
        /// The minimum.
        min: u64,
    },
    /// `network.relay` is a string other than `default` or `disabled`.
    #[error("network.relay must be \"default\", \"disabled\" or a list of URLs, got {0:?}")]
    BadRelayWord(String),
    /// `network.relay` is an empty list.
    #[error("network.relay list must not be empty; use \"disabled\" to turn relays off")]
    EmptyRelayList,
    /// A relay entry is not a URL.
    #[error("network.relay entry {0:?} is not a URL (expected scheme://host)")]
    BadRelayUrl(String),
    /// A discovery server entry is not a URL.
    #[error("network.discovery_servers entry {0:?} is not a URL (expected scheme://host)")]
    BadDiscoveryUrl(String),
    /// An operator is not a persona id.
    #[error("fleet.operators entry {value:?} is not a persona id: {reason}")]
    BadOperator {
        /// The entry.
        value: String,
        /// The cause.
        reason: String,
    },
    /// A release key is not 64 hex digits.
    #[error("fleet.release_keys entry {0:?} is not a 32-byte hex key")]
    BadReleaseKey(String),
}

/// Which relay servers the node may use.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RelaySetting {
    /// `"default"` or `"disabled"`, kept as text and checked by `validate`.
    Word(String),
    /// An explicit list of relay URLs.
    Urls(Vec<String>),
}

impl RelaySetting {
    /// The word for the built-in relays.
    pub const DEFAULT: &'static str = "default";
    /// The word for no relays.
    pub const DISABLED: &'static str = "disabled";

    /// The built-in relay setting.
    pub fn builtin() -> Self {
        Self::Word(Self::DEFAULT.to_owned())
    }

    /// True if the node must not use any relay.
    pub fn is_disabled(&self) -> bool {
        matches!(self, Self::Word(w) if w == Self::DISABLED)
    }

    fn validate(&self) -> Result<(), ConfigError> {
        match self {
            Self::Word(w) if w == Self::DEFAULT || w == Self::DISABLED => Ok(()),
            Self::Word(w) => Err(ConfigError::BadRelayWord(w.clone())),
            Self::Urls(urls) if urls.is_empty() => Err(ConfigError::EmptyRelayList),
            Self::Urls(urls) => urls.iter().try_for_each(|u| {
                if looks_like_url(u) {
                    Ok(())
                } else {
                    Err(ConfigError::BadRelayUrl(u.clone()))
                }
            }),
        }
    }
}

/// The `[network]` section.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct NetworkConfig {
    /// UDP port to listen on, 0 for any.
    pub listen_port: u16,
    /// Relay servers; written out explicitly so the user can see it (REQ-FLT-004).
    pub relay: RelaySetting,
    /// Whether to announce and browse on the local network.
    pub local_discovery: bool,
    /// Discovery server URLs; the only discovery services the node contacts.
    pub discovery_servers: Vec<String>,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            listen_port: 0,
            relay: RelaySetting::builtin(),
            local_discovery: true,
            discovery_servers: Vec::new(),
        }
    }
}

/// The `[control]` section.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ControlConfig {
    /// Loopback TCP port of the control API, 0 for any.
    pub port: u16,
}

/// The `[sync]` section.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct SyncConfig {
    /// Seconds between full rescans.
    pub rescan_interval_s: u64,
    /// Old versions kept per file.
    pub versions_keep: u32,
}

impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            rescan_interval_s: 60,
            versions_keep: 5,
        }
    }
}

/// The `[fleet]` section. Fleet administration is off while `operators` is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct FleetConfig {
    /// Persona ids that may administer this node.
    pub operators: Vec<String>,
    /// Hex Ed25519 public keys that may sign releases.
    pub release_keys: Vec<String>,
    /// Hide folder-relative paths from telemetry.
    pub redact_paths: bool,
}

/// The whole node configuration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeConfig {
    /// Human name of this device.
    pub device_name: String,
    /// Network settings.
    #[serde(default)]
    pub network: NetworkConfig,
    /// Control API settings.
    #[serde(default)]
    pub control: ControlConfig,
    /// Sync settings.
    #[serde(default)]
    pub sync: SyncConfig,
    /// Fleet administration settings.
    #[serde(default)]
    pub fleet: FleetConfig,
}

impl NodeConfig {
    /// The default configuration for a device called `name`.
    pub fn default_for(name: &str) -> Self {
        Self {
            device_name: name.to_owned(),
            network: NetworkConfig::default(),
            control: ControlConfig::default(),
            sync: SyncConfig::default(),
            fleet: FleetConfig::default(),
        }
    }

    /// Path of the configuration file in `state_dir`.
    pub fn path(state_dir: &Path) -> PathBuf {
        state_dir.join(CONFIG_FILE)
    }

    /// Reads and validates `<state_dir>/config.toml`.
    ///
    /// Fails if the file is missing, is not valid, or breaks a rule of `validate`.
    pub fn load(state_dir: &Path) -> Result<Self, ConfigError> {
        let path = Self::path(state_dir);
        let text = fs::read_to_string(&path).map_err(|source| ConfigError::Io {
            path: path.clone(),
            source,
        })?;
        let cfg: Self =
            toml::from_str(&text).map_err(|source| ConfigError::Parse { path, source })?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Validates, then atomically writes `<state_dir>/config.toml`.
    pub fn save(&self, state_dir: &Path) -> Result<(), ConfigError> {
        self.validate()?;
        let text = toml::to_string_pretty(self)?;
        let path = Self::path(state_dir);
        fs::create_dir_all(state_dir).map_err(|source| ConfigError::Io {
            path: path.clone(),
            source,
        })?;
        write_atomic(&path, text.as_bytes(), None)
            .map_err(|source| ConfigError::Io { path, source })
    }

    /// Checks every rule that the schema cannot express.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.device_name.trim().is_empty() {
            return Err(ConfigError::EmptyDeviceName);
        }
        if self.sync.rescan_interval_s < MIN_RESCAN_INTERVAL_S {
            return Err(ConfigError::RescanTooSmall {
                value: self.sync.rescan_interval_s,
                min: MIN_RESCAN_INTERVAL_S,
            });
        }
        self.network.relay.validate()?;
        if let Some(bad) = self
            .network
            .discovery_servers
            .iter()
            .find(|u| !looks_like_url(u))
        {
            return Err(ConfigError::BadDiscoveryUrl(bad.clone()));
        }
        self.operator_ids()?;
        self.release_key_bytes()?;
        Ok(())
    }

    /// True if fleet administration is on (REQ-FLT-004).
    pub fn fleet_enabled(&self) -> bool {
        // REQ-FLT-004
        !self.fleet.operators.is_empty()
    }

    /// The operators as persona ids.
    pub fn operator_ids(&self) -> Result<Vec<PersonaId>, ConfigError> {
        self.fleet
            .operators
            .iter()
            .map(|s| {
                s.parse::<PersonaId>()
                    .map_err(|e| ConfigError::BadOperator {
                        value: s.clone(),
                        reason: e.to_string(),
                    })
            })
            .collect()
    }

    /// The release keys as 32-byte public keys.
    pub fn release_key_bytes(&self) -> Result<Vec<[u8; 32]>, ConfigError> {
        self.fleet
            .release_keys
            .iter()
            .map(|s| {
                data_encoding::HEXLOWER_PERMISSIVE
                    .decode(s.as_bytes())
                    .ok()
                    .and_then(|b| <[u8; 32]>::try_from(b.as_slice()).ok())
                    .ok_or_else(|| ConfigError::BadReleaseKey(s.clone()))
            })
            .collect()
    }
}

fn looks_like_url(s: &str) -> bool {
    s.split_once("://")
        .is_some_and(|(scheme, rest)| !scheme.is_empty() && !rest.is_empty())
}

/// Writes `bytes` to a temporary file next to `path`, fsyncs it, then renames it over `path`.
/// On unix `mode` sets the file permissions.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8], mode: Option<u32>) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp);
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    if let Some(m) = mode {
        std::os::unix::fs::OpenOptionsExt::mode(&mut opts, m);
    }
    #[cfg(not(unix))]
    let _ = mode;
    let result = (|| {
        let mut file = opts.open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        // Best effort: the original error is the one worth reporting.
        let _ = fs::remove_file(&tmp);
    }
    result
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

    fn parse(text: &str) -> Result<NodeConfig, ConfigError> {
        let cfg: NodeConfig = toml::from_str(text).map_err(|source| ConfigError::Parse {
            path: PathBuf::from("t"),
            source,
        })?;
        cfg.validate()?;
        Ok(cfg)
    }

    fn persona() -> String {
        PersonaId::new([7; 32]).to_string()
    }

    // verifies REQ-FLT-004
    #[test]
    fn default_config_shows_relay_and_has_fleet_off() {
        let dir = tempfile::tempdir().unwrap();
        NodeConfig::default_for("laptop").save(dir.path()).unwrap();
        let text = fs::read_to_string(NodeConfig::path(dir.path())).unwrap();
        assert!(text.contains("relay = \"default\""), "{text}");
        let back = NodeConfig::load(dir.path()).unwrap();
        assert!(!back.fleet_enabled());
        assert_eq!(back.sync.rescan_interval_s, 60);
        assert_eq!(back.sync.versions_keep, 5);
        assert!(back.network.local_discovery);
        assert_eq!(back.network.listen_port, 0);
    }

    #[test]
    fn minimal_file_gets_defaults() {
        let cfg = parse("device_name = \"a\"\n").unwrap();
        assert_eq!(cfg, NodeConfig::default_for("a"));
    }

    #[test]
    fn full_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = NodeConfig::default_for("box");
        cfg.network.relay = RelaySetting::Urls(vec!["https://relay.example.org".into()]);
        cfg.network.discovery_servers = vec!["https://disco.example.org".into()];
        cfg.network.listen_port = 4000;
        cfg.control.port = 8384;
        cfg.sync.rescan_interval_s = 5;
        cfg.fleet.operators = vec![persona()];
        cfg.fleet.release_keys = vec!["ab".repeat(32)];
        cfg.fleet.redact_paths = true;
        cfg.save(dir.path()).unwrap();
        let back = NodeConfig::load(dir.path()).unwrap();
        assert_eq!(back, cfg);
        assert!(back.fleet_enabled());
        assert_eq!(back.operator_ids().unwrap(), vec![PersonaId::new([7; 32])]);
        assert_eq!(back.release_key_bytes().unwrap(), vec![[0xab; 32]]);
    }

    #[test]
    fn relay_words() {
        assert!(
            parse("device_name=\"a\"\n[network]\nrelay=\"disabled\"\n")
                .unwrap()
                .network
                .relay
                .is_disabled()
        );
        assert!(matches!(
            parse("device_name=\"a\"\n[network]\nrelay=\"maybe\"\n"),
            Err(ConfigError::BadRelayWord(_))
        ));
        assert!(matches!(
            parse("device_name=\"a\"\n[network]\nrelay=[]\n"),
            Err(ConfigError::EmptyRelayList)
        ));
        assert!(matches!(
            parse("device_name=\"a\"\n[network]\nrelay=[\"nope\"]\n"),
            Err(ConfigError::BadRelayUrl(_))
        ));
    }

    #[test]
    fn rejects_invalid_values() {
        assert!(matches!(
            parse("device_name=\"\"\n"),
            Err(ConfigError::EmptyDeviceName)
        ));
        assert!(matches!(
            parse("device_name=\"a\"\n[sync]\nrescan_interval_s=4\n"),
            Err(ConfigError::RescanTooSmall { value: 4, .. })
        ));
        assert!(matches!(
            parse("device_name=\"a\"\n[network]\ndiscovery_servers=[\"x\"]\n"),
            Err(ConfigError::BadDiscoveryUrl(_))
        ));
        assert!(matches!(
            parse("device_name=\"a\"\n[fleet]\noperators=[\"zzz\"]\n"),
            Err(ConfigError::BadOperator { .. })
        ));
        assert!(matches!(
            parse("device_name=\"a\"\n[fleet]\nrelease_keys=[\"abcd\"]\n"),
            Err(ConfigError::BadReleaseKey(_))
        ));
    }

    #[test]
    fn rejects_unknown_fields() {
        assert!(matches!(
            parse("device_name=\"a\"\nbogus=1\n"),
            Err(ConfigError::Parse { .. })
        ));
        assert!(matches!(
            parse("device_name=\"a\"\n[fleet]\nbogus=1\n"),
            Err(ConfigError::Parse { .. })
        ));
    }

    #[test]
    fn missing_file_is_io_error() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            NodeConfig::load(dir.path()),
            Err(ConfigError::Io { .. })
        ));
    }

    #[test]
    fn save_refuses_invalid_config() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = NodeConfig::default_for("a");
        cfg.sync.rescan_interval_s = 1;
        assert!(cfg.save(dir.path()).is_err());
        assert!(!NodeConfig::path(dir.path()).exists());
    }
}
