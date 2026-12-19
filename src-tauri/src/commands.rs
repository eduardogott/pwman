//! Commands invoked by the web UI.
//!
//! All commands run off the UI thread (`async`), so slow work (Argon2, file dialogs)
//! never freezes the window.

use std::path::{Path, PathBuf};
use std::time::Duration;

use pwman_core::config;
use pwman_core::crypto::KdfParams;
use pwman_core::generator::{self, GeneratorOptions, PassphraseOptions};
use pwman_core::i18n::{self, Language, tr};
use pwman_core::merge::MergeSummary;
use pwman_core::models::{CustomField, Entry, format_iso, normalize_template, now_iso};
use pwman_core::strength::{self, Context, StrengthReport};
use pwman_core::vault::FILE_SUFFIX;
use pwman_core::{Vault, VaultError, csv_io, templates, totp, tr, trn};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder};
use zeroize::Zeroizing;

use crate::dto::{
    self, EntryDetail, EntryEdit, HistoryItem, ImportPreview, ReportView, SecretRef, TotpCode, TotpPreview, VaultView,
};
use crate::state::{self, AppState, Inner, PendingImport};
use crate::{platform, qr};

pub const MIN_MASTER_LENGTH: usize = 8;
pub const MIN_MASTER_QUALITY: u32 = 40;

// --------------------------------------------------------------------------- errors

#[derive(Debug, Serialize)]
pub struct CmdError {
    /// `wrong_secret` for an incorrect password / recovery key, else `error`.
    pub code: &'static str,
    pub message: String,
}

impl From<String> for CmdError {
    fn from(message: String) -> Self {
        Self { code: "error", message }
    }
}

impl From<&str> for CmdError {
    fn from(message: &str) -> Self {
        Self { code: "error", message: message.into() }
    }
}

impl From<VaultError> for CmdError {
    fn from(e: VaultError) -> Self {
        Self { code: if e.is_wrong_secret() { "wrong_secret" } else { "error" }, message: e.to_string() }
    }
}

pub type CmdResult<T> = Result<T, CmdError>;

fn save_failed(e: VaultError) -> CmdError {
    CmdError::from(tr!(
        "Your changes could not be saved to disk: {error}\n\nThey are kept in memory - fix the problem and make \
         another change to retry, or save a backup copy from the File menu.",
        error = e
    ))
}

fn save(vault: &mut Vault) -> CmdResult<()> {
    vault.save().map_err(save_failed)
}

// --------------------------------------------------------------------------- helpers

fn file_dialog(app: &AppHandle) -> FileDialogBuilder<tauri::Wry> {
    let mut builder = app.dialog().file();
    if let Some(window) = app.get_webview_window("main") {
        builder = builder.set_parent(&window);
    }
    builder
}

fn home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(config::data_dir)
}

fn picked(path: Option<tauri_plugin_dialog::FilePath>) -> Option<PathBuf> {
    path.and_then(|p| p.into_path().ok())
}

/// Make sure a saved file has the expected extension.
fn with_extension(path: PathBuf, ext: &str) -> PathBuf {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) { path } else { path.with_extension(ext) }
}

fn clear_seconds(inner: &Inner) -> u32 {
    inner.vault.as_ref().map_or(30, |v| v.settings.clipboard_clear_seconds)
}

fn copy_message(what: &str, secret: bool, seconds: u32) -> String {
    if secret && seconds > 0 {
        tr!("{what} copied - clipboard clears in {seconds} s", what = what, seconds = seconds)
    } else {
        tr!("{what} copied", what = what)
    }
}

pub fn master_password_problem(password: &str) -> Option<String> {
    if password.chars().count() < MIN_MASTER_LENGTH {
        return Some(tr!("The master password must have at least {n} characters.", n = MIN_MASTER_LENGTH));
    }
    if strength::evaluate_password(password).quality < MIN_MASTER_QUALITY {
        return Some(tr!("This master password is too easy to guess. Make it longer or less predictable."));
    }
    None
}

fn finish_unlock(app: &AppHandle, vault: Vault) -> VaultView {
    let state = app.state::<AppState>();
    let view = dto::vault_view(&vault);
    {
        let mut inner = state.lock();
        inner.config.remember_vault(vault.path());
        inner.save_config();
        inner.vault = Some(vault);
    }
    state.touch();
    state::update_title(app, Some(&view.name));
    state::apply_window_settings(app);
    view
}

fn with_vault<T>(state: &AppState, f: impl FnOnce(&mut Vault) -> CmdResult<T>) -> CmdResult<T> {
    let mut inner = state.lock();
    let vault = inner.vault_mut()?;
    f(vault)
}

/// Run a change, save, and return the refreshed view.
fn mutate(state: &AppState, f: impl FnOnce(&mut Vault) -> CmdResult<()>) -> CmdResult<VaultView> {
    with_vault(state, |vault| {
        f(vault)?;
        save(vault)?;
        Ok(dto::vault_view(vault))
    })
}

fn entry<'a>(vault: &'a Vault, id: &str) -> CmdResult<&'a Entry> {
    vault.get(id).ok_or_else(|| CmdError::from(tr!("That entry no longer exists.")))
}

// --------------------------------------------------------------------------- app

#[derive(Serialize)]
pub struct RecentVault {
    pub path: String,
    pub name: String,
    pub exists: bool,
}

#[derive(Serialize)]
pub struct GeneratorSettings {
    pub mode: String,
    pub password: GeneratorOptions,
    pub passphrase: PassphraseOptions,
}

#[derive(Serialize)]
pub struct AppInfo {
    pub version: &'static str,
    pub platform: &'static str,
    pub vault_path: String,
    pub vault_name: String,
    pub vault_exists: bool,
    pub recent: Vec<RecentVault>,
    pub theme: String,
    /// The interface language in use: `en` or `pt-BR`.
    pub language: &'static str,
    /// The setting: `system`, `en` or `pt-BR`.
    pub language_setting: String,
    pub unlocked: bool,
    pub data_dir: String,
    /// Running from a folder with `portable.txt` next to `PwMan.exe`.
    pub portable: bool,
    pub self_test: bool,
    pub generator: GeneratorSettings,
    pub templates: &'static [templates::Template],
}

fn stem(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

fn app_info_from(state: &AppState) -> AppInfo {
    let inner = state.lock();
    let path = inner.config.effective_vault_path();
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        platform: if cfg!(windows) {
            "windows"
        } else if cfg!(target_os = "macos") {
            "macos"
        } else {
            "linux"
        },
        vault_name: stem(&path),
        vault_exists: path.is_file(),
        vault_path: path.to_string_lossy().into_owned(),
        recent: inner
            .config
            .recent_paths()
            .iter()
            .map(|p| RecentVault { path: p.to_string_lossy().into_owned(), name: stem(p), exists: p.is_file() })
            .collect(),
        theme: inner.config.theme.clone(),
        language: i18n::language().code(),
        language_setting: inner.config.language.clone(),
        unlocked: inner.vault.is_some(),
        data_dir: config::data_dir().to_string_lossy().into_owned(),
        portable: config::portable_root().is_some(),
        self_test: state.self_test.is_some(),
        generator: GeneratorSettings {
            mode: inner.config.generator_mode.clone(),
            password: inner.config.generator.clone(),
            passphrase: inner.config.passphrase.clone(),
        },
        templates: templates::TEMPLATES,
    }
}

#[tauri::command(async)]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    app_info_from(&state)
}

/// The UI has rendered: show the window (it starts hidden to avoid a white flash).
#[tauri::command(async)]
pub fn app_ready(app: AppHandle) {
    crate::show_main_window(&app);
}

#[tauri::command(async)]
pub fn set_theme(state: State<'_, AppState>, theme: String) -> CmdResult<()> {
    if !["system", "light", "dark"].contains(&theme.as_str()) {
        return Err(tr!("Unknown theme.").into());
    }
    let mut inner = state.lock();
    inner.config.theme = theme;
    inner.save_config();
    Ok(())
}

/// Use the configured language (or the system's) for messages from the backend.
pub fn apply_language(config: &config::AppConfig) {
    i18n::set_language(config.effective_language(&platform::system_locale()));
}

#[tauri::command(async)]
pub fn set_language(state: State<'_, AppState>, setting: String) -> CmdResult<AppInfo> {
    let setting = match Language::from_code(&setting) {
        Some(lang) => lang.code().to_string(),
        None if setting == "system" => setting,
        None => return Err(tr!("Unknown language.").into()),
    };
    {
        let mut inner = state.lock();
        inner.config.language = setting;
        inner.save_config();
        apply_language(&inner.config);
    }
    Ok(app_info_from(&state))
}

/// Keyboard/mouse activity in the UI (resets the auto-lock timer).
#[tauri::command(async)]
pub fn activity(state: State<'_, AppState>) {
    state.touch();
}

#[tauri::command(async)]
pub fn lock(app: AppHandle) {
    state::lock_vault(&app, None);
}

#[tauri::command(async)]
pub fn quit(app: AppHandle) {
    state::lock_vault(&app, None);
    app.exit(0);
}

// --------------------------------------------------------------------------- vault files

fn suggest_new_path() -> PathBuf {
    let base = config::data_dir();
    let mut candidate = base.join(format!("vault.{FILE_SUFFIX}"));
    let mut n = 2;
    while candidate.exists() {
        candidate = base.join(format!("vault-{n}.{FILE_SUFFIX}"));
        n += 1;
    }
    candidate
}

#[tauri::command(async)]
pub fn suggest_vault_path() -> String {
    suggest_new_path().to_string_lossy().into_owned()
}

#[tauri::command(async)]
pub fn pick_new_vault_path(app: AppHandle, current: String) -> Option<String> {
    let current = PathBuf::from(current);
    let mut dialog = file_dialog(&app).set_title(tr!("Vault location")).add_filter(tr!("PwMan vault"), &[FILE_SUFFIX]);
    if let Some(dir) = current.parent().filter(|d| d.is_dir()) {
        dialog = dialog.set_directory(dir);
    }
    if let Some(name) = current.file_name() {
        dialog = dialog.set_file_name(name.to_string_lossy());
    }
    picked(dialog.blocking_save_file()).map(|p| with_extension(p, FILE_SUFFIX).to_string_lossy().into_owned())
}

fn switch_vault(app: &AppHandle, path: PathBuf) -> AppInfo {
    state::lock_vault(app, None);
    let state = app.state::<AppState>();
    {
        let mut inner = state.lock();
        inner.config.remember_vault(&path);
        inner.save_config();
    }
    app_info_from(&state)
}

#[tauri::command(async)]
pub fn pick_vault_file(app: AppHandle) -> Option<AppInfo> {
    let start = app.state::<AppState>().lock().config.effective_vault_path();
    let mut dialog = file_dialog(&app)
        .set_title(tr!("Open vault"))
        .add_filter(tr!("PwMan vault"), &[FILE_SUFFIX])
        .add_filter(tr!("All files"), &["*"]);
    if let Some(dir) = start.parent().filter(|d| d.is_dir()) {
        dialog = dialog.set_directory(dir);
    }
    picked(dialog.blocking_pick_file()).map(|path| switch_vault(&app, path))
}

#[tauri::command(async)]
pub fn select_vault(app: AppHandle, path: String) -> AppInfo {
    switch_vault(&app, PathBuf::from(path))
}

#[tauri::command(async)]
pub fn forget_recent_vault(state: State<'_, AppState>, path: String) -> AppInfo {
    {
        let mut inner = state.lock();
        inner.config.forget_vault(Path::new(&path));
        inner.save_config();
    }
    app_info_from(&state)
}

/// Create a vault and unlock it. Returns the recovery key (also kept for copy/save).
#[tauri::command(async)]
pub fn create_vault(app: AppHandle, path: String, password: String) -> CmdResult<String> {
    let password = Zeroizing::new(password);
    if let Some(problem) = master_password_problem(&password) {
        return Err(problem.into());
    }
    let path = with_extension(PathBuf::from(path.trim()), FILE_SUFFIX);
    if path.as_os_str().is_empty() {
        return Err(tr!("Choose where to save the vault.").into());
    }
    if path.exists() {
        return Err(tr!("A file already exists there. Choose another location or open that vault instead.").into());
    }
    state::lock_vault(&app, None);
    let (vault, recovery_key) = Vault::create(&path, &password, &KdfParams::default())?;
    let key = recovery_key.to_string();
    app.state::<AppState>().lock().recovery_key = Some(recovery_key);
    finish_unlock(&app, vault);
    Ok(key)
}

#[tauri::command(async)]
pub fn unlock(app: AppHandle, password: String) -> CmdResult<VaultView> {
    let password = Zeroizing::new(password);
    let path = app.state::<AppState>().lock().config.effective_vault_path();
    let vault = Vault::unlock(&path, &password)?;
    Ok(finish_unlock(&app, vault))
}

#[tauri::command(async)]
pub fn recover_begin(state: State<'_, AppState>, key: String) -> CmdResult<()> {
    let key = Zeroizing::new(key);
    let path = state.lock().config.effective_vault_path();
    let vault = Vault::unlock_with_recovery_key(&path, &key)?;
    state.lock().pending_recovery = Some(vault);
    Ok(())
}

#[tauri::command(async)]
pub fn recover_finish(app: AppHandle, new_password: String) -> CmdResult<VaultView> {
    let password = Zeroizing::new(new_password);
    if let Some(problem) = master_password_problem(&password) {
        return Err(problem.into());
    }
    let state = app.state::<AppState>();
    let mut vault = state.lock().pending_recovery.take().ok_or_else(|| tr!("Enter your recovery key first."))?;
    if let Err(e) = vault.change_master_password(&password) {
        state.lock().pending_recovery = Some(vault);
        return Err(CmdError::from(tr!("Could not save the new password: {error}", error = e)));
    }
    Ok(finish_unlock(&app, vault))
}

#[tauri::command(async)]
pub fn recover_cancel(state: State<'_, AppState>) {
    state.lock().pending_recovery = None;
}

fn recovery_file_text(vault: &str, date: &str, key: &str) -> String {
    tr!(
        "PwMan recovery key
==================

Vault: {vault}
Created: {date}

Recovery key:

    {key}

What is this?
  If you ever forget your master password, open PwMan, click
  “Forgot master password?” and enter this key to set a new password.

Keep it safe:
  * Print it or store it offline (e.g. a USB stick in a drawer).
  * Do NOT keep it in the same place as your vault file.
  * Anyone who has both this key and your vault file can open your vault.
",
        vault = vault,
        date = date,
        key = key
    )
}

#[tauri::command(async)]
pub fn recovery_key_copy(state: State<'_, AppState>) -> CmdResult<String> {
    let inner = state.lock();
    let key = inner.recovery_key.as_ref().ok_or_else(|| tr!("There is no recovery key to copy."))?;
    state.clipboard.copy(key, true, Duration::from_secs(120))?;
    Ok(tr!("Recovery key copied - paste it somewhere safe. The clipboard clears in 2 minutes."))
}

#[tauri::command(async)]
pub fn recovery_key_save(app: AppHandle) -> CmdResult<Option<String>> {
    let state = app.state::<AppState>();
    let vault_path = state.lock().config.effective_vault_path();
    let Some(path) = picked(
        file_dialog(&app)
            .set_title(tr!("Save recovery key"))
            .set_directory(home_dir())
            .set_file_name(tr!("PwMan recovery key.txt"))
            .add_filter(tr!("Text files"), &["txt"])
            .blocking_save_file(),
    ) else {
        return Ok(None);
    };
    let path = with_extension(path, "txt");
    let text = {
        let inner = state.lock();
        let key = inner.recovery_key.as_ref().ok_or_else(|| tr!("There is no recovery key to save."))?;
        let date = now_iso().replace('T', " ").replace('Z', " UTC");
        Zeroizing::new(recovery_file_text(&vault_path.to_string_lossy(), &date, key).replace('\n', "\r\n"))
    };
    std::fs::write(&path, text.as_bytes()).map_err(|e| tr!("Could not save: {error}", error = e))?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

#[tauri::command(async)]
pub fn recovery_key_done(state: State<'_, AppState>) {
    state.lock().recovery_key = None;
}

#[tauri::command(async)]
pub fn change_master_password(state: State<'_, AppState>, current: String, new_password: String) -> CmdResult<()> {
    let (current, new_password) = (Zeroizing::new(current), Zeroizing::new(new_password));
    if let Some(problem) = master_password_problem(&new_password) {
        return Err(problem.into());
    }
    with_vault(&state, |vault| {
        if !vault.verify_master_password(&current) {
            return Err(CmdError {
                code: "wrong_secret",
                message: tr!("Your current master password is not correct."),
            });
        }
        vault
            .change_master_password(&new_password)
            .map_err(|e| CmdError::from(tr!("Could not change the password: {error}", error = e)))
    })
}

#[tauri::command(async)]
pub fn new_recovery_key(state: State<'_, AppState>, password: String) -> CmdResult<String> {
    let password = Zeroizing::new(password);
    let key = with_vault(&state, |vault| {
        if !vault.verify_master_password(&password) {
            return Err(CmdError { code: "wrong_secret", message: tr!("Incorrect master password.") });
        }
        vault
            .regenerate_recovery_key()
            .map_err(|e| CmdError::from(tr!("Could not create a new recovery key: {error}", error = e)))
    })?;
    let text = key.to_string();
    state.lock().recovery_key = Some(key);
    Ok(text)
}

// --------------------------------------------------------------------------- entries

#[tauri::command(async)]
pub fn vault_state(state: State<'_, AppState>) -> CmdResult<VaultView> {
    with_vault(&state, |vault| Ok(dto::vault_view(vault)))
}

#[tauri::command(async)]
pub fn entry_detail(state: State<'_, AppState>, id: String) -> CmdResult<EntryDetail> {
    with_vault(&state, |vault| Ok(dto::entry_detail(vault, entry(vault, &id)?)))
}

fn secret_value(e: &Entry, what: SecretRef) -> CmdResult<(Zeroizing<String>, String, bool)> {
    let missing = || CmdError::from(tr!("That value no longer exists."));
    Ok(match what {
        SecretRef::Username => (Zeroizing::new(e.username.clone()), tr!("Username"), true),
        SecretRef::Password => (Zeroizing::new(e.password.clone()), tr!("Password"), true),
        SecretRef::Url => (Zeroizing::new(e.url.clone()), tr!("Website address"), false),
        SecretRef::Totp => {
            let cfg = e.totp.as_ref().ok_or_else(missing)?;
            (Zeroizing::new(totp::generate(cfg)?), tr!("2FA code"), true)
        }
        SecretRef::Field { index } => {
            let f = e.fields.get(index).ok_or_else(missing)?;
            // Template field names are stored in English: show them in the interface language.
            let name = if f.name.is_empty() { tr!("Field") } else { tr(&f.name) };
            (Zeroizing::new(f.value.clone()), name, true)
        }
        SecretRef::History { index } => {
            let h = e.password_history.get(index).ok_or_else(missing)?;
            (Zeroizing::new(h.password.clone()), tr!("Old password"), true)
        }
    })
}

#[tauri::command(async)]
pub fn reveal(state: State<'_, AppState>, id: String, what: SecretRef) -> CmdResult<String> {
    state.touch();
    with_vault(&state, |vault| Ok(secret_value(entry(vault, &id)?, what)?.0.to_string()))
}

#[tauri::command(async)]
pub fn copy_secret(state: State<'_, AppState>, id: String, what: SecretRef) -> CmdResult<String> {
    state.touch();
    let inner = state.lock();
    let vault = inner.vault()?;
    let (value, label, secret) = secret_value(entry(vault, &id)?, what)?;
    if value.is_empty() {
        return Err(tr!("{label} is empty.", label = label).into());
    }
    let seconds = clear_seconds(&inner);
    state.clipboard.copy(&value, secret, Duration::from_secs(u64::from(seconds)))?;
    Ok(copy_message(&label, secret, seconds))
}

/// Copy a value the UI already has (e.g. from the generator).
#[tauri::command(async)]
pub fn copy_text(state: State<'_, AppState>, text: String, label: String) -> CmdResult<String> {
    let text = Zeroizing::new(text);
    if text.is_empty() {
        return Err(tr!("Nothing to copy.").into());
    }
    let seconds = clear_seconds(&state.lock());
    state.clipboard.copy(&text, true, Duration::from_secs(u64::from(seconds)))?;
    Ok(copy_message(&label, true, seconds))
}

#[tauri::command(async)]
pub fn totp_code(state: State<'_, AppState>, id: String) -> CmdResult<TotpCode> {
    with_vault(&state, |vault| {
        let cfg = entry(vault, &id)?.totp.as_ref().ok_or_else(|| tr!("This entry has no 2FA."))?;
        let now = totp::unix_now();
        Ok(TotpCode {
            code: totp::generate_at(cfg, now as u64)?,
            remaining: totp::seconds_remaining(cfg, now),
            period: cfg.period,
        })
    })
}

#[tauri::command(async)]
pub fn entry_for_edit(state: State<'_, AppState>, id: String) -> CmdResult<EntryEdit> {
    state.touch();
    with_vault(&state, |vault| Ok(EntryEdit::from_entry(entry(vault, &id)?)))
}

#[derive(Serialize)]
pub struct SaveResult {
    pub id: String,
    pub view: VaultView,
    /// Set when the entry is in memory but writing the file failed.
    pub save_error: Option<String>,
}

#[tauri::command(async)]
pub fn save_entry(state: State<'_, AppState>, edit: EntryEdit) -> CmdResult<SaveResult> {
    state.touch();
    let mut edit = edit;
    let title = edit.title.trim().to_string();
    if title.is_empty() {
        return Err(tr!("Please give this entry a name.").into());
    }
    let totp_text = edit.totp.trim().to_string();
    let fields: Vec<CustomField> = std::mem::take(&mut edit.fields)
        .into_iter()
        .filter(|f| !f.name.trim().is_empty() || !f.value.is_empty())
        .map(|f| CustomField {
            name: if f.name.trim().is_empty() { tr!("Field") } else { f.name.trim().to_string() },
            ..f
        })
        .collect();
    let password = Zeroizing::new(std::mem::take(&mut edit.password));
    let template = normalize_template(&edit.template);
    with_vault(&state, |vault| {
        let existing_totp = edit.id.as_deref().and_then(|id| vault.get(id)).and_then(|e| e.totp.clone());
        let totp_cfg = if totp_text.is_empty() {
            None
        } else if existing_totp.as_ref().is_some_and(|t| totp::to_otpauth_uri(t, "") == totp_text) {
            existing_totp
        } else {
            let mut configs =
                totp::parse_any(&totp_text).map_err(|e| CmdError::from(tr!("2FA: {error}", error = e)))?;
            Some(configs.remove(0))
        };
        let id = match edit.id.as_deref() {
            Some(id) => {
                let e = vault.get_mut(id).ok_or_else(|| tr!("That entry no longer exists."))?;
                e.title = title;
                e.username = edit.username.trim().to_string();
                e.set_password(&password);
                e.url = edit.url.trim().to_string();
                e.notes = edit.notes.clone();
                e.favorite = edit.favorite;
                e.folder = edit.folder.clone();
                e.tags = edit.tags.clone();
                e.fields = fields;
                e.totp = totp_cfg;
                e.template = template;
                e.normalize();
                e.touch();
                id.to_string()
            }
            None => {
                let e = Entry {
                    username: edit.username.trim().to_string(),
                    password: password.to_string(),
                    url: edit.url.trim().to_string(),
                    notes: edit.notes.clone(),
                    favorite: edit.favorite,
                    folder: edit.folder.clone(),
                    tags: edit.tags.clone(),
                    fields,
                    totp: totp_cfg,
                    template,
                    ..Entry::new(title)
                };
                let id = e.id.clone();
                vault.add(e);
                id
            }
        };
        let save_error = vault.save().err().map(|e| save_failed(e).message);
        Ok(SaveResult { id, view: dto::vault_view(vault), save_error })
    })
}

/// Entries are never deleted, only archived (and can be restored at any time).
#[tauri::command(async)]
pub fn archive_entries(state: State<'_, AppState>, ids: Vec<String>) -> CmdResult<VaultView> {
    mutate(&state, |vault| {
        for id in &ids {
            if !vault.archive(id) {
                return Err(tr!("That entry no longer exists.").into());
            }
        }
        Ok(())
    })
}

#[tauri::command(async)]
pub fn restore_entries(state: State<'_, AppState>, ids: Vec<String>) -> CmdResult<VaultView> {
    mutate(&state, |vault| {
        for id in &ids {
            if !vault.restore(id) {
                return Err(tr!("That entry no longer exists.").into());
            }
        }
        Ok(())
    })
}

/// A QR code that joins the Wi-Fi network stored in a Wi-Fi entry.
#[tauri::command(async)]
pub fn wifi_qr(state: State<'_, AppState>, id: String) -> CmdResult<qr::QrMatrix> {
    state.touch();
    with_vault(&state, |vault| {
        let e = entry(vault, &id)?;
        let field = |name: &str| -> String {
            e.fields
                .iter()
                .find(|f| f.name.eq_ignore_ascii_case(name))
                .map(|f| f.value.trim().to_string())
                .unwrap_or_default()
        };
        let ssid = Some(field("Network name")).filter(|s| !s.is_empty()).unwrap_or_else(|| e.title.trim().to_string());
        let hidden = field("Hidden network").eq_ignore_ascii_case("yes");
        let text = Zeroizing::new(qr::wifi_join_text(&ssid, &e.password, &field("Security"), hidden));
        qr::encode(&text).map_err(Into::into)
    })
}

#[tauri::command(async)]
pub fn set_favorite(state: State<'_, AppState>, id: String, favorite: bool) -> CmdResult<VaultView> {
    mutate(&state, |vault| {
        let e = vault.get_mut(&id).ok_or_else(|| tr!("That entry no longer exists."))?;
        e.favorite = favorite;
        e.touch();
        Ok(())
    })
}

#[tauri::command(async)]
pub fn move_entries(state: State<'_, AppState>, ids: Vec<String>, folder: String) -> CmdResult<VaultView> {
    mutate(&state, |vault| {
        let folder = pwman_core::models::normalize_folder(&folder);
        for id in &ids {
            if let Some(e) = vault.get_mut(id)
                && e.folder != folder
            {
                e.folder = folder.clone();
                e.touch();
            }
        }
        Ok(())
    })
}

#[tauri::command(async)]
pub fn add_folder(state: State<'_, AppState>, path: String) -> CmdResult<VaultView> {
    mutate(&state, |vault| vault.add_folder(&path).map(|_| ()).map_err(Into::into))
}

#[tauri::command(async)]
pub fn rename_folder(state: State<'_, AppState>, old: String, new: String) -> CmdResult<VaultView> {
    mutate(&state, |vault| vault.rename_folder(&old, &new).map(|_| ()).map_err(Into::into))
}

#[tauri::command(async)]
pub fn delete_folder(state: State<'_, AppState>, path: String) -> CmdResult<VaultView> {
    mutate(&state, |vault| {
        vault.delete_folder(&path);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn rename_tag(state: State<'_, AppState>, old: String, new: String) -> CmdResult<VaultView> {
    mutate(&state, |vault| vault.rename_tag(&old, &new).map_err(Into::into))
}

#[tauri::command(async)]
pub fn delete_tag(state: State<'_, AppState>, tag: String) -> CmdResult<VaultView> {
    mutate(&state, |vault| {
        vault.delete_tag(&tag);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn password_history(state: State<'_, AppState>, id: String) -> CmdResult<Vec<HistoryItem>> {
    with_vault(&state, |vault| {
        Ok(entry(vault, &id)?
            .password_history
            .iter()
            .enumerate()
            .map(|(index, h)| HistoryItem {
                index,
                changed_at: h.changed_at.clone(),
                length: h.password.chars().count(),
            })
            .collect())
    })
}

// --------------------------------------------------------------------------- passwords & 2FA

#[tauri::command(async)]
pub fn rate_password(
    state: State<'_, AppState>,
    password: String,
    entry_id: Option<String>,
    username: Option<String>,
    title: Option<String>,
) -> StrengthReport {
    let password = Zeroizing::new(password);
    let inner = state.lock();
    let (reused, max_age) = match inner.vault.as_ref() {
        Some(v) => (
            v.active_entries()
                .filter(|e| Some(&e.id) != entry_id.as_ref() && !password.is_empty() && *e.password == **password)
                .count(),
            v.settings.password_max_age_days,
        ),
        None => (0, 365),
    };
    let inputs: Vec<&str> = [username.as_deref(), title.as_deref()].into_iter().flatten().collect();
    strength::evaluate(
        &password,
        &Context { reused_count: reused, max_age_days: max_age, user_inputs: inputs, ..Default::default() },
    )
}

#[tauri::command(async)]
pub fn check_master_password(password: String) -> Option<String> {
    master_password_problem(&Zeroizing::new(password))
}

#[tauri::command(async)]
pub fn parse_totp(text: String) -> CmdResult<Vec<TotpPreview>> {
    Ok(totp::parse_any(&text)?.iter().map(dto::totp_preview).collect())
}

fn previews_from_texts(texts: Vec<String>) -> CmdResult<Vec<TotpPreview>> {
    if texts.is_empty() {
        return Err(tr!("No QR code found. Make sure the whole QR code is visible and not too small.").into());
    }
    let mut previews = Vec::new();
    for t in &texts {
        if let Ok(configs) = totp::parse_any(t) {
            previews.extend(configs.iter().map(dto::totp_preview));
        }
    }
    if previews.is_empty() {
        return Err(tr!("A QR code was found, but it is not a 2FA setup code.").into());
    }
    Ok(previews)
}

/// Read a 2FA QR code from the screen, the clipboard or an image file.
#[tauri::command(async)]
pub fn scan_qr(app: AppHandle, source: String) -> CmdResult<Option<Vec<TotpPreview>>> {
    let texts = match source.as_str() {
        "screen" => {
            // Hide PwMan from the capture so its window doesn't cover the code.
            let window = app.get_webview_window("main");
            let protected =
                app.state::<AppState>().lock().vault.as_ref().is_some_and(|v| v.settings.screen_capture_protection);
            if let Some(w) = &window {
                let _ = w.set_content_protected(true);
            }
            std::thread::sleep(Duration::from_millis(150));
            let shot = platform::capture_screen();
            if let Some(w) = &window {
                let _ = w.set_content_protected(protected);
            }
            let (w, h, pixels) = shot?;
            qr::decode_pixels(w, h, &pixels, true)
        }
        "clipboard" => {
            let state = app.state::<AppState>();
            let Some((w, h, pixels)) = state.clipboard.image()? else {
                return Err(if cfg!(windows) {
                    tr!("The clipboard has no image. Snip the QR code first (Win+Shift+S), then click this button again.")
                } else {
                    tr!("The clipboard has no image. Take a screenshot of the QR code first.")
                }
                .into());
            };
            qr::decode_pixels(w, h, &pixels, false)
        }
        "file" => {
            let Some(path) = picked(
                file_dialog(&app)
                    .set_title(tr!("Open QR code image"))
                    .add_filter(tr!("Images"), &["png", "jpg", "jpeg", "bmp", "gif", "webp"])
                    .blocking_pick_file(),
            ) else {
                return Ok(None);
            };
            qr::decode_image_file(&path)?
        }
        _ => return Err(tr!("Unknown QR source.").into()),
    };
    previews_from_texts(texts).map(Some)
}

#[derive(Deserialize)]
pub struct GenerateRequest {
    pub mode: String,
    pub password: GeneratorOptions,
    pub passphrase: PassphraseOptions,
}

#[derive(Serialize)]
pub struct Generated {
    pub value: String,
    pub entropy_bits: f64,
    pub report: StrengthReport,
}

#[tauri::command(async)]
pub fn generate(state: State<'_, AppState>, request: GenerateRequest) -> CmdResult<Generated> {
    let passphrase = request.mode == "passphrase";
    let (value, bits) = if passphrase {
        (generator::generate_passphrase(&request.passphrase)?, request.passphrase.entropy_bits())
    } else {
        (generator::generate_password(&request.password)?, request.password.entropy_bits())
    };
    {
        let mut inner = state.lock();
        inner.config.generator_mode = if passphrase { "passphrase".into() } else { "password".into() };
        inner.config.generator = request.password;
        inner.config.passphrase = request.passphrase;
        inner.save_config();
    }
    let report = strength::evaluate_password(&value);
    Ok(Generated { value, entropy_bits: bits, report })
}

#[tauri::command(async)]
pub fn generator_defaults() -> GeneratorSettings {
    GeneratorSettings {
        mode: "password".into(),
        password: GeneratorOptions::default(),
        passphrase: PassphraseOptions::default(),
    }
}

// --------------------------------------------------------------------------- report & settings

#[tauri::command(async)]
pub fn security_report(state: State<'_, AppState>) -> CmdResult<ReportView> {
    with_vault(&state, |vault| Ok(dto::report_view(vault)))
}

#[tauri::command(async)]
pub fn update_settings(app: AppHandle, settings: pwman_core::VaultSettings) -> CmdResult<VaultView> {
    let state = app.state::<AppState>();
    let view = mutate(&state, |vault| {
        let mut settings = settings;
        // Kept by PwMan itself, not edited in the settings dialog.
        settings.extra = vault.settings.extra.clone();
        settings.last_backup_copy = vault.settings.last_backup_copy.clone();
        settings.backup_reminder_snoozed_until = vault.settings.backup_reminder_snoozed_until.clone();
        settings.sanitize();
        vault.settings = settings;
        Ok(())
    })?;
    state::apply_window_settings(&app);
    Ok(view)
}

// --------------------------------------------------------------------------- import / export

fn dedup_key(e: &Entry) -> (String, String, String) {
    (e.title.to_lowercase(), e.username.to_lowercase(), e.password.clone())
}

#[tauri::command(async)]
pub fn import_pick(app: AppHandle) -> CmdResult<Option<ImportPreview>> {
    if app.state::<AppState>().lock().vault.is_none() {
        return Err(tr!("The vault is locked.").into());
    }
    let Some(path) = picked(
        file_dialog(&app)
            .set_title(tr!("Import passwords from CSV"))
            .set_directory(home_dir())
            .add_filter(tr!("CSV files"), &["csv", "txt"])
            .add_filter(tr!("All files"), &["*"])
            .blocking_pick_file(),
    ) else {
        return Ok(None);
    };
    let result = csv_io::parse_csv_file(&path)?;
    let state = app.state::<AppState>();
    let mut inner = state.lock();
    let vault = inner.vault()?;
    let mut seen: std::collections::HashSet<_> = vault.entries.iter().map(dedup_key).collect();
    let (mut new, mut duplicates) = (Vec::new(), 0);
    for e in result.entries {
        if seen.insert(dedup_key(&e)) {
            new.push(e);
        } else {
            duplicates += 1;
        }
    }
    let preview = ImportPreview {
        file_name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        path: path.to_string_lossy().into_owned(),
        new_count: new.len(),
        with_2fa: new.iter().filter(|e| e.totp.is_some()).count(),
        duplicates,
        skipped: result.skipped,
        warnings: result.warnings,
        sample: new
            .iter()
            .take(200)
            .map(|e| dto::ImportSample {
                title: e.title.clone(),
                username: e.username.clone(),
                folder: e.folder.clone(),
                has_totp: e.totp.is_some(),
            })
            .collect(),
    };
    inner.pending_import = Some(PendingImport { path, entries: new });
    Ok(Some(preview))
}

#[derive(Serialize)]
pub struct ImportDone {
    pub message: String,
    pub view: VaultView,
}

#[tauri::command(async)]
pub fn import_commit(state: State<'_, AppState>, delete_file: bool) -> CmdResult<ImportDone> {
    let mut inner = state.lock();
    let pending = inner.pending_import.take().ok_or_else(|| tr!("Nothing to import."))?;
    let vault = inner.vault_mut()?;
    let count = pending.entries.len();
    for e in pending.entries {
        vault.add(e);
    }
    save(vault)?;
    let mut message = trn!("Imported {n} entry.", "Imported {n} entries.", count);
    if delete_file {
        message.push(' ');
        match std::fs::remove_file(&pending.path) {
            Ok(()) => message.push_str(&tr!("The CSV file was deleted.")),
            Err(e) => message.push_str(&tr!("Could not delete the CSV file: {error}", error = e)),
        }
    }
    Ok(ImportDone { message, view: dto::vault_view(vault) })
}

#[tauri::command(async)]
pub fn import_cancel(state: State<'_, AppState>) {
    if let Some(mut p) = state.lock().pending_import.take() {
        for e in &mut p.entries {
            e.wipe();
        }
    }
}

#[tauri::command(async)]
pub fn verify_master_password(state: State<'_, AppState>, password: String) -> CmdResult<bool> {
    let password = Zeroizing::new(password);
    with_vault(&state, |vault| Ok(vault.verify_master_password(&password)))
}

#[tauri::command(async)]
pub fn export_csv(app: AppHandle, password: String) -> CmdResult<Option<String>> {
    let password = Zeroizing::new(password);
    let state = app.state::<AppState>();
    let ok = with_vault(&state, |vault| Ok(vault.verify_master_password(&password)))?;
    if !ok {
        return Err(CmdError { code: "wrong_secret", message: tr!("Incorrect master password.") });
    }
    let Some(path) = picked(
        file_dialog(&app)
            .set_title(tr!("Export passwords"))
            .set_directory(home_dir())
            .set_file_name("pwman-export.csv")
            .add_filter(tr!("CSV files"), &["csv"])
            .blocking_save_file(),
    ) else {
        return Ok(None);
    };
    let path = with_extension(path, "csv");
    let (text, count) =
        with_vault(&state, |vault| Ok((Zeroizing::new(csv_io::export_csv_text(&vault.entries)), vault.entries.len())))?;
    let mut bytes = Zeroizing::new(Vec::with_capacity(text.len() + 3));
    bytes.extend_from_slice(b"\xef\xbb\xbf"); // BOM so Excel reads UTF-8
    bytes.extend_from_slice(text.as_bytes());
    std::fs::write(&path, &*bytes).map_err(|e| tr!("Export failed: {error}", error = e))?;
    Ok(Some(trn!("Exported {n} entry to {file}.", "Exported {n} entries to {file}.", count, file = path.display())))
}

#[derive(Serialize)]
pub struct BackupDone {
    pub message: String,
    pub view: VaultView,
}

// --------------------------------------------------------------------------- merging another vault

#[derive(Serialize)]
pub struct MergeFile {
    pub path: String,
    pub name: String,
}

#[derive(Serialize)]
pub struct MergePreview {
    pub name: String,
    pub summary: MergeSummary,
}

#[derive(Serialize)]
pub struct MergeDone {
    pub summary: MergeSummary,
    pub view: VaultView,
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Choose the other copy of the vault (from another computer, a USB stick or a backup).
#[tauri::command(async)]
pub fn merge_pick(app: AppHandle) -> CmdResult<Option<MergeFile>> {
    let current = app.state::<AppState>().lock().vault()?.path().to_path_buf();
    let mut dialog = file_dialog(&app)
        .set_title(tr!("Merge another vault"))
        .add_filter(tr!("PwMan vault"), &[FILE_SUFFIX])
        .add_filter(tr!("All files"), &["*"]);
    if let Some(dir) = current.parent().filter(|d| d.is_dir()) {
        dialog = dialog.set_directory(dir);
    }
    let Some(path) = picked(dialog.blocking_pick_file()) else { return Ok(None) };
    if same_file(&path, &current) {
        return Err(tr!(
            "That is the vault you have open. Choose the other copy, for example the one from your other \
             computer or a USB stick."
        )
        .into());
    }
    Ok(Some(MergeFile { name: stem(&path), path: path.to_string_lossy().into_owned() }))
}

/// Unlock the other vault with its own master password or recovery key and preview the merge.
#[tauri::command(async)]
pub fn merge_unlock(app: AppHandle, path: String, secret: String, recovery: bool) -> CmdResult<MergePreview> {
    let secret = Zeroizing::new(secret);
    let path = PathBuf::from(path);
    if same_file(&path, app.state::<AppState>().lock().vault()?.path()) {
        return Err(tr!("That is the vault you have open.").into());
    }
    let other = if recovery { Vault::unlock_with_recovery_key(&path, &secret) } else { Vault::unlock(&path, &secret) }?;
    let state = app.state::<AppState>();
    let mut inner = state.lock();
    let summary = inner.vault()?.preview_merge(&other.entries, &other.folders);
    inner.pending_merge = Some(other);
    Ok(MergePreview { name: stem(&path), summary })
}

#[tauri::command(async)]
pub fn merge_apply(app: AppHandle) -> CmdResult<MergeDone> {
    let state = app.state::<AppState>();
    let mut inner = state.lock();
    let other = inner.pending_merge.take().ok_or_else(|| tr!("Nothing to merge."))?;
    let vault = inner.vault_mut()?;
    let summary = vault.merge_from(&other.entries, &other.folders);
    drop(other);
    if !summary.is_empty() {
        vault.save_with_fresh_backup().map_err(save_failed)?;
    }
    Ok(MergeDone { summary, view: dto::vault_view(vault) })
}

#[tauri::command(async)]
pub fn merge_cancel(state: State<'_, AppState>) {
    state.lock().pending_merge = None;
}

/// "Remind me later" on the backup reminder: ask again in a week.
#[tauri::command(async)]
pub fn snooze_backup_reminder(state: State<'_, AppState>) -> CmdResult<VaultView> {
    mutate(&state, |vault| {
        let until = time::OffsetDateTime::now_utc() + time::Duration::days(7);
        vault.settings.backup_reminder_snoozed_until = format_iso(until);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn backup_copy(app: AppHandle) -> CmdResult<Option<BackupDone>> {
    let state = app.state::<AppState>();
    let name = with_vault(&state, |vault| Ok(stem(vault.path())))?;
    let Some(path) = picked(
        file_dialog(&app)
            .set_title(tr!("Save encrypted backup copy"))
            .set_directory(home_dir())
            .set_file_name(format!("{name}-backup.{FILE_SUFFIX}"))
            .add_filter(tr!("PwMan vault"), &[FILE_SUFFIX])
            .blocking_save_file(),
    ) else {
        return Ok(None);
    };
    let path = with_extension(path, FILE_SUFFIX);
    let view = with_vault(&state, |vault| {
        vault.save_copy(&path).map_err(|e| CmdError::from(tr!("Backup failed: {error}", error = e)))?;
        vault.settings.last_backup_copy = now_iso();
        vault.settings.backup_reminder_snoozed_until.clear();
        // The copy itself is safe; failing to record the date only means an early reminder.
        let _ = vault.save();
        Ok(dto::vault_view(vault))
    })?;
    Ok(Some(BackupDone {
        message: tr!("Encrypted backup saved. It opens with your master password or recovery key."),
        view,
    }))
}

#[tauri::command(async)]
pub fn open_backups_folder(state: State<'_, AppState>) -> CmdResult<()> {
    let dir = with_vault(&state, |vault| Ok(vault.backup_dir()))?;
    std::fs::create_dir_all(&dir).map_err(|e| tr!("Couldn't create the backup folder: {error}", error = e))?;
    tauri_plugin_opener::open_path(&dir, None::<&str>)
        .map_err(|e| tr!("Couldn't open the folder: {error}", error = e))?;
    Ok(())
}

#[tauri::command(async)]
pub fn open_data_folder() -> CmdResult<()> {
    let dir = config::data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| tr!("Couldn't create the folder: {error}", error = e))?;
    tauri_plugin_opener::open_path(&dir, None::<&str>)
        .map_err(|e| tr!("Couldn't open the folder: {error}", error = e))?;
    Ok(())
}

/// Open a website in the default browser. Only http(s) addresses are opened.
#[tauri::command(async)]
pub fn open_url(url: String) -> CmdResult<()> {
    let url = url.trim();
    let full = if url.contains("://") { url.to_string() } else { format!("https://{url}") };
    let scheme = full.split("://").next().unwrap_or("").to_lowercase();
    if scheme != "http" && scheme != "https" {
        return Err(tr!("Only http:// and https:// addresses are opened.\n\n{url}", url = url).into());
    }
    tauri_plugin_opener::open_url(&full, None::<&str>)
        .map_err(|e| tr!("Couldn't open the browser: {error}", error = e))?;
    Ok(())
}

// --------------------------------------------------------------------------- self-test

#[tauri::command(async)]
pub fn self_test_report(state: State<'_, AppState>, ok: bool, details: String) {
    if let Some(test) = &state.self_test {
        test.ui_result(ok, details);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn master_password_rules() {
        assert!(master_password_problem("short").unwrap().contains("at least 8"));
        assert!(master_password_problem("password1").unwrap().contains("too easy"));
        assert!(master_password_problem("correct horse battery staple").is_none());
    }

    #[test]
    fn extensions() {
        assert_eq!(with_extension(PathBuf::from("a/b"), "pwm"), PathBuf::from("a/b.pwm"));
        assert_eq!(with_extension(PathBuf::from("a/b.PWM"), "pwm"), PathBuf::from("a/b.PWM"));
    }
}
