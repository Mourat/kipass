//! The API the Swift (macOS, iOS) and C# (Windows) apps call, through UniFFI. Thin: it converts types, the logic stays
//! in the crate root. Like the JNI layer, it takes and returns strings, bytes and JSON. Calls that change a database take
//! the file and its key and return the new file; the open database object is not touched by them.

use crate::Vault;
use kdbx::Error;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Mutex, MutexGuard};

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum KipassError {
    #[error("wrong password or key file")]
    WrongKey,
    #[error("unsupported: {message}")]
    Unsupported { message: String },
    #[error("the file is damaged: {message}")]
    Damaged { message: String },
    #[error("{message}")]
    Failed { message: String },
}

impl From<Error> for KipassError {
    fn from(e: Error) -> Self {
        match e {
            Error::WrongKey => KipassError::WrongKey,
            Error::Unsupported(message) => KipassError::Unsupported { message },
            Error::Format(message) => KipassError::Damaged { message },
            e => KipassError::Failed { message: e.to_string() },
        }
    }
}

type Res<T> = Result<T, KipassError>;

fn failed(message: &str) -> KipassError {
    KipassError::Failed { message: message.into() }
}

/// A broken file must not take the whole app down: a panic becomes an error.
fn safe<T>(f: impl FnOnce() -> Result<T, Error>) -> Res<T> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|_| KipassError::Damaged { message: "internal error".into() })?.map_err(Into::into)
}

/// A one-time code: the digits, seconds left and the period.
#[derive(uniffi::Record)]
pub struct TotpCode {
    pub code: String,
    pub seconds_left: u64,
    pub period: u64,
}

/// What a Google Authenticator export holds.
#[derive(uniffi::Record)]
pub struct CodesSummary {
    pub found: u32,
    pub skipped: u32,
}

/// An open database, kept in native memory.
#[derive(uniffi::Object)]
pub struct OpenDatabase(Mutex<Vault>);

impl OpenDatabase {
    fn vault(&self) -> MutexGuard<'_, Vault> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

#[uniffi::export]
impl OpenDatabase {
    #[uniffi::constructor]
    pub fn open(data: Vec<u8>, password: Option<String>, key_file: Option<Vec<u8>>) -> Res<Self> {
        Ok(Self(Mutex::new(safe(|| Vault::open(&data, password.as_deref(), key_file.as_deref()))?)))
    }

    /// Opens with a key that `key` gave earlier.
    #[uniffi::constructor]
    pub fn open_saved(data: Vec<u8>, key: Vec<u8>) -> Res<Self> {
        Ok(Self(Mutex::new(safe(|| Vault::open_saved(&data, &key))?)))
    }

    /// The key of this database, as secret as the master password.
    pub fn key(&self) -> Vec<u8> {
        self.vault().key()
    }

    /// Groups and entries as JSON, without protected values.
    pub fn tree(&self) -> String {
        self.vault().tree().to_string()
    }

    /// Entry ids that match the text.
    pub fn search(&self, text: String, now: i64) -> Vec<String> {
        self.vault().search(&text, now)
    }

    /// One entry as JSON, without protected values.
    pub fn entry(&self, id: String) -> Option<String> {
        self.vault().entry(&id).map(|e| e.to_string())
    }

    /// One field of an entry, protected ones too.
    pub fn value(&self, id: String, key: String) -> Option<String> {
        self.vault().value(&id, &key).map(str::to_string)
    }

    pub fn totp(&self, id: String, now: i64) -> Option<TotpCode> {
        self.vault().totp(&id, now).map(|(code, seconds_left, period)| TotpCode { code, seconds_left, period })
    }

    pub fn icon(&self, id: String) -> Option<Vec<u8>> {
        self.vault().icon(&id)
    }

    pub fn attachment(&self, id: String, name: String) -> Option<Vec<u8>> {
        self.vault().attachment(&id, &name)
    }

    /// Older versions of an entry as JSON, newest first.
    pub fn history(&self, id: String) -> String {
        self.vault().history(&id).to_string()
    }
}

/// A new database file with the given master password.
#[uniffi::export]
pub fn create_database(name: String, password: String) -> Res<Vec<u8>> {
    safe(|| crate::create(&name, &password))
}

/// A new agents' database: its file and the code that opens it.
#[derive(uniffi::Record)]
pub struct AgentsDatabase {
    pub data: Vec<u8>,
    pub code: String,
}

#[uniffi::export]
pub fn create_agents_database() -> Res<AgentsDatabase> {
    safe(|| crate::create_agents().map(|(data, code)| AgentsDatabase { data, code }))
}

#[uniffi::export]
pub fn make_key(password: String, key_file: Option<Vec<u8>>) -> Res<Vec<u8>> {
    safe(|| crate::make_key(&password, key_file.as_deref()))
}

#[uniffi::export]
pub fn change_key(data: Vec<u8>, key: Vec<u8>, new_key: Vec<u8>, now: i64) -> Res<Vec<u8>> {
    safe(|| crate::change_key(&data, &key, &new_key, now))
}

/// The entry in its home group plus links in the other groups (ids).
#[uniffi::export]
pub fn set_groups(data: Vec<u8>, key: Vec<u8>, entry: String, home: String, others: Vec<String>, now: i64) -> Res<Vec<u8>> {
    safe(|| crate::set_groups(&data, &key, &entry, &home, &others.iter().map(String::as_str).collect::<Vec<_>>(), now))
}

/// Saves the entry JSON from the editor (see `save_entry` in the crate root).
#[uniffi::export]
pub fn save_entry(data: Vec<u8>, key: Vec<u8>, edit: String, now: i64) -> Res<Vec<u8>> {
    safe(|| crate::save_entry(&data, &key, &edit, now))
}

/// Moves an entry or (`group` true) a group to the recycle bin; `bin_name` names the bin if it must be made.
#[uniffi::export]
pub fn delete_item(data: Vec<u8>, key: Vec<u8>, id: String, group: bool, bin_name: String, now: i64) -> Res<Vec<u8>> {
    safe(|| crate::delete(&data, &key, &id, group, &bin_name, now))
}

/// A new group in `parent` (`id` None) or the group `id` renamed.
#[uniffi::export]
pub fn save_group(data: Vec<u8>, key: Vec<u8>, id: Option<String>, parent: String, name: String, icon: String, now: i64) -> Res<Vec<u8>> {
    safe(|| crate::save_group(&data, &key, id.as_deref().filter(|i| !i.is_empty()), &parent, &name, &icon, now))
}

#[uniffi::export]
pub fn duplicate_entry(data: Vec<u8>, key: Vec<u8>, id: String, suffix: String, now: i64) -> Res<Vec<u8>> {
    safe(|| crate::duplicate(&data, &key, &id, &suffix, now))
}

#[uniffi::export]
pub fn move_entry(data: Vec<u8>, key: Vec<u8>, id: String, target: String, now: i64) -> Res<Vec<u8>> {
    safe(|| crate::move_entry(&data, &key, &id, &target, now))
}

#[uniffi::export]
pub fn empty_bin(data: Vec<u8>, key: Vec<u8>, now: i64) -> Res<Vec<u8>> {
    safe(|| crate::empty_bin(&data, &key, now))
}

/// Brings back the history version `index` of an entry.
#[uniffi::export]
pub fn restore_version(data: Vec<u8>, key: Vec<u8>, id: String, index: u32, now: i64) -> Res<Vec<u8>> {
    safe(|| crate::restore(&data, &key, &id, index as usize, now))
}

/// Names of the KiPass icons that fit a title or a web address, best first.
#[uniffi::export]
pub fn suggest_icons(text: String, max: u32) -> Vec<String> {
    kdbx::iconhint::suggest(&text, max as usize).into_iter().map(String::from).collect()
}

/// KeePass fields as a JSON object for a one-time code from a QR code or a key; None if it is neither.
#[uniffi::export]
pub fn otp_fields(text: String) -> Option<String> {
    crate::otp_fields(&text).map(|f| serde_json::Value::Object(f.into_iter().map(|(k, v)| (k.to_string(), v.into())).collect()).to_string())
}

/// Counts the accounts of a Google Authenticator export; None if the text is not one.
#[uniffi::export]
pub fn codes_in(uri: String) -> Option<CodesSummary> {
    crate::migration(&uri).map(|(found, skipped)| CodesSummary { found: found.len() as u32, skipped: skipped as u32 })
}

/// Adds an entry in `group` for every account of the export.
#[uniffi::export]
pub fn import_codes(data: Vec<u8>, key: Vec<u8>, group: String, uri: String, now: i64) -> Res<Vec<u8>> {
    safe(|| crate::import_codes(&data, &key, &group, &uri, now))
}

/// A password from JSON options; fails when no character is allowed.
#[uniffi::export]
pub fn generate_password(options: String) -> Res<String> {
    crate::generate(&options).ok_or_else(|| failed("no character is allowed"))
}

/// Rough strength of a password in bits.
#[uniffi::export]
pub fn password_quality(password: String) -> u32 {
    crate::quality(&password)
}
