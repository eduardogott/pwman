//! Non-secret application preferences (stored unencrypted, outside the vault).
//!
//! Only things needed *before* unlocking live here: which vault to open, the theme and the
//! generator's last-used options. Nothing in this file is sensitive.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::APP_NAME;
use crate::generator::{GeneratorOptions, PassphraseOptions};
use crate::i18n::Language;

const RECENT_LIMIT: usize = 8;

/// A file with this name next to `PwMan.exe` turns on portable mode.
pub const PORTABLE_MARKER: &str = "portable.txt";

/// The folder holding `PwMan.exe` when it runs in portable mode (from a USB stick, say):
/// everything is then kept in a `Data` folder next to it instead of the user's profile.
pub fn portable_root() -> Option<PathBuf> {
    static ROOT: OnceLock<Option<PathBuf>> = OnceLock::new();
    ROOT.get_or_init(|| {
        let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
        dir.join(PORTABLE_MARKER).is_file().then_some(dir)
    })
    .clone()
}

/// Folder for the vault, backups and preferences: `%APPDATA%\PwMan` on Windows, or the
/// `Data` folder next to `PwMan.exe` in portable mode. `PWMAN_HOME` overrides both (tests).
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("PWMAN_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(dir);
    }
    if let Some(root) = portable_root() {
        return root.join("Data");
    }
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    if cfg!(any(windows, target_os = "macos")) { base.join(APP_NAME) } else { base.join(APP_NAME.to_lowercase()) }
}

pub fn default_vault_path() -> PathBuf {
    data_dir().join("vault.pwm")
}

pub fn config_path() -> PathBuf {
    data_dir().join("settings.json")
}

/// How a path is written in the settings. In portable mode, paths inside the portable folder
/// are kept relative to it, so they still work when the stick gets another drive letter.
pub fn store_path(path: &Path) -> String {
    store_path_in(portable_root().as_deref(), path)
}

/// The path a stored settings value refers to (see [`store_path`]).
pub fn resolve_path(stored: &str) -> PathBuf {
    resolve_path_in(portable_root().as_deref(), stored)
}

fn store_path_in(root: Option<&Path>, path: &Path) -> String {
    root.and_then(|r| path.strip_prefix(r).ok()).unwrap_or(path).to_string_lossy().into_owned()
}

fn resolve_path_in(root: Option<&Path>, stored: &str) -> PathBuf {
    let path = PathBuf::from(stored);
    match root {
        Some(root) if path.is_relative() => root.join(path),
        _ => path,
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub vault_path: String,
    pub recent_vaults: Vec<String>,
    /// system | light | dark
    pub theme: String,
    /// system | en | pt-BR
    pub language: String,
    pub generator: GeneratorOptions,
    pub passphrase: PassphraseOptions,
    /// password | passphrase
    pub generator_mode: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            vault_path: String::new(),
            recent_vaults: Vec::new(),
            theme: "system".into(),
            language: "system".into(),
            generator: GeneratorOptions::default(),
            passphrase: PassphraseOptions::default(),
            generator_mode: "password".into(),
            extra: Map::new(),
        }
    }
}

impl AppConfig {
    /// The interface language: the setting, or for "system" the given system locale.
    pub fn effective_language(&self, system_locale: &str) -> Language {
        Language::from_code(&self.language).unwrap_or_else(|| Language::from_locale(system_locale))
    }

    pub fn effective_vault_path(&self) -> PathBuf {
        if self.vault_path.is_empty() { default_vault_path() } else { resolve_path(&self.vault_path) }
    }

    /// Recently opened vaults, most recent first.
    pub fn recent_paths(&self) -> Vec<PathBuf> {
        self.recent_vaults.iter().map(|p| resolve_path(p)).collect()
    }

    pub fn forget_vault(&mut self, path: &Path) {
        let path = store_path(path);
        self.recent_vaults.retain(|p| *p != path);
    }

    pub fn remember_vault(&mut self, path: &Path) {
        let path = store_path(path);
        self.recent_vaults.retain(|p| *p != path);
        self.recent_vaults.insert(0, path.clone());
        self.recent_vaults.truncate(RECENT_LIMIT);
        self.vault_path = path;
    }

    pub fn load_from(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|raw| serde_json::from_slice::<AppConfig>(&raw).ok())
            .map(|mut c| {
                c.language = Language::from_code(&c.language).map_or("system", Language::code).into();
                if !["system", "light", "dark"].contains(&c.theme.as_str()) {
                    c.theme = "system".into();
                }
                c
            })
            .unwrap_or_default()
    }

    pub fn load() -> Self {
        Self::load_from(&config_path())
    }

    /// Best effort: preferences are not worth an error dialog.
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)?;
        std::fs::rename(&tmp, path)
    }

    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&config_path())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_recent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        assert_eq!(AppConfig::load_from(&path), AppConfig::default());
        let mut cfg = AppConfig::default();
        for i in 0..10 {
            cfg.remember_vault(Path::new(&format!("v{i}.pwm")));
        }
        cfg.remember_vault(Path::new("v3.pwm"));
        assert_eq!(cfg.recent_vaults.len(), RECENT_LIMIT);
        assert_eq!(cfg.recent_vaults[0], "v3.pwm");
        assert_eq!(cfg.recent_vaults.iter().filter(|p| *p == "v3.pwm").count(), 1);
        cfg.generator.length = 32;
        cfg.extra.insert("future".into(), Value::Bool(true));
        cfg.save_to(&path).unwrap();
        assert_eq!(AppConfig::load_from(&path), cfg);
        std::fs::write(&path, "{not json").unwrap();
        assert_eq!(AppConfig::load_from(&path), AppConfig::default());
        cfg.forget_vault(Path::new("v3.pwm"));
        assert!(!cfg.recent_vaults.contains(&"v3.pwm".to_string()));
    }

    #[test]
    fn portable_paths_are_relative() {
        let root = Path::new("/media/stick/PwMan");
        let inside = root.join("Data").join("vault.pwm");
        let stored = store_path_in(Some(root), &inside);
        assert_eq!(Path::new(&stored), Path::new("Data").join("vault.pwm"));
        // Another drive letter (mount point) next time: still found.
        let moved = Path::new("/media/other/PwMan");
        assert_eq!(resolve_path_in(Some(moved), &stored), moved.join("Data").join("vault.pwm"));
        // Paths outside the portable folder, and everything when not portable, stay as they are.
        assert_eq!(store_path_in(Some(root), Path::new("/home/alex/vault.pwm")), "/home/alex/vault.pwm");
        assert_eq!(resolve_path_in(None, "/home/alex/vault.pwm"), Path::new("/home/alex/vault.pwm"));
        assert_eq!(store_path_in(None, &inside), inside.to_string_lossy());
    }
}
