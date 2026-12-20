//! Key derivation, block ciphers and the inner (protected-value) stream.

use crate::{xml, Error};
use aes::cipher::{block_padding::Pkcs7, BlockCipherEncrypt, BlockModeDecrypt, BlockModeEncrypt, KeyInit, KeyIvInit, StreamCipher};
use aes::Aes256;
use hmac::{Hmac, KeyInit as HmacKeyInit, Mac};
use sha2::{Digest, Sha256, Sha512};
#[cfg(not(windows))]
use std::io::Read;

pub fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let mut h = Sha256::new();
    for p in parts {
        h.update(p);
    }
    h.finalize().into()
}

pub fn sha512(parts: &[&[u8]]) -> [u8; 64] {
    let mut h = Sha512::new();
    for p in parts {
        h.update(p);
    }
    h.finalize().into()
}

fn hmac_sha256_mac(key: &[u8], parts: &[&[u8]]) -> Hmac<Sha256> {
    let mut m = <Hmac<Sha256> as HmacKeyInit>::new_from_slice(key).expect("HMAC accepts any key length");
    for p in parts {
        m.update(p);
    }
    m
}

pub fn hmac_sha256(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    hmac_sha256_mac(key, parts).finalize().into_bytes().into()
}

pub fn hmac_sha256_verify(key: &[u8], parts: &[&[u8]], tag: &[u8]) -> bool {
    hmac_sha256_mac(key, parts).verify_slice(tag).is_ok()
}

/// Cryptographically secure random bytes from the kernel.
#[cfg(not(windows))]
pub fn random(n: usize) -> Vec<u8> {
    let mut buf = vec![0u8; n];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut buf))
        .expect("cannot read /dev/urandom");
    buf
}

/// Cryptographically secure random bytes from the kernel (RtlGenRandom: Windows has no /dev/urandom).
#[cfg(windows)]
pub fn random(n: usize) -> Vec<u8> {
    #[link(name = "advapi32")]
    extern "system" {
        #[link_name = "SystemFunction036"]
        fn rtl_gen_random(buffer: *mut u8, length: u32) -> u8;
    }
    let mut buf = vec![0u8; n];
    // SAFETY: the buffer is valid for `n` bytes; the call only writes into it.
    let ok = n == 0 || unsafe { rtl_gen_random(buf.as_mut_ptr(), n as u32) } != 0;
    assert!(ok, "cannot get random bytes from Windows");
    buf
}

/// What the user types to open a database: a password, a key file, or both.
#[derive(Clone)]
pub struct CompositeKey {
    parts: Vec<[u8; 32]>,
}

impl CompositeKey {
    pub fn new(password: Option<&str>, key_file: Option<&[u8]>) -> Result<Self, Error> {
        let mut parts = Vec::new();
        if let Some(p) = password {
            parts.push(sha256(&[p.as_bytes()]));
        }
        if let Some(f) = key_file {
            parts.push(load_key_file(f)?);
        }
        if parts.is_empty() {
            return Err(Error::format("no password or key file given"));
        }
        Ok(CompositeKey { parts })
    }

    /// The hashed parts, 32 bytes each, for a program that remembers the key in protected storage.
    /// They open the database just like the password does.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.parts.concat()
    }

    pub fn from_bytes(data: &[u8]) -> Result<Self, Error> {
        let parts: Vec<[u8; 32]> = data.chunks(32).map(|c| c.try_into()).collect::<Result<_, _>>().map_err(|_| Error::format("bad saved key"))?;
        if parts.is_empty() {
            return Err(Error::format("bad saved key"));
        }
        Ok(CompositeKey { parts })
    }

    pub(crate) fn raw(&self) -> [u8; 32] {
        let refs: Vec<&[u8]> = self.parts.iter().map(|p| p.as_slice()).collect();
        sha256(&refs)
    }
}

/// Key file kinds, in the order KeePass tries them: XML (v1 and v2), 32 raw bytes,
/// 64 hex characters, otherwise the SHA-256 of the whole file.
fn load_key_file(data: &[u8]) -> Result<[u8; 32], Error> {
    if let Ok(root) = xml::parse(data) {
        if root.name == "KeyFile" {
            return key_from_xml(&root);
        }
    }
    if data.len() == 32 {
        return Ok(data.try_into().unwrap());
    }
    if data.len() == 64 {
        if let Some(k) = from_hex(std::str::from_utf8(data).unwrap_or("")) {
            if let Ok(a) = <[u8; 32]>::try_from(k) {
                return Ok(a);
            }
        }
    }
    Ok(sha256(&[data]))
}

/// A new random key file in the KeePass 2 XML format, version 2.0.
pub fn generate_key_file() -> Vec<u8> {
    let key = random(32);
    let hex: String = key.iter().map(|b| format!("{b:02X}")).collect();
    let hash: String = sha256(&[&key])[..4].iter().map(|b| format!("{b:02X}")).collect();
    // 8 hex digits per group, 4 groups per line, as KeePass writes it
    let lines: Vec<String> = hex.as_bytes().chunks(32).map(|l| l.chunks(8).map(|g| std::str::from_utf8(g).unwrap()).collect::<Vec<_>>().join(" ")).collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<KeyFile>\r\n\t<Meta>\r\n\t\t<Version>2.0</Version>\r\n\t</Meta>\r\n\t<Key>\r\n\t\t<Data Hash=\"{hash}\">\r\n\t\t\t{}\r\n\t\t</Data>\r\n\t</Key>\r\n</KeyFile>",
        lines.join("\r\n\t\t\t")
    )
    .into_bytes()
}

fn key_from_xml(root: &xml::Element) -> Result<[u8; 32], Error> {
    let version = root.child("Meta").map(|m| m.child_text("Version")).unwrap_or("");
    let data = root.child("Key").and_then(|k| k.child("Data")).ok_or_else(|| Error::format("key file has no Data"))?;
    let text: String = data.text.chars().filter(|c| !c.is_whitespace()).collect();
    let key = if version.starts_with("1.") {
        crate::b64_decode(&text).ok_or_else(|| Error::format("bad key file"))?
    } else if version.starts_with("2.") {
        from_hex(&text).ok_or_else(|| Error::format("bad key file"))?
    } else {
        return Err(Error::Unsupported("key file version".into()));
    };
    if let Some(h) = data.attr("Hash") {
        let want = from_hex(h).ok_or_else(|| Error::format("bad key file hash"))?;
        if !want.is_empty() && sha256(&[&key])[..want.len().min(32)] != want[..] {
            return Err(Error::format("key file hash mismatch (file is damaged)"));
        }
    }
    <[u8; 32]>::try_from(key).map_err(|_| Error::Unsupported("key file key is not 32 bytes".into()))
}

fn from_hex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

pub fn aes_kdf(key: &[u8; 32], seed: &[u8; 32], rounds: u64) -> [u8; 32] {
    let c = Aes256::new(seed.into());
    let mut b = *key;
    for _ in 0..rounds {
        for chunk in b.chunks_exact_mut(16) {
            c.encrypt_block(chunk.try_into().expect("16-byte chunk"));
        }
    }
    sha256(&[&b])
}

pub fn argon2_kdf(key: &[u8; 32], variant: argon2::Algorithm, salt: &[u8], parallelism: u32, memory_bytes: u64, iterations: u64, version: u32) -> Result<[u8; 32], Error> {
    let v = match version {
        0x10 => argon2::Version::V0x10,
        0x13 => argon2::Version::V0x13,
        _ => return Err(Error::Unsupported("Argon2 version".into())),
    };
    let mem_kib = u32::try_from(memory_bytes / 1024).map_err(|_| Error::Unsupported("Argon2 memory too large".into()))?;
    let iters = u32::try_from(iterations).map_err(|_| Error::Unsupported("Argon2 iterations".into()))?;
    let params = argon2::Params::new(mem_kib, iters, parallelism, Some(32)).map_err(|e| Error::format(&format!("bad Argon2 parameters: {e}")))?;
    let mut out = [0u8; 32];
    argon2::Argon2::new(variant, v, params)
        .hash_password_into(key, salt, &mut out)
        .map_err(|e| Error::format(&format!("Argon2 failed: {e}")))?;
    Ok(out)
}

pub const CIPHER_AES256: [u8; 16] = [0x31, 0xC1, 0xF2, 0xE6, 0xBF, 0x71, 0x43, 0x50, 0xBE, 0x58, 0x05, 0x21, 0x6A, 0xFC, 0x5A, 0xFF];
pub const CIPHER_CHACHA20: [u8; 16] = [0xD6, 0x03, 0x8A, 0x2B, 0x8B, 0x6F, 0x4C, 0xB5, 0xA5, 0x24, 0x33, 0x9A, 0x31, 0xDB, 0xB5, 0x9A];

/// Encrypt or decrypt the payload with the cipher named in the header.
pub fn payload_decrypt(cipher: &[u8; 16], key: &[u8; 32], iv: &[u8], data: &[u8]) -> Result<Vec<u8>, Error> {
    if *cipher == CIPHER_AES256 {
        let d = cbc::Decryptor::<Aes256>::new_from_slices(key, iv).map_err(|_| Error::format("bad cipher IV length"))?;
        d.decrypt_padded_vec::<Pkcs7>(data).map_err(|_| Error::WrongKey)
    } else if *cipher == CIPHER_CHACHA20 {
        let mut c = chacha20::ChaCha20::new_from_slices(key, iv).map_err(|_| Error::format("bad cipher IV length"))?;
        let mut v = data.to_vec();
        c.apply_keystream(&mut v);
        Ok(v)
    } else {
        Err(Error::Unsupported("database cipher (only AES-256 and ChaCha20 are supported)".into()))
    }
}

pub fn payload_encrypt(cipher: &[u8; 16], key: &[u8; 32], iv: &[u8], data: &[u8]) -> Result<Vec<u8>, Error> {
    if *cipher == CIPHER_AES256 {
        let e = cbc::Encryptor::<Aes256>::new_from_slices(key, iv).map_err(|_| Error::format("bad cipher IV length"))?;
        Ok(e.encrypt_padded_vec::<Pkcs7>(data))
    } else if *cipher == CIPHER_CHACHA20 {
        payload_decrypt(cipher, key, iv, data) // a stream cipher is its own inverse
    } else {
        Err(Error::Unsupported("database cipher".into()))
    }
}

/// Keystream that hides passwords and other protected values inside the XML.
pub enum InnerStream {
    Salsa20(salsa20::Salsa20),
    ChaCha20(chacha20::ChaCha20),
}

impl InnerStream {
    pub fn new(id: u32, key: &[u8]) -> Result<Self, Error> {
        match id {
            2 => {
                let k = sha256(&[key]);
                let iv = [0xE8, 0x30, 0x09, 0x4B, 0x97, 0x20, 0x5D, 0x2A];
                Ok(InnerStream::Salsa20(salsa20::Salsa20::new_from_slices(&k, &iv).unwrap()))
            }
            3 => {
                let h = sha512(&[key]);
                Ok(InnerStream::ChaCha20(chacha20::ChaCha20::new_from_slices(&h[..32], &h[32..44]).unwrap()))
            }
            _ => Err(Error::Unsupported("inner stream cipher".into())),
        }
    }

    pub fn apply(&mut self, data: &mut [u8]) {
        match self {
            InnerStream::Salsa20(c) => c.apply_keystream(data),
            InnerStream::ChaCha20(c) => c.apply_keystream(data),
        }
    }
}

#[cfg(test)]
mod key_file_tests {
    #[test]
    fn generated_key_file_loads() {
        let a = super::generate_key_file();
        let k = super::load_key_file(&a).unwrap();
        assert!(String::from_utf8(a.clone()).unwrap().contains("<Version>2.0</Version>"));
        assert_ne!(k, super::load_key_file(&super::generate_key_file()).unwrap());
        assert_ne!(k, super::sha256(&[&a])); // read as XML, not hashed as a plain file
    }
}
