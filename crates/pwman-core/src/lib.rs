//! PwMan core: the encrypted vault, 2FA codes, password generator, health scoring and
//! CSV import/export. Everything here is platform independent and has no UI code.

pub mod analysis;
pub mod config;
pub mod crypto;
pub mod csv_io;
pub mod generator;
pub mod i18n;
pub mod merge;
pub mod models;
pub mod strength;
pub mod templates;
pub mod totp;
pub mod vault;

pub const APP_NAME: &str = "PwMan";

pub use models::{CustomField, Entry, PasswordHistoryItem, TotpConfig, VaultSettings};
pub use vault::{Vault, VaultError};
