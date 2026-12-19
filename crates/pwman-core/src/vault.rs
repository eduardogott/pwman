//! Encrypted vault file (format version 2).
//!
//! Layout (JSON, every binary value base64-encoded):
//!
//! ```text
//! {
//!   "format": "pwman-vault",
//!   "version": 2,
//!   "header": {"vault_id": .., "created": .., "slots": {
//!       "master":   {"kdf": {...}, "salt": .., "nonce": .., "wrapped_key": ..},
//!       "recovery": {"kdf": {...}, "salt": .., "nonce": .., "wrapped_key": ..}}},
//!   "payload": {"nonce": .., "ciphertext": ..}
//! }
//! ```
//!
//! A random 256-bit *vault key* encrypts the payload (entries, settings, folders) with
//! AES-256-GCM. The vault key itself is stored twice, each copy encrypted ("wrapped") with a
//! key derived via Argon2id from either the master password or the recovery key. Either
//! secret therefore unlocks the vault, and changing the master password only re-wraps the
//! vault key.
//!
//! The header bytes, exactly as stored, are additional authenticated data for the payload,
//! so any change to the header (swapped slots, edited parameters) is detected. Each slot is
//! also bound to its name and the vault id.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use serde_json::{Map, Value};
use zeroize::{Zeroize, Zeroizing};

use crate::crypto::{self, CryptoError, KdfParams, Key};
use crate::i18n::tr;
use crate::merge::{self, MergeSummary};
use crate::models::{
    Entry, FOLDER_SEP, VaultSettings, fold, folder_ancestors, in_folder, normalize_folder, normalize_tags, now_iso,
};
use crate::tr;

pub const FORMAT_NAME: &str = "pwman-vault";
pub const FORMAT_VERSION: u32 = 2;
pub const FILE_SUFFIX: &str = "pwm";
pub const SLOT_MASTER: &str = "master";
pub const SLOT_RECOVERY: &str = "recovery";
const PAYLOAD_AAD_PREFIX: &[u8] = b"pwman-vault:v2:";

#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("{}", tr("The master password is incorrect."))]
    WrongPassword,
    #[error("{}", tr("The recovery key is incorrect."))]
    WrongRecoveryKey,
    #[error("{0}")]
    InvalidRecoveryKey(String),
    #[error("{0}")]
    Corrupt(String),
    #[error("{}", tr("This vault was created by a newer version of PwMan. Please update PwMan."))]
    NewerVersion,
    #[error(
        "{}",
        tr(
            "This vault was created by the old (Python) version of PwMan, whose file format is no \
            longer supported. Open it with the old version, export your entries to CSV and import \
            that file here."
        )
    )]
    LegacyFormat,
    #[error("{}", tr("The vault is locked."))]
    Locked,
    #[error("{0}")]
    Invalid(String),
    #[error("{context}: {source}")]
    Io { context: String, source: std::io::Error },
}

impl VaultError {
    fn io(context: impl Into<String>, source: std::io::Error) -> Self {
        Self::Io { context: context.into(), source }
    }

    /// True for "wrong password / recovery key" errors (as opposed to damaged files).
    pub fn is_wrong_secret(&self) -> bool {
        matches!(self, Self::WrongPassword | Self::WrongRecoveryKey | Self::InvalidRecoveryKey(_))
    }
}

pub type Result<T> = std::result::Result<T, VaultError>;

// --------------------------------------------------------------------------- file structures

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Slot {
    kdf: KdfParams,
    salt: String,
    nonce: String,
    wrapped_key: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Header {
    vault_id: String,
    created: String,
    slots: std::collections::BTreeMap<String, Slot>,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

#[derive(Serialize, Deserialize)]
struct EncryptedPayload {
    nonce: String,
    ciphertext: String,
}

#[derive(Serialize)]
struct DocOut<'a> {
    format: &'a str,
    version: u32,
    header: &'a RawValue,
    payload: EncryptedPayload,
}

#[derive(Deserialize)]
struct DocIn {
    header: Box<RawValue>,
    payload: EncryptedPayload,
}

#[derive(Deserialize)]
struct Probe {
    format: Option<Value>,
    version: Option<Value>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct PayloadIn {
    entries: Vec<Entry>,
    settings: VaultSettings,
    folders: Vec<String>,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

#[derive(Serialize)]
struct PayloadOut<'a> {
    entries: &'a [Entry],
    settings: &'a VaultSettings,
    folders: Vec<String>,
    #[serde(flatten)]
    extra: &'a Map<String, Value>,
}

fn slot_aad(slot_name: &str, vault_id: &str) -> Vec<u8> {
    format!("pwman-vault:v2:slot:{slot_name}:{vault_id}").into_bytes()
}

fn payload_aad(header_raw: &str) -> Vec<u8> {
    let mut aad = PAYLOAD_AAD_PREFIX.to_vec();
    aad.extend_from_slice(header_raw.as_bytes());
    aad
}

fn map_kdf_error(e: CryptoError) -> VaultError {
    VaultError::Corrupt(tr!("The vault's key settings are invalid ({error}).", error = e))
}

fn wrap_key(vault_key: &Key, secret: &str, slot_name: &str, vault_id: &str, kdf: &KdfParams) -> Result<Slot> {
    let salt: [u8; crypto::SALT_LEN] = crypto::random_array();
    let kek = crypto::derive_key(secret, &salt, kdf).map_err(|e| VaultError::Invalid(e.to_string()))?;
    let (nonce, wrapped) = crypto::encrypt(&kek, &vault_key[..], &slot_aad(slot_name, vault_id));
    Ok(Slot {
        kdf: kdf.clone(),
        salt: crypto::b64e(&salt),
        nonce: crypto::b64e(&nonce),
        wrapped_key: crypto::b64e(&wrapped),
    })
}

/// Check a slot's parameters and decode its salt, nonce and wrapped key.
fn decode_slot(slot: &Slot, slot_name: &str) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>)> {
    let damaged = || {
        VaultError::Corrupt(if slot_name == SLOT_RECOVERY {
            tr!("The vault's recovery key slot is damaged.")
        } else {
            tr!("The vault's master password slot is damaged.")
        })
    };
    slot.kdf.validate().map_err(map_kdf_error)?;
    let salt = crypto::b64d(&slot.salt).map_err(|_| damaged())?;
    let nonce = crypto::b64d(&slot.nonce).map_err(|_| damaged())?;
    let wrapped = crypto::b64d(&slot.wrapped_key).map_err(|_| damaged())?;
    if salt.len() < 8 || nonce.len() != crypto::NONCE_LEN {
        return Err(damaged());
    }
    Ok((salt, nonce, wrapped))
}

/// Unwrap a slot. `Ok(None)` means the secret was wrong.
fn unwrap_key(slot: &Slot, secret: &str, slot_name: &str, vault_id: &str) -> Result<Option<Key>> {
    let (salt, nonce, wrapped) = decode_slot(slot, slot_name)?;
    let kek = crypto::derive_key(secret, &salt, &slot.kdf).map_err(map_kdf_error)?;
    match crypto::decrypt(&kek, &nonce, &wrapped, &slot_aad(slot_name, vault_id)) {
        Ok(plain) => {
            let bytes: [u8; crypto::KEY_LEN] = plain
                .as_slice()
                .try_into()
                .map_err(|_| VaultError::Corrupt(tr!("The vault key has an invalid length.")))?;
            Ok(Some(Zeroizing::new(bytes)))
        }
        Err(_) => Ok(None),
    }
}

/// Write via a temp file + rename so a crash never leaves a half-written vault.
/// The temp file is read back and compared before it replaces the target.
fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    let file_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = path.with_file_name(format!("{file_name}.tmp"));
    {
        let mut fh = fs::File::create(&tmp).map_err(|e| VaultError::io(tr!("Couldn't write the vault file"), e))?;
        fh.write_all(data).map_err(|e| VaultError::io(tr!("Couldn't write the vault file"), e))?;
        fh.sync_all().map_err(|e| VaultError::io(tr!("Couldn't write the vault file"), e))?;
    }
    let check = fs::read(&tmp).map_err(|e| VaultError::io(tr!("Couldn't verify the vault file"), e))?;
    if check != data {
        let _ = fs::remove_file(&tmp);
        return Err(VaultError::Invalid(tr!(
            "The vault file could not be verified after writing; nothing was changed."
        )));
    }
    let mut last_err = None;
    for attempt in 0..6u64 {
        match fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            // On Windows, antivirus/indexers can briefly hold the target file open.
            Err(e) => {
                last_err = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(150 * (attempt + 1)));
            }
        }
    }
    let _ = fs::remove_file(&tmp);
    Err(VaultError::io(tr!("Couldn't replace the vault file"), last_err.expect("at least one attempt")))
}

fn read_doc(path: &Path) -> Result<(Header, Box<RawValue>, EncryptedPayload)> {
    let raw = fs::read(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            VaultError::Invalid(tr!("Vault file not found: {file}", file = path.display()))
        } else {
            VaultError::io(tr!("Couldn't read the vault file"), e)
        }
    })?;
    parse_doc(&raw)
}

/// Parse the vault container (everything outside the encrypted payload).
fn parse_doc(raw: &[u8]) -> Result<(Header, Box<RawValue>, EncryptedPayload)> {
    let not_a_vault = || VaultError::Corrupt(tr!("This file is not a PwMan vault (or it is damaged)."));
    let probe: Probe = serde_json::from_slice(raw).map_err(|_| not_a_vault())?;
    if probe.format.as_ref().and_then(Value::as_str) != Some(FORMAT_NAME) {
        return Err(VaultError::Corrupt(tr!("This file is not a PwMan vault.")));
    }
    let version = probe
        .version
        .as_ref()
        .and_then(Value::as_u64)
        .filter(|v| *v >= 1)
        .ok_or_else(|| VaultError::Corrupt(tr!("The vault has an invalid version number.")))?;
    if version > u64::from(FORMAT_VERSION) {
        return Err(VaultError::NewerVersion);
    }
    if version < u64::from(FORMAT_VERSION) {
        return Err(VaultError::LegacyFormat);
    }
    let doc: DocIn = serde_json::from_slice(raw).map_err(|_| not_a_vault())?;
    let header: Header =
        serde_json::from_str(doc.header.get()).map_err(|_| VaultError::Corrupt(tr!("The vault header is damaged.")))?;
    Ok((header, doc.header, doc.payload))
}

fn decrypt_payload(key: &Key, header_raw: &str, payload: &EncryptedPayload) -> Result<PayloadIn> {
    let damaged = || VaultError::Corrupt(tr!("The vault data section is damaged."));
    let nonce = crypto::b64d(&payload.nonce).map_err(|_| damaged())?;
    let ciphertext = crypto::b64d(&payload.ciphertext).map_err(|_| damaged())?;
    let plaintext = crypto::decrypt(key, &nonce, &ciphertext, &payload_aad(header_raw)).map_err(|_| {
        VaultError::Corrupt(tr!("The vault data failed its integrity check - the file is damaged or was modified. \
             Try restoring a backup."))
    })?;
    parse_payload(&plaintext)
}

/// Parse decrypted vault contents and clean them up (entries, settings, folders).
fn parse_payload(plaintext: &[u8]) -> Result<PayloadIn> {
    let mut parsed: PayloadIn = serde_json::from_slice(plaintext)
        .map_err(|_| VaultError::Corrupt(tr!("The vault contents could not be read.")))?;
    for e in &mut parsed.entries {
        e.normalize();
    }
    parsed.settings.sanitize();
    parsed.folders = parsed.folders.iter().map(|f| normalize_folder(f)).filter(|f| !f.is_empty()).collect();
    Ok(parsed)
}

/// Parse a vault file up to (not including) key derivation: the container, the header and
/// every key slot's parameters. Unlocking runs exactly these steps first. Used by the fuzz
/// targets; returns the slot names.
#[doc(hidden)]
pub fn inspect_container(raw: &[u8]) -> Result<Vec<String>> {
    let (header, _header_raw, payload) = parse_doc(raw)?;
    for (name, slot) in &header.slots {
        decode_slot(slot, name)?;
    }
    let damaged = || VaultError::Corrupt(tr!("The vault data section is damaged."));
    crypto::b64d(&payload.nonce).map_err(|_| damaged())?;
    crypto::b64d(&payload.ciphertext).map_err(|_| damaged())?;
    Ok(header.slots.keys().cloned().collect())
}

/// Parse decrypted vault contents exactly as unlocking does. Used by the fuzz targets.
#[doc(hidden)]
pub fn inspect_payload(plaintext: &[u8]) -> Result<(Vec<Entry>, VaultSettings, Vec<String>)> {
    let parsed = parse_payload(plaintext)?;
    Ok((parsed.entries, parsed.settings, parsed.folders))
}

// --------------------------------------------------------------------------- vault

/// An unlocked vault. Holds the decrypted entries and the vault key in memory.
pub struct Vault {
    path: PathBuf,
    key: Option<Key>,
    header: Header,
    pub entries: Vec<Entry>,
    pub settings: VaultSettings,
    /// Folders the user created explicitly (so empty folders survive). Folders that only
    /// appear on entries are added on the fly by `all_folders()`.
    pub folders: Vec<String>,
    payload_extra: Map<String, Value>,
    backed_up_this_session: bool,
}

impl Drop for Vault {
    fn drop(&mut self) {
        self.lock();
    }
}

impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vault")
            .field("path", &self.path)
            .field("locked", &self.key.is_none())
            .field("entries", &self.entries.len())
            .finish()
    }
}

impl Vault {
    pub fn exists(path: &Path) -> bool {
        path.is_file()
    }

    /// Create a new vault file. Returns the vault and its recovery key.
    pub fn create(path: &Path, master_password: &str, kdf: &KdfParams) -> Result<(Vault, Zeroizing<String>)> {
        if path.exists() {
            return Err(VaultError::Invalid(tr!("A file already exists at {file}", file = path.display())));
        }
        if master_password.is_empty() {
            return Err(VaultError::Invalid(tr!("The master password cannot be empty.")));
        }
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent).map_err(|e| VaultError::io(tr!("Couldn't create the vault folder"), e))?;
        }
        let vault_key = crypto::random_key();
        let recovery_key = crypto::generate_recovery_key();
        let vault_id = uuid::Uuid::new_v4().simple().to_string();
        let mut slots = std::collections::BTreeMap::new();
        slots.insert(SLOT_MASTER.to_string(), wrap_key(&vault_key, master_password, SLOT_MASTER, &vault_id, kdf)?);
        slots.insert(SLOT_RECOVERY.to_string(), wrap_key(&vault_key, &recovery_key, SLOT_RECOVERY, &vault_id, kdf)?);
        let header = Header { vault_id, created: now_iso(), slots, extra: Map::new() };
        let mut vault = Vault {
            path: path.to_path_buf(),
            key: Some(vault_key),
            header,
            entries: Vec::new(),
            settings: VaultSettings::default(),
            folders: Vec::new(),
            payload_extra: Map::new(),
            backed_up_this_session: false,
        };
        vault.save()?;
        Ok((vault, recovery_key))
    }

    fn open(path: &Path, secret: &str, slot_name: &str) -> Result<Vault> {
        let (header, header_raw, payload) = read_doc(path)?;
        let slot = header.slots.get(slot_name).ok_or_else(|| {
            VaultError::Corrupt(if slot_name == SLOT_RECOVERY {
                tr!("The vault has no recovery key slot.")
            } else {
                tr!("The vault has no master password slot.")
            })
        })?;
        let key = unwrap_key(slot, secret, slot_name, &header.vault_id)?.ok_or(if slot_name == SLOT_MASTER {
            VaultError::WrongPassword
        } else {
            VaultError::WrongRecoveryKey
        })?;
        let payload = decrypt_payload(&key, header_raw.get(), &payload)?;
        Ok(Vault {
            path: path.to_path_buf(),
            key: Some(key),
            header,
            entries: payload.entries,
            settings: payload.settings,
            folders: payload.folders,
            payload_extra: payload.extra,
            backed_up_this_session: false,
        })
    }

    pub fn unlock(path: &Path, master_password: &str) -> Result<Vault> {
        Self::open(path, master_password, SLOT_MASTER)
    }

    pub fn unlock_with_recovery_key(path: &Path, recovery_key: &str) -> Result<Vault> {
        let normalized = crypto::normalize_recovery_key(recovery_key).map_err(VaultError::InvalidRecoveryKey)?;
        Self::open(path, &normalized, SLOT_RECOVERY)
    }

    // ---------------------------------------------------------------- state

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn vault_id(&self) -> &str {
        &self.header.vault_id
    }

    /// When the vault was created (ISO 8601).
    pub fn created(&self) -> &str {
        &self.header.created
    }

    pub fn is_locked(&self) -> bool {
        self.key.is_none()
    }

    fn require_key(&self) -> Result<&Key> {
        self.key.as_ref().ok_or(VaultError::Locked)
    }

    /// Forget the key and wipe decrypted data.
    pub fn lock(&mut self) {
        self.key = None;
        for e in &mut self.entries {
            e.wipe();
        }
        self.entries.clear();
        self.folders.clear();
    }

    // ---------------------------------------------------------------- saving

    pub fn backup_dir(&self) -> PathBuf {
        self.path.parent().unwrap_or(Path::new(".")).join("backups")
    }

    fn stem_and_suffix(&self) -> (String, String) {
        let stem = self.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "vault".into());
        let suffix =
            self.path.extension().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| FILE_SUFFIX.into());
        (stem, suffix)
    }

    /// Backups of this vault, oldest first.
    pub fn list_backups(&self) -> Vec<PathBuf> {
        let (stem, suffix) = self.stem_and_suffix();
        let prefix = format!("{stem}-");
        let ending = format!(".{suffix}");
        let mut found: Vec<PathBuf> = fs::read_dir(self.backup_dir())
            .into_iter()
            .flatten()
            .flatten()
            .map(|d| d.path())
            .filter(|p| {
                let Some(name) = p.file_name().and_then(|n| n.to_str()) else { return false };
                let Some(stamp) = name.strip_prefix(&prefix).and_then(|r| r.strip_suffix(&ending)) else {
                    return false;
                };
                // YYYYMMDD-HHMMSS
                stamp.len() == 15
                    && stamp.bytes().enumerate().all(|(i, b)| if i == 8 { b == b'-' } else { b.is_ascii_digit() })
            })
            .collect();
        found.sort();
        found
    }

    fn backup_stamp() -> String {
        let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
        now.format(time::macros::format_description!("[year][month][day]-[hour][minute][second]"))
            .unwrap_or_else(|_| "00000000-000000".into())
    }

    fn backup_existing(&mut self, stamp: &str) -> Result<()> {
        if self.backed_up_this_session || self.settings.backup_count == 0 {
            return Ok(());
        }
        if self.path.is_file() {
            let dir = self.backup_dir();
            fs::create_dir_all(&dir).map_err(|e| VaultError::io(tr!("Couldn't create the backup folder"), e))?;
            let (stem, suffix) = self.stem_and_suffix();
            let target = dir.join(format!("{stem}-{stamp}.{suffix}"));
            if !target.exists() {
                fs::copy(&self.path, &target).map_err(|e| VaultError::io(tr!("Couldn't back up the vault"), e))?;
            }
            let backups = self.list_backups();
            let excess = backups.len().saturating_sub(self.settings.backup_count as usize);
            for old in &backups[..excess] {
                let _ = fs::remove_file(old);
            }
        }
        self.backed_up_this_session = true;
        Ok(())
    }

    fn serialize_with(&self, header: &Header) -> Result<Vec<u8>> {
        let key = self.require_key()?;
        let header_json = serde_json::to_string(header).expect("header serializes");
        let header_raw = RawValue::from_string(header_json).expect("valid JSON");
        let mut folders: Vec<String> = self.folders.clone();
        folders.sort_by_key(|f| fold(f));
        folders.dedup();
        let payload =
            PayloadOut { entries: &self.entries, settings: &self.settings, folders, extra: &self.payload_extra };
        let plaintext = Zeroizing::new(serde_json::to_vec(&payload).expect("payload serializes"));
        let (nonce, ciphertext) = crypto::encrypt(key, &plaintext, &payload_aad(header_raw.get()));
        let doc = DocOut {
            format: FORMAT_NAME,
            version: FORMAT_VERSION,
            header: &header_raw,
            payload: EncryptedPayload { nonce: crypto::b64e(&nonce), ciphertext: crypto::b64e(&ciphertext) },
        };
        Ok(serde_json::to_vec_pretty(&doc).expect("document serializes"))
    }

    /// Check that `data` decrypts back to what we hold in memory.
    fn verify_serialized(&self, data: &[u8]) -> Result<()> {
        let key = self.require_key()?;
        let fail = || VaultError::Invalid(tr!("Internal error: vault verification failed; nothing was saved."));
        let doc: DocIn = serde_json::from_slice(data).map_err(|_| fail())?;
        let check = decrypt_payload(key, doc.header.get(), &doc.payload).map_err(|_| fail())?;
        if check.entries.len() != self.entries.len() {
            return Err(fail());
        }
        Ok(())
    }

    fn save_with_header(&mut self, header: &Header, stamp: &str) -> Result<()> {
        let data = self.serialize_with(header)?;
        self.verify_serialized(&data)?;
        self.backup_existing(stamp)?;
        atomic_write(&self.path, &data)
    }

    /// Encrypt and write the vault, verifying the result before replacing the old file.
    pub fn save(&mut self) -> Result<()> {
        let header = self.header.clone();
        self.save_with_header(&header, &Self::backup_stamp())
    }

    #[cfg(test)]
    fn save_with_stamp(&mut self, stamp: &str) -> Result<()> {
        let header = self.header.clone();
        self.save_with_header(&header, stamp)
    }

    /// Write an encrypted copy of the vault (same passwords) to another location.
    /// Save, first copying the file as it is now to the backups folder even if that already
    /// happened this session. Used before big changes such as a merge.
    pub fn save_with_fresh_backup(&mut self) -> Result<()> {
        self.backed_up_this_session = false;
        self.save()
    }

    pub fn save_copy(&self, target: &Path) -> Result<()> {
        let data = self.serialize_with(&self.header)?;
        self.verify_serialized(&data)?;
        atomic_write(target, &data)
    }

    // ---------------------------------------------------------------- secrets

    pub fn verify_master_password(&self, password: &str) -> bool {
        let (Ok(key), Some(slot)) = (self.require_key(), self.header.slots.get(SLOT_MASTER)) else {
            return false;
        };
        matches!(unwrap_key(slot, password, SLOT_MASTER, &self.header.vault_id), Ok(Some(k)) if *k == **key)
    }

    fn kdf_for(&self, slot_name: &str) -> KdfParams {
        self.header.slots.get(slot_name).map(|s| s.kdf.clone()).unwrap_or_default()
    }

    pub fn change_master_password(&mut self, new_password: &str) -> Result<()> {
        if new_password.is_empty() {
            return Err(VaultError::Invalid(tr!("The master password cannot be empty.")));
        }
        let key = self.require_key()?.clone();
        let mut header = self.header.clone();
        let slot = wrap_key(&key, new_password, SLOT_MASTER, &header.vault_id, &self.kdf_for(SLOT_MASTER))?;
        header.slots.insert(SLOT_MASTER.into(), slot);
        self.save_with_header(&header, &Self::backup_stamp())?;
        self.header = header;
        Ok(())
    }

    /// Replace the recovery key. The old one stops working immediately.
    pub fn regenerate_recovery_key(&mut self) -> Result<Zeroizing<String>> {
        let key = self.require_key()?.clone();
        let recovery_key = crypto::generate_recovery_key();
        let mut header = self.header.clone();
        let slot = wrap_key(&key, &recovery_key, SLOT_RECOVERY, &header.vault_id, &self.kdf_for(SLOT_RECOVERY))?;
        header.slots.insert(SLOT_RECOVERY.into(), slot);
        self.save_with_header(&header, &Self::backup_stamp())?;
        self.header = header;
        Ok(recovery_key)
    }

    // ---------------------------------------------------------------- entries

    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|e| e.id == id)
    }

    pub fn add(&mut self, mut entry: Entry) {
        entry.normalize();
        self.entries.push(entry);
    }

    /// Entries that are not archived.
    pub fn active_entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| !e.is_archived())
    }

    /// Move an entry to the archive. Entries are never deleted: archived ones are hidden from
    /// the normal views and left out of the security report, and can be restored at any time.
    /// Returns `false` if there is no such entry.
    pub fn archive(&mut self, id: &str) -> bool {
        let Some(e) = self.get_mut(id) else { return false };
        if !e.is_archived() {
            e.archived_at = now_iso();
            e.touch();
        }
        true
    }

    /// Bring an archived entry back. Returns `false` if there is no such entry.
    pub fn restore(&mut self, id: &str) -> bool {
        let Some(e) = self.get_mut(id) else { return false };
        if e.is_archived() {
            e.archived_at.clear();
            e.touch();
        }
        true
    }

    // ---------------------------------------------------------------- merging

    /// Merge another vault's entries and folders into this one; see [`crate::merge`].
    pub fn merge_from(&mut self, entries: &[Entry], folders: &[String]) -> MergeSummary {
        merge::merge_into(&mut self.entries, &mut self.folders, entries, folders)
    }

    /// What [`Vault::merge_from`] would do, without changing anything.
    pub fn preview_merge(&self, entries: &[Entry], folders: &[String]) -> MergeSummary {
        let mut copy = self.entries.clone();
        let mut copy_folders = self.folders.clone();
        let summary = merge::merge_into(&mut copy, &mut copy_folders, entries, folders);
        for e in &mut copy {
            e.wipe();
        }
        summary
    }

    // ---------------------------------------------------------------- folders & tags

    /// Every folder (explicit, used by an active entry, or a parent of one), sorted.
    pub fn all_folders(&self) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for path in self.folders.iter().chain(self.active_entries().map(|e| &e.folder)) {
            for a in folder_ancestors(path) {
                if !found.contains(&a) {
                    found.push(a);
                }
            }
        }
        found.sort_by_key(|f| f.split(FOLDER_SEP).map(fold).collect::<Vec<_>>());
        found
    }

    pub fn add_folder(&mut self, path: &str) -> Result<String> {
        let path = normalize_folder(path);
        if path.is_empty() {
            return Err(VaultError::Invalid("Please enter a folder name.".into()));
        }
        if !self.folders.contains(&path) {
            self.folders.push(path.clone());
        }
        Ok(path)
    }

    /// Rename/move a folder (and its sub-folders). Returns the new normalized path.
    pub fn rename_folder(&mut self, old: &str, new: &str) -> Result<String> {
        let new = normalize_folder(new);
        if new.is_empty() {
            return Err(VaultError::Invalid("Please enter a folder name.".into()));
        }
        if new != old && in_folder(&new, old) {
            return Err(VaultError::Invalid("A folder can't be moved into itself.".into()));
        }
        let moved = |path: &str| -> String {
            if in_folder(path, old) { format!("{new}{}", &path[old.len()..]) } else { path.to_string() }
        };
        let mut folders: Vec<String> = self.folders.iter().map(|f| moved(f)).collect();
        folders.sort();
        folders.dedup();
        self.folders = folders;
        for e in &mut self.entries {
            if !e.folder.is_empty() && in_folder(&e.folder, old) {
                e.folder = moved(&e.folder);
                e.touch();
            }
        }
        Ok(new)
    }

    /// Remove a folder and its sub-folders. Their entries move to the parent folder.
    /// Returns the number of entries that were moved. Entries are never deleted.
    pub fn delete_folder(&mut self, path: &str) -> usize {
        let parent = path.rsplit_once(FOLDER_SEP).map(|(p, _)| p.to_string()).unwrap_or_default();
        self.folders.retain(|f| !in_folder(f, path));
        if !parent.is_empty() && !self.folders.contains(&parent) {
            self.folders.push(parent.clone());
        }
        let mut moved = 0;
        for e in &mut self.entries {
            if !e.folder.is_empty() && in_folder(&e.folder, path) {
                e.folder = parent.clone();
                e.touch();
                moved += 1;
            }
        }
        moved
    }

    /// Tags used by active entries, sorted.
    pub fn all_tags(&self) -> Vec<String> {
        let mut tags: Vec<String> = Vec::new();
        for e in self.active_entries() {
            for t in &e.tags {
                if !tags.iter().any(|x| fold(x) == fold(t)) {
                    tags.push(t.clone());
                }
            }
        }
        tags.sort_by_key(|t| fold(t));
        tags
    }

    pub fn rename_tag(&mut self, old: &str, new: &str) -> Result<()> {
        let new_tags = normalize_tags(&[new]);
        let Some(new_tag) = new_tags.first() else {
            return Err(VaultError::Invalid("Please enter a tag name.".into()));
        };
        let old_f = fold(old);
        for e in &mut self.entries {
            if e.tags.iter().any(|t| fold(t) == old_f) {
                let renamed: Vec<String> =
                    e.tags.iter().map(|t| if fold(t) == old_f { new_tag.clone() } else { t.clone() }).collect();
                e.tags = normalize_tags(&renamed);
                e.touch();
            }
        }
        Ok(())
    }

    pub fn delete_tag(&mut self, tag: &str) -> usize {
        let tag_f = fold(tag);
        let mut count = 0;
        for e in &mut self.entries {
            let before = e.tags.len();
            e.tags.retain(|t| fold(t) != tag_f);
            if e.tags.len() != before {
                e.touch();
                count += 1;
            }
        }
        count
    }
}

/// Wipe a recovery key or password string in place.
pub fn wipe_string(s: &mut String) {
    s.zeroize();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{CustomField, TotpConfig};

    const PW: &str = "correct horse battery staple";

    fn make_vault(dir: &Path) -> (Vault, Zeroizing<String>) {
        Vault::create(&dir.join("v.pwm"), PW, &KdfParams::fast_for_tests()).unwrap()
    }

    fn read_json(path: &Path) -> Value {
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }

    #[test]
    fn create_and_unlock_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let (mut vault, _) = make_vault(dir.path());
        vault.add(Entry {
            username: "me".into(),
            password: "s3cret!".into(),
            url: "https://github.com".into(),
            totp: Some(TotpConfig::new("JBSWY3DPEHPK3PXP")),
            ..Entry::new("GitHub")
        });
        vault.settings.auto_lock_minutes = 9;
        vault.save().unwrap();

        let reopened = Vault::unlock(&dir.path().join("v.pwm"), PW).unwrap();
        assert_eq!(reopened.entries.len(), 1);
        let got = &reopened.entries[0];
        assert_eq!(got.title, "GitHub");
        assert_eq!(got.password, "s3cret!");
        assert_eq!(got.totp.as_ref().unwrap().secret, "JBSWY3DPEHPK3PXP");
        assert_eq!(reopened.settings.auto_lock_minutes, 9);
    }

    #[test]
    fn file_contains_no_plaintext() {
        let dir = tempfile::tempdir().unwrap();
        let (mut vault, recovery) = make_vault(dir.path());
        vault.add(Entry {
            username: "alex@example.com".into(),
            password: "hunter2-unique".into(),
            ..Entry::new("MyBank")
        });
        vault.save().unwrap();
        let raw = fs::read_to_string(dir.path().join("v.pwm")).unwrap();
        for secret in ["MyBank", "alex@example.com", "hunter2-unique", recovery.as_str()] {
            assert!(!raw.contains(secret), "{secret} leaked");
        }
    }

    #[test]
    fn wrong_password_rejected() {
        let dir = tempfile::tempdir().unwrap();
        make_vault(dir.path());
        let err = Vault::unlock(&dir.path().join("v.pwm"), "wrong").unwrap_err();
        assert!(matches!(err, VaultError::WrongPassword));
        assert!(err.is_wrong_secret());
    }

    #[test]
    fn recovery_key_unlocks_and_allows_reset() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.pwm");
        let (mut vault, recovery) = make_vault(dir.path());
        vault.add(Entry { password: "y".into(), ..Entry::new("x") });
        vault.save().unwrap();
        // user input is forgiving: lower case, spaces instead of dashes, O instead of 0
        let sloppy = recovery.to_lowercase().replace('-', " ").replace('0', "o");
        let mut recovered = Vault::unlock_with_recovery_key(&path, &sloppy).unwrap();
        assert_eq!(recovered.entries[0].password, "y");
        recovered.change_master_password("brand new password").unwrap();
        assert_eq!(Vault::unlock(&path, "brand new password").unwrap().entries[0].title, "x");
        assert!(matches!(Vault::unlock(&path, PW), Err(VaultError::WrongPassword)));
        // the recovery key still works after a password change
        Vault::unlock_with_recovery_key(&path, &recovery).unwrap();
    }

    #[test]
    fn wrong_recovery_key() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.pwm");
        make_vault(dir.path());
        let other = crypto::generate_recovery_key();
        assert!(matches!(Vault::unlock_with_recovery_key(&path, &other), Err(VaultError::WrongRecoveryKey)));
        assert!(matches!(Vault::unlock_with_recovery_key(&path, "too-short"), Err(VaultError::InvalidRecoveryKey(_))));
    }

    #[test]
    fn regenerate_recovery_key_invalidates_old() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.pwm");
        let (mut vault, old) = make_vault(dir.path());
        let new = vault.regenerate_recovery_key().unwrap();
        assert_ne!(*new, *old);
        Vault::unlock_with_recovery_key(&path, &new).unwrap();
        assert!(matches!(Vault::unlock_with_recovery_key(&path, &old), Err(VaultError::WrongRecoveryKey)));
        Vault::unlock(&path, PW).unwrap();
    }

    #[test]
    fn payload_tampering_detected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.pwm");
        let (mut vault, _) = make_vault(dir.path());
        vault.add(Entry { password: "y".into(), ..Entry::new("x") });
        vault.save().unwrap();
        let mut doc = read_json(&path);
        let mut ct = crypto::b64d(doc["payload"]["ciphertext"].as_str().unwrap()).unwrap();
        ct[5] ^= 1;
        doc["payload"]["ciphertext"] = Value::String(crypto::b64e(&ct));
        fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
        assert!(matches!(Vault::unlock(&path, PW), Err(VaultError::Corrupt(_))));
    }

    #[test]
    fn header_tampering_detected() {
        // Editing the header (here: the recovery slot's salt) must break the payload check.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.pwm");
        make_vault(dir.path());
        let mut doc = read_json(&path);
        doc["header"]["slots"]["recovery"]["salt"] = Value::String(crypto::b64e(&[0u8; 16]));
        fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
        assert!(matches!(Vault::unlock(&path, PW), Err(VaultError::Corrupt(_))));
    }

    #[test]
    fn slots_cannot_be_swapped_between_vaults() {
        let dir = tempfile::tempdir().unwrap();
        let a = Vault::create(&dir.path().join("a.pwm"), PW, &KdfParams::fast_for_tests()).unwrap();
        let b = Vault::create(&dir.path().join("b.pwm"), PW, &KdfParams::fast_for_tests()).unwrap();
        drop((a, b));
        let doc_a = read_json(&dir.path().join("a.pwm"));
        let mut doc_b = read_json(&dir.path().join("b.pwm"));
        doc_b["header"]["slots"]["master"] = doc_a["header"]["slots"]["master"].clone();
        fs::write(dir.path().join("b.pwm"), serde_json::to_vec(&doc_b).unwrap()).unwrap();
        assert!(Vault::unlock(&dir.path().join("b.pwm"), PW).is_err());
    }

    #[test]
    fn not_a_vault() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("junk.pwm");
        fs::write(&path, "hello").unwrap();
        assert!(matches!(Vault::unlock(&path, "x"), Err(VaultError::Corrupt(_))));
        fs::write(&path, r#"{"format": "pwman-vault", "version": 99}"#).unwrap();
        assert!(matches!(Vault::unlock(&path, "x"), Err(VaultError::NewerVersion)));
        fs::write(&path, r#"{"format": "pwman-vault", "version": 1, "master": {}}"#).unwrap();
        assert!(matches!(Vault::unlock(&path, "x"), Err(VaultError::LegacyFormat)));
        assert!(matches!(Vault::unlock(&dir.path().join("missing.pwm"), "x"), Err(VaultError::Invalid(_))));
    }

    #[test]
    fn malicious_kdf_params_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.pwm");
        make_vault(dir.path());
        let mut doc = read_json(&path);
        doc["header"]["slots"]["master"]["kdf"]["memory_kib"] = Value::from(1u64 << 31);
        fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
        assert!(matches!(Vault::unlock(&path, PW), Err(VaultError::Corrupt(_))));
    }

    #[test]
    fn create_refuses_to_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        make_vault(dir.path());
        assert!(Vault::create(&dir.path().join("v.pwm"), PW, &KdfParams::fast_for_tests()).is_err());
        assert!(Vault::create(&dir.path().join("e.pwm"), "", &KdfParams::fast_for_tests()).is_err());
    }

    #[test]
    fn backups_rotate() {
        let dir = tempfile::tempdir().unwrap();
        let (mut vault, _) = make_vault(dir.path());
        vault.settings.backup_count = 3;
        for i in 1..=6 {
            vault.backed_up_this_session = false; // simulate a new session each time
            vault.add(Entry::new(format!("e{i}")));
            vault.save_with_stamp(&format!("2026010{i}-000000")).unwrap();
        }
        let backups = vault.list_backups();
        assert_eq!(backups.len(), 3);
        assert!(backups[2].to_string_lossy().ends_with("v-20260106-000000.pwm"));
        // every backup is a valid encrypted vault
        for b in &backups {
            Vault::unlock(b, PW).unwrap();
        }
        // unrelated files in the folder are left alone
        fs::write(vault.backup_dir().join("v-notes.pwm"), "x").unwrap();
        assert_eq!(vault.list_backups().len(), 3);
    }

    #[test]
    fn verify_master_password() {
        let dir = tempfile::tempdir().unwrap();
        let (vault, _) = make_vault(dir.path());
        assert!(vault.verify_master_password(PW));
        assert!(!vault.verify_master_password("nope"));
    }

    #[test]
    fn lock_forgets_data() {
        let dir = tempfile::tempdir().unwrap();
        let (mut vault, _) = make_vault(dir.path());
        vault.add(Entry::new("x"));
        vault.lock();
        assert!(vault.is_locked() && vault.entries.is_empty());
        assert!(matches!(vault.save(), Err(VaultError::Locked)));
    }

    #[test]
    fn unknown_fields_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.pwm");
        let (mut vault, _) = make_vault(dir.path());
        let e: Entry = serde_json::from_str(r#"{"title":"t","future_field":[1,2]}"#).unwrap();
        vault.add(e);
        vault.payload_extra.insert("from_the_future".into(), serde_json::json!({"x": 1}));
        vault.save().unwrap();
        let mut again = Vault::unlock(&path, PW).unwrap();
        again.save().unwrap();
        let again = Vault::unlock(&path, PW).unwrap();
        assert_eq!(again.entries[0].extra["future_field"], serde_json::json!([1, 2]));
        assert_eq!(again.payload_extra["from_the_future"], serde_json::json!({"x": 1}));
    }

    #[test]
    fn unicode_password_normalization() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("u.pwm");
        Vault::create(&path, "caf\u{e9}-p\u{e4}ss", &KdfParams::fast_for_tests()).unwrap();
        Vault::unlock(&path, "cafe\u{301}-pa\u{308}ss").unwrap();
    }

    #[test]
    fn save_copy_is_a_valid_vault() {
        let dir = tempfile::tempdir().unwrap();
        let (mut vault, _) = make_vault(dir.path());
        vault.add(Entry::new("x"));
        vault.save_copy(&dir.path().join("copy.pwm")).unwrap();
        assert_eq!(Vault::unlock(&dir.path().join("copy.pwm"), PW).unwrap().entries.len(), 1);
    }

    #[test]
    fn folders_tags_and_custom_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.pwm");
        let (mut vault, _) = Vault::create(&path, "pw", &KdfParams::fast_for_tests()).unwrap();
        let e1 = Entry {
            folder: "Work/Servers".into(),
            tags: vec!["ssh".into(), "Prod".into()],
            fields: vec![CustomField::new("PIN", "1234", true), CustomField::new("Port", "22", false)],
            ..Entry::new("Server")
        };
        let id1 = e1.id.clone();
        vault.add(e1.clone());
        vault.add(Entry { folder: "Personal".into(), ..Entry::new("Bank") });
        vault.add_folder(" Empty / Folder ").unwrap();
        vault.save().unwrap();

        let mut again = Vault::unlock(&path, "pw").unwrap();
        let got = again.get(&id1).unwrap();
        assert_eq!(got.folder, "Work/Servers");
        assert_eq!(got.tags, ["ssh", "Prod"]);
        assert_eq!(got.fields, e1.fields);
        assert_eq!(again.all_folders(), ["Empty", "Empty/Folder", "Personal", "Work", "Work/Servers"]);
        assert_eq!(again.all_tags(), ["Prod", "ssh"]);

        assert_eq!(again.rename_folder("Work", "Job").unwrap(), "Job");
        assert_eq!(again.get(&id1).unwrap().folder, "Job/Servers");
        assert!(again.rename_folder("Job", "Job/Inner").is_err());
        assert_eq!(again.delete_folder("Job/Servers"), 1);
        assert_eq!(again.get(&id1).unwrap().folder, "Job");
        let folders = again.all_folders();
        assert!(folders.contains(&"Job".to_string()) && !folders.contains(&"Job/Servers".to_string()));
        assert_eq!(again.delete_folder("Empty"), 0);
        assert!(!again.all_folders().iter().any(|f| f.starts_with("Empty")));

        again.rename_tag("prod", "production").unwrap();
        assert_eq!(again.get(&id1).unwrap().tags, ["ssh", "production"]);
        assert_eq!(again.delete_tag("SSH"), 1);
        assert_eq!(again.get(&id1).unwrap().tags, ["production"]);
    }

    #[test]
    fn merge_a_copy_from_another_computer() {
        let dir = tempfile::tempdir().unwrap();
        let (mut desktop, _) = make_vault(dir.path());
        desktop.add(Entry { password: "a".into(), ..Entry::new("Shared") });
        desktop.save().unwrap();
        let laptop_path = dir.path().join("laptop.pwm");
        desktop.save_copy(&laptop_path).unwrap();

        let mut laptop = Vault::unlock(&laptop_path, PW).unwrap();
        laptop.add(Entry::new("Only on the laptop"));
        laptop.add_folder("Travel").unwrap();
        laptop.save().unwrap();
        desktop.add(Entry::new("Only on the desktop"));

        let preview = desktop.preview_merge(&laptop.entries, &laptop.folders);
        assert_eq!(preview.added, ["Only on the laptop"]);
        assert_eq!(desktop.entries.len(), 2, "a preview changes nothing");
        let summary = desktop.merge_from(&laptop.entries, &laptop.folders);
        assert_eq!(summary, preview);
        assert_eq!((summary.unchanged, summary.folders_added.len()), (1, 1));
        desktop.save().unwrap();

        let reopened = Vault::unlock(&dir.path().join("v.pwm"), PW).unwrap();
        let mut titles: Vec<&str> = reopened.entries.iter().map(|e| e.title.as_str()).collect();
        titles.sort_unstable();
        assert_eq!(titles, ["Only on the desktop", "Only on the laptop", "Shared"]);
        assert_eq!(reopened.all_folders(), ["Travel"]);
    }

    #[test]
    fn archive_and_restore() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.pwm");
        let (mut vault, _) = Vault::create(&path, "pw", &KdfParams::fast_for_tests()).unwrap();
        let e = Entry { folder: "Old".into(), tags: vec!["gone".into()], ..Entry::new("Old site") };
        let id = e.id.clone();
        vault.add(e);
        vault.add(Entry::new("Keep"));
        assert!(vault.archive(&id));
        assert!(!vault.archive("missing") && !vault.restore("missing"));
        vault.save().unwrap();

        let mut again = Vault::unlock(&path, "pw").unwrap();
        assert_eq!(again.entries.len(), 2, "archived entries are kept");
        assert!(again.get(&id).unwrap().is_archived());
        assert_eq!(again.active_entries().count(), 1);
        assert!(again.all_folders().is_empty() && again.all_tags().is_empty());
        assert!(again.restore(&id));
        assert!(!again.get(&id).unwrap().is_archived());
        assert_eq!(again.all_folders(), ["Old"]);
        assert!(!again.created().is_empty());
    }

    #[test]
    fn inspect_without_unlocking() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("i.pwm");
        let (mut vault, _) = Vault::create(&path, "pw", &KdfParams::fast_for_tests()).unwrap();
        vault.add(Entry::new("x"));
        vault.save().unwrap();
        let raw = fs::read(&path).unwrap();
        assert_eq!(inspect_container(&raw).unwrap(), [SLOT_MASTER, SLOT_RECOVERY]);
        assert!(inspect_container(b"{}").is_err());
        assert!(inspect_container(b"\xff").is_err());
        let (entries, settings, folders) =
            inspect_payload(br#"{"entries":[{"title":"t","folder":" a / b "}],"folders":["", "x"]}"#).unwrap();
        assert_eq!(entries[0].folder, "a/b");
        assert_eq!(settings, VaultSettings::default());
        assert_eq!(folders, ["x"]);
        assert!(inspect_payload(b"[]").is_err());
    }

    #[test]
    fn real_kdf_parameters_roundtrip() {
        // The production parameters (256 MiB) work end to end.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("real.pwm");
        let start = std::time::Instant::now();
        let (vault, recovery) = Vault::create(&path, PW, &KdfParams::default()).unwrap();
        drop(vault);
        Vault::unlock(&path, PW).unwrap();
        Vault::unlock_with_recovery_key(&path, &recovery).unwrap();
        eprintln!("3 derivations with default parameters: {:?}", start.elapsed());
    }
}
