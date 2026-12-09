//! Time-based one-time passwords (TOTP, RFC 6238).
//!
//! Settings are read the way KeePass 2 stores them (`TimeOtp-*` string fields)
//! and, as a fallback, from an `otp` field with an `otpauth://` URI (KeePassXC).

use crate::{b64_decode, Entry};
use hmac::{Hmac, KeyInit, Mac};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Algo {
    Sha1,
    Sha256,
    Sha512,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Totp {
    pub secret: Vec<u8>,
    pub digits: u32,
    pub period: u64,
    pub algo: Algo,
}

/// RFC 4648 base32; spaces, dashes and padding are ignored, case does not matter.
pub fn base32_decode(s: &str) -> Option<Vec<u8>> {
    let (mut bits, mut n, mut out) = (0u64, 0u32, Vec::new());
    for c in s.chars().filter(|c| !matches!(c, ' ' | '-' | '=')) {
        let v = match c.to_ascii_uppercase() {
            c @ 'A'..='Z' => c as u64 - 'A' as u64,
            c @ '2'..='7' => c as u64 - '2' as u64 + 26,
            _ => return None,
        };
        bits = (bits << 5) | v;
        n += 5;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
            bits &= (1 << n) - 1;
        }
    }
    (!out.is_empty()).then_some(out)
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

fn mac<M: Mac + KeyInit>(key: &[u8], msg: &[u8]) -> Vec<u8> {
    let mut m = <M as KeyInit>::new_from_slice(key).expect("HMAC accepts any key length");
    m.update(msg);
    m.finalize().into_bytes().to_vec()
}

impl Totp {
    pub fn from_entry(e: &Entry) -> Option<Totp> {
        let f = |k: &str| Some(e.field(k).trim()).filter(|v| !v.is_empty());
        let secret = if let Some(v) = f("TimeOtp-Secret-Base32") {
            base32_decode(v)?
        } else if let Some(v) = f("TimeOtp-Secret-Hex") {
            hex_decode(v)?
        } else if let Some(v) = f("TimeOtp-Secret-Base64") {
            b64_decode(v)?
        } else if let Some(v) = f("TimeOtp-Secret") {
            v.as_bytes().to_vec()
        } else {
            return Totp::from_uri(f("otp")?);
        };
        let algo = match f("TimeOtp-Algorithm") {
            Some("HMAC-SHA-256") => Algo::Sha256,
            Some("HMAC-SHA-512") => Algo::Sha512,
            _ => Algo::Sha1,
        };
        Some(Totp {
            secret,
            digits: f("TimeOtp-Length").and_then(|v| v.parse().ok()).filter(|d| (4..=10).contains(d)).unwrap_or(6),
            period: f("TimeOtp-Period").and_then(|v| v.parse().ok()).filter(|p| *p > 0).unwrap_or(30),
            algo,
        })
    }

    /// `otpauth://totp/Label?secret=BASE32&digits=6&period=30&algorithm=SHA1`
    pub fn from_uri(uri: &str) -> Option<Totp> {
        let query = uri.trim().strip_prefix("otpauth://totp/")?.split_once('?')?.1;
        let mut t = Totp { secret: vec![], digits: 6, period: 30, algo: Algo::Sha1 };
        for (k, v) in query.split('&').filter_map(|p| p.split_once('=')) {
            match k.to_ascii_lowercase().as_str() {
                "secret" => t.secret = base32_decode(&v.replace("%3D", "="))?,
                "digits" => t.digits = v.parse().ok().filter(|d| (4..=10).contains(d))?,
                "period" => t.period = v.parse().ok().filter(|p| *p > 0)?,
                "algorithm" => {
                    t.algo = match v.to_ascii_uppercase().as_str() {
                        "SHA1" => Algo::Sha1,
                        "SHA256" => Algo::Sha256,
                        "SHA512" => Algo::Sha512,
                        _ => return None,
                    }
                }
                _ => {}
            }
        }
        (!t.secret.is_empty()).then_some(t)
    }

    /// KeePass 2 string fields holding these settings (secret as base32).
    pub fn to_fields(&self) -> Vec<(&'static str, String)> {
        let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
        let mut b32 = String::new();
        let (mut bits, mut n) = (0u64, 0u32);
        for &b in &self.secret {
            bits = (bits << 8) | b as u64;
            n += 8;
            while n >= 5 {
                n -= 5;
                b32.push(alphabet[((bits >> n) & 31) as usize] as char);
            }
        }
        if n > 0 {
            b32.push(alphabet[((bits << (5 - n)) & 31) as usize] as char);
        }
        let algo = match self.algo {
            Algo::Sha1 => "HMAC-SHA-1",
            Algo::Sha256 => "HMAC-SHA-256",
            Algo::Sha512 => "HMAC-SHA-512",
        };
        vec![("TimeOtp-Secret-Base32", b32), ("TimeOtp-Length", self.digits.to_string()), ("TimeOtp-Period", self.period.to_string()), ("TimeOtp-Algorithm", algo.to_string())]
    }

    pub fn code(&self, unix_time: i64) -> String {
        let counter = (unix_time.max(0) as u64 / self.period).to_be_bytes();
        let h = match self.algo {
            Algo::Sha1 => mac::<Hmac<sha1::Sha1>>(&self.secret, &counter),
            Algo::Sha256 => mac::<Hmac<sha2::Sha256>>(&self.secret, &counter),
            Algo::Sha512 => mac::<Hmac<sha2::Sha512>>(&self.secret, &counter),
        };
        let o = (h[h.len() - 1] & 0x0f) as usize;
        let bin = u32::from_be_bytes([h[o] & 0x7f, h[o + 1], h[o + 2], h[o + 3]]) as u64;
        format!("{:0width$}", bin % 10u64.pow(self.digits), width = self.digits as usize)
    }

    /// Seconds until the current code changes.
    pub fn seconds_left(&self, unix_time: i64) -> u64 {
        self.period - unix_time.max(0) as u64 % self.period
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc6238_vectors() {
        let t = |secret: &[u8], algo| Totp { secret: secret.to_vec(), digits: 8, period: 30, algo };
        let s1 = t(b"12345678901234567890", Algo::Sha1);
        let s256 = t(b"12345678901234567890123456789012", Algo::Sha256);
        let s512 = t(b"1234567890123456789012345678901234567890123456789012345678901234", Algo::Sha512);
        for (time, c1, c256, c512) in [(59, "94287082", "46119246", "90693936"), (1111111109, "07081804", "68084774", "25091201"), (20000000000, "65353130", "77737706", "47863826")] {
            assert_eq!(s1.code(time), c1);
            assert_eq!(s256.code(time), c256);
            assert_eq!(s512.code(time), c512);
        }
    }

    #[test]
    fn settings_from_fields_and_uri() {
        let uri = "otpauth://totp/Example:alice@example.com?secret=JBSWY3DPEHPK3PXP&issuer=Example";
        let t = Totp::from_uri(uri).unwrap();
        assert_eq!(t.secret, b"Hello!\xde\xad\xbe\xef");
        assert_eq!((t.digits, t.period, t.algo), (6, 30, Algo::Sha1));
        let mut e = Entry::default();
        for (k, v) in t.to_fields() {
            e.fields.push(crate::Field { key: k.into(), value: v, protected: false });
        }
        assert_eq!(e.field("TimeOtp-Secret-Base32"), "JBSWY3DPEHPK3PXP");
        assert_eq!(Totp::from_entry(&e).unwrap(), t);
        assert_eq!(t.seconds_left(59), 1);
        assert!(Totp::from_uri("otpauth://hotp/x?secret=JBSWY3DP").is_none());
    }
}
