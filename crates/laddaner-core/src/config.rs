use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeedPreset {
    Quiet,
    Balanced,
    #[default]
    Max,
}

impl SpeedPreset {
    pub fn limit_bytes_per_sec(self) -> Option<u64> {
        match self {
            Self::Quiet => Some(2 * 1024 * 1024),
            Self::Balanced => Some(10 * 1024 * 1024),
            Self::Max => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Quiet => "Quiet",
            Self::Balanced => "Balanced",
            Self::Max => "Max",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProtectionConfig {
    pub download_only: bool,
    pub wire_allowlist: bool,
    pub disable_dht: bool,
    pub disable_pex: bool,
    pub disable_utp: bool,
    pub disable_upnp: bool,
    pub disable_lpd: bool,
    pub disable_incoming_port: bool,
    pub strip_handshake_reserved: bool,
    pub randomize_peer_id: bool,
    pub public_peers_only: bool,
    pub http_only_metadata: bool,
    pub allow_readonly_ut_metadata: bool,
    pub max_peers_per_torrent: usize,
}

impl Default for ProtectionConfig {
    fn default() -> Self {
        Self::maximum()
    }
}

impl ProtectionConfig {
    pub fn maximum() -> Self {
        Self {
            download_only: true,
            wire_allowlist: true,
            disable_dht: true,
            disable_pex: true,
            disable_utp: true,
            disable_upnp: true,
            disable_lpd: true,
            disable_incoming_port: true,
            strip_handshake_reserved: true,
            randomize_peer_id: true,
            public_peers_only: true,
            http_only_metadata: true,
            allow_readonly_ut_metadata: false,
            max_peers_per_torrent: 32,
        }
    }

    pub fn set_download_only(&mut self, enabled: bool) {
        self.download_only = enabled;
        if enabled {
            self.wire_allowlist = true;
            self.disable_dht = true;
            self.disable_pex = true;
            self.disable_utp = true;
            self.disable_upnp = true;
            self.disable_lpd = true;
            self.disable_incoming_port = true;
            self.strip_handshake_reserved = true;
            self.randomize_peer_id = true;
            self.public_peers_only = true;
        }
    }

    pub fn active_guard_count(&self) -> usize {
        [
            self.download_only,
            self.wire_allowlist,
            self.disable_dht,
            self.disable_pex,
            self.disable_utp,
            self.disable_upnp,
            self.disable_lpd,
            self.disable_incoming_port,
            self.strip_handshake_reserved,
            self.randomize_peer_id,
            self.public_peers_only,
            self.http_only_metadata,
        ]
        .into_iter()
        .filter(|&v| v)
        .count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    RuTracker,
    NnmClub,
    Torznab,
}

impl SourceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::RuTracker => "RuTracker",
            Self::NnmClub => "NNM-Club",
            Self::Torznab => "Torznab",
        }
    }

    pub fn default_url(self) -> &'static str {
        match self {
            Self::RuTracker => "https://rutracker.org",
            Self::NnmClub => "https://nnmclub.to",
            Self::Torznab => "http://127.0.0.1:9696/1/api",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceConfig {
    pub id: String,
    pub name: String,
    pub kind: SourceKind,
    pub base_url: String,
    pub enabled: bool,
    #[serde(default)]
    pub cookie: String,
    #[serde(default)]
    pub user_agent: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub proxy_url: String,
}

impl SourceConfig {
    pub fn requires_auth(&self) -> bool {
        matches!(self.kind, SourceKind::RuTracker)
    }

    pub fn has_auth(&self) -> bool {
        match self.kind {
            SourceKind::RuTracker => !self.cookie.trim().is_empty(),
            SourceKind::NnmClub => true,
            SourceKind::Torznab => !self.api_key.trim().is_empty(),
        }
    }

    pub fn default_sources() -> Vec<Self> {
        vec![
            Self {
                id: "rutracker".to_string(),
                name: "RuTracker".to_string(),
                kind: SourceKind::RuTracker,
                base_url: SourceKind::RuTracker.default_url().to_string(),
                enabled: false,
                cookie: String::new(),
                user_agent: String::new(),
                api_key: String::new(),
                proxy_url: String::new(),
            },
            Self {
                id: "nnmclub".to_string(),
                name: "NNM-Club".to_string(),
                kind: SourceKind::NnmClub,
                base_url: SourceKind::NnmClub.default_url().to_string(),
                enabled: true,
                cookie: String::new(),
                user_agent: String::new(),
                api_key: String::new(),
                proxy_url: String::new(),
            },
            Self {
                id: "prowlarr".to_string(),
                name: "Prowlarr / Jackett".to_string(),
                kind: SourceKind::Torznab,
                base_url: SourceKind::Torznab.default_url().to_string(),
                enabled: false,
                cookie: String::new(),
                user_agent: String::new(),
                api_key: String::new(),
                proxy_url: String::new(),
            },
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub download_dir: PathBuf,
    pub speed_preset: SpeedPreset,
    pub sequential_default: bool,
    pub auto_uncheck_junk: bool,
    pub protection: ProtectionConfig,
    pub sources: Vec<SourceConfig>,
}

impl Default for Config {
    fn default() -> Self {
        let download_dir = dirs::download_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Laddaner");
        Self {
            download_dir,
            speed_preset: SpeedPreset::Max,
            sequential_default: true,
            auto_uncheck_junk: true,
            protection: ProtectionConfig::maximum(),
            sources: SourceConfig::default_sources(),
        }
    }
}

impl Config {
    pub fn default_path() -> PathBuf {
        if let Ok(custom) = std::env::var("LADDANER_CONFIG")
            && !custom.trim().is_empty()
        {
            return PathBuf::from(custom);
        }
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("laddaner")
            .join("config.toml")
    }

    pub fn data_dir() -> PathBuf {
        if let Ok(custom) = std::env::var("LADDANER_DATA_DIR")
            && !custom.trim().is_empty()
        {
            return PathBuf::from(custom);
        }
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("laddaner")
    }

    pub fn log_file_path() -> PathBuf {
        Self::data_dir().join("laddaner.log")
    }

    pub fn load_or_create(path: &Path) -> Result<Self> {
        if path.exists() {
            let text = fs::read_to_string(path)
                .with_context(|| format!("failed reading config at {}", path.display()))?;
            let config: Self = toml::from_str(&text)
                .with_context(|| format!("failed parsing config at {}", path.display()))?;
            return Ok(config);
        }
        let config = Self::default();
        config.save(path)?;
        Ok(config)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed creating config dir {}", parent.display()))?;
        }
        let serialized = toml::to_string_pretty(self).context("failed serializing config")?;
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, serialized)
            .with_context(|| format!("failed writing temp config {}", tmp.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
        }
        fs::rename(&tmp, path)
            .with_context(|| format!("failed committing config {}", path.display()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_defaults_to_maximum_download_only_and_roundtrips() {
        let dir = std::env::temp_dir().join(format!("laddaner-cfg-test-{}", std::process::id()));
        let path = dir.join("config.toml");
        let _ = fs::remove_dir_all(&dir);

        let mut cfg = Config::load_or_create(&path).unwrap();
        assert!(cfg.protection.download_only);
        assert!(cfg.protection.wire_allowlist);
        assert!(cfg.protection.disable_dht);
        assert!(cfg.protection.disable_pex);
        assert!(cfg.protection.strip_handshake_reserved);
        assert!(cfg.protection.randomize_peer_id);

        cfg.protection.set_download_only(false);
        cfg.save(&path).unwrap();
        let reloaded = Config::load_or_create(&path).unwrap();
        assert!(!reloaded.protection.download_only);

        let _ = fs::remove_dir_all(&dir);
    }
}
