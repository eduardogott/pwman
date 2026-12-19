//! Application state shared by all commands, plus locking and auto-lock.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use pwman_core::config::AppConfig;
use pwman_core::models::Entry;
use pwman_core::{Vault, strength, tr, trn};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use zeroize::Zeroizing;

use crate::clipboard::ClipboardManager;

pub struct PendingImport {
    pub path: PathBuf,
    pub entries: Vec<Entry>,
}

#[derive(Default)]
pub struct Inner {
    pub config: AppConfig,
    pub vault: Option<Vault>,
    /// Opened with the recovery key, waiting for a new master password.
    pub pending_recovery: Option<Vault>,
    /// A freshly created recovery key, until the user has saved it.
    pub recovery_key: Option<Zeroizing<String>>,
    pub pending_import: Option<PendingImport>,
    /// Another vault, unlocked to be merged into this one (dropping it wipes it).
    pub pending_merge: Option<Vault>,
}

impl Inner {
    pub fn vault(&self) -> Result<&Vault, String> {
        self.vault.as_ref().ok_or_else(|| tr!("The vault is locked."))
    }

    pub fn vault_mut(&mut self) -> Result<&mut Vault, String> {
        self.vault.as_mut().ok_or_else(|| tr!("The vault is locked."))
    }

    pub fn save_config(&self) {
        let _ = self.config.save(); // preferences are best effort
    }
}

pub struct AppState {
    inner: Mutex<Inner>,
    pub clipboard: ClipboardManager,
    last_activity: Mutex<Instant>,
    pub self_test: Option<std::sync::Arc<crate::selftest::SelfTest>>,
}

impl AppState {
    pub fn new(config: AppConfig, self_test: Option<std::sync::Arc<crate::selftest::SelfTest>>) -> Self {
        Self {
            inner: Mutex::new(Inner { config, ..Default::default() }),
            clipboard: ClipboardManager::default(),
            last_activity: Mutex::new(Instant::now()),
            self_test,
        }
    }

    pub fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn touch(&self) {
        *self.last_activity.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
    }

    fn idle_for(&self) -> Duration {
        self.last_activity.lock().unwrap_or_else(|e| e.into_inner()).elapsed()
    }
}

#[derive(Clone, Serialize)]
pub struct LockedEvent {
    pub reason: Option<String>,
}

/// Forget the key and all decrypted data, clear our clipboard content and tell the UI.
pub fn lock_vault(app: &AppHandle, reason: Option<&str>) {
    let state = app.state::<AppState>();
    let was_unlocked = {
        let mut inner = state.lock();
        let had = inner.vault.is_some() || inner.pending_recovery.is_some();
        inner.vault = None; // dropping a Vault wipes its entries
        inner.pending_recovery = None;
        inner.recovery_key = None;
        inner.pending_import = None;
        inner.pending_merge = None;
        had
    };
    strength::clear_cache();
    state.clipboard.clear_if_ours();
    update_title(app, None);
    if was_unlocked {
        let _ = app.emit("locked", LockedEvent { reason: reason.map(str::to_string) });
    }
}

pub fn update_title(app: &AppHandle, vault_name: Option<&str>) {
    if let Some(window) = app.get_webview_window("main") {
        let title = match vault_name {
            Some(name) => format!("{name} - {}", pwman_core::APP_NAME),
            None => pwman_core::APP_NAME.to_string(),
        };
        let _ = window.set_title(&title);
    }
}

/// Apply per-vault window settings (screenshot protection).
pub fn apply_window_settings(app: &AppHandle) {
    let protect = app.state::<AppState>().lock().vault.as_ref().is_some_and(|v| v.settings.screen_capture_protection);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_content_protected(protect);
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn on_system_lock(app: &AppHandle) {
    let lock = app.state::<AppState>().lock().vault.as_ref().is_some_and(|v| v.settings.lock_on_system_lock);
    if lock {
        lock_vault(app, Some(&tr!("Locked because the computer was locked.")));
    }
}

pub fn on_minimized(app: &AppHandle) {
    let lock = app.state::<AppState>().lock().vault.as_ref().is_some_and(|v| v.settings.lock_on_minimize);
    if lock {
        lock_vault(app, Some(&tr!("Locked because the window was minimized.")));
    }
}

/// Background thread: lock after the configured period without user activity.
pub fn start_auto_lock(app: AppHandle) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let state = app.state::<AppState>();
            let minutes = state.lock().vault.as_ref().map(|v| v.settings.auto_lock_minutes).unwrap_or(0);
            if minutes > 0 && state.idle_for() >= Duration::from_secs(u64::from(minutes) * 60) {
                let reason = trn!(
                    "Locked after {n} minute without activity.",
                    "Locked after {n} minutes without activity.",
                    minutes
                );
                lock_vault(&app, Some(&reason));
            }
        }
    });
}
