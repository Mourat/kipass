//! Reader and writer for KeePass KDBX 3.x and 4.x databases.
//!
//! The decrypted XML stays a generic tree (`Database::xml`), so anything this
//! program does not know about is written back unchanged. `model` offers typed,
//! read-only views of the groups and entries for the user interface.

pub mod agents;
mod attach;
pub mod autotype;
mod crypto;
mod edit;
pub mod generator;
pub mod iconhint;
pub mod otp;
mod format;
mod model;
pub mod search;
pub mod xml;

pub use crypto::{generate_key_file, sha256, CompositeKey};
pub use format::{write_file_safely, Database, Header};
pub use model::{Entry, Field, Group};

use base64::Engine;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    /// The file is damaged or is not a KDBX file.
    Format(String),
    /// Wrong password or key file (the file itself looks fine).
    WrongKey,
    /// A valid feature this program does not support yet.
    Unsupported(String),
}

impl Error {
    pub(crate) fn format(s: &str) -> Self {
        Error::Format(s.to_string())
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "file error: {e}"),
            Error::Format(s) => write!(f, "damaged or unknown file format: {s}"),
            Error::WrongKey => write!(f, "wrong password or key file"),
            Error::Unsupported(s) => write!(f, "not supported yet: {s}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    base64::engine::general_purpose::STANDARD.decode(s.trim()).ok()
}

pub fn b64_encode(b: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(b)
}
