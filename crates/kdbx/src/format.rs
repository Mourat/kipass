//! KDBX file layout: header, block streams, payload.

use crate::crypto::{self, sha256, sha512, CompositeKey, InnerStream};
use crate::xml::{self, Element};
use crate::{b64_decode, b64_encode, Error};
use std::io::{Read, Write};

const SIG1: u32 = 0x9AA2_D903;
const SIG2: u32 = 0xB54B_FB67;
const BLOCK_SIZE: usize = 1 << 20;

const KDF_AES3: [u8; 16] = [0xC9, 0xD9, 0xF3, 0x9A, 0x62, 0x8A, 0x44, 0x60, 0xBF, 0x74, 0x0D, 0x08, 0xC1, 0x8A, 0x4F, 0xEA];
const KDF_AES4: [u8; 16] = [0x7C, 0x02, 0xBB, 0x82, 0x79, 0xA7, 0x4A, 0xC0, 0x92, 0x7D, 0x11, 0x4A, 0x00, 0x64, 0x82, 0x38];
const KDF_ARGON2D: [u8; 16] = [0xEF, 0x63, 0x6D, 0xDF, 0x8C, 0x29, 0x44, 0x4B, 0x91, 0xF7, 0xA9, 0xA4, 0x03, 0xE3, 0x0A, 0x0C];
const KDF_ARGON2ID: [u8; 16] = [0x9E, 0x29, 0x8B, 0x19, 0x56, 0xDB, 0x47, 0x73, 0xB2, 0x3D, 0xFC, 0x3E, 0xC6, 0xF0, 0xA1, 0xE6];

/// A KDBX 4 "variant dictionary": named, typed values. Types are kept as raw
/// bytes so that unknown entries are written back unchanged.
#[derive(Clone, Debug, Default)]
pub struct VarDict(pub Vec<(String, u8, Vec<u8>)>);

impl VarDict {
    fn parse(d: &[u8]) -> Result<Self, Error> {
        let mut c = Cur::new(d);
        if c.u16()? >> 8 != 1 {
            return Err(Error::Unsupported("KDF parameter version".into()));
        }
        let mut v = Vec::new();
        loop {
            let t = c.u8()?;
            if t == 0 {
                return Ok(VarDict(v));
            }
            let n = c.u32()? as usize;
            let name = String::from_utf8(c.take(n)?.to_vec()).map_err(|_| Error::format("bad KDF parameter name"))?;
            let n = c.u32()? as usize;
            v.push((name, t, c.take(n)?.to_vec()));
        }
    }

    fn serialize(&self) -> Vec<u8> {
        let mut o = vec![0x00, 0x01];
        for (name, t, val) in &self.0 {
            o.push(*t);
            o.extend((name.len() as u32).to_le_bytes());
            o.extend(name.as_bytes());
            o.extend((val.len() as u32).to_le_bytes());
            o.extend(val);
        }
        o.push(0);
        o
    }

    fn bytes(&self, name: &str) -> Option<&[u8]> {
        self.0.iter().find(|e| e.0 == name).map(|e| e.2.as_slice())
    }

    fn uint(&self, name: &str) -> Option<u64> {
        let b = self.bytes(name)?;
        let mut a = [0u8; 8];
        if b.len() > 8 {
            return None;
        }
        a[..b.len()].copy_from_slice(b);
        Some(u64::from_le_bytes(a))
    }

    fn set_bytes(&mut self, name: &str, val: Vec<u8>) {
        if let Some(e) = self.0.iter_mut().find(|e| e.0 == name) {
            e.2 = val;
        }
    }
}

/// Header settings that are kept when a database is saved again.
#[derive(Clone, Debug)]
pub struct Header {
    pub major: u16,
    pub minor: u16,
    pub cipher: [u8; 16],
    /// 0 = none, 1 = gzip
    pub compression: u32,
    /// KDBX 3: AES-KDF settings.
    pub transform_rounds: u64,
    /// KDBX 4: KDF settings (Argon2 or AES-KDF).
    pub kdf: VarDict,
    pub comment: Option<Vec<u8>>,
    pub public_custom_data: Option<Vec<u8>>,
    // Secrets and seeds below are replaced with fresh random values on every save.
    master_seed: Vec<u8>,
    transform_seed: Vec<u8>,
    iv: Vec<u8>,
    stream_start: Vec<u8>,
}

enum Kdf {
    Aes { seed: [u8; 32], rounds: u64 },
    Argon2 { alg: argon2::Algorithm, salt: Vec<u8>, parallelism: u32, memory: u64, iterations: u64, version: u32 },
}

impl Kdf {
    fn from_header(h: &Header) -> Result<Kdf, Error> {
        if h.major < 4 {
            let seed: [u8; 32] = h.transform_seed.as_slice().try_into().map_err(|_| Error::format("bad transform seed"))?;
            return Ok(Kdf::Aes { seed, rounds: h.transform_rounds });
        }
        let id = h.kdf.bytes("$UUID").ok_or_else(|| Error::format("no KDF specified"))?;
        let need = |n: &str| h.kdf.uint(n).ok_or_else(|| Error::format("incomplete KDF parameters"));
        if id == KDF_AES4 || id == KDF_AES3 {
            let seed = h.kdf.bytes("S").and_then(|s| <[u8; 32]>::try_from(s).ok()).ok_or_else(|| Error::format("bad AES-KDF seed"))?;
            Ok(Kdf::Aes { seed, rounds: need("R")? })
        } else if id == KDF_ARGON2D || id == KDF_ARGON2ID {
            if h.kdf.bytes("K").is_some_and(|k| !k.is_empty()) || h.kdf.bytes("A").is_some_and(|a| !a.is_empty()) {
                return Err(Error::Unsupported("Argon2 secret key / associated data".into()));
            }
            Ok(Kdf::Argon2 {
                alg: if id == KDF_ARGON2D { argon2::Algorithm::Argon2d } else { argon2::Algorithm::Argon2id },
                salt: h.kdf.bytes("S").ok_or_else(|| Error::format("no Argon2 salt"))?.to_vec(),
                parallelism: need("P")? as u32,
                memory: need("M")?,
                iterations: need("I")?,
                version: h.kdf.uint("V").unwrap_or(0x13) as u32,
            })
        } else {
            Err(Error::Unsupported("key derivation function".into()))
        }
    }

    fn transform(&self, composite: &[u8; 32]) -> Result<[u8; 32], Error> {
        match self {
            Kdf::Aes { seed, rounds } => Ok(crypto::aes_kdf(composite, seed, *rounds)),
            Kdf::Argon2 { alg, salt, parallelism, memory, iterations, version } => {
                crypto::argon2_kdf(composite, *alg, salt, *parallelism, *memory, *iterations, *version)
            }
        }
    }
}

/// In memory only: a protected value whose plain bytes are not text; `text` then holds them as base64.
pub(crate) const PROTECTED_RAW: &str = "KiPassRaw";

#[derive(Clone)]
pub struct Database {
    pub header: Header,
    /// The `<KeePassFile>` element with protected values already decrypted.
    pub xml: Element,
    /// KDBX 4 attachments: (flags, data), referenced by index from the XML.
    pub binaries: Vec<(u8, Vec<u8>)>,
    inner_stream_id: u32,
}

struct Cur<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> Cur<'a> {
    fn new(d: &'a [u8]) -> Self {
        Cur { d, p: 0 }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let end = self.p.checked_add(n).filter(|&e| e <= self.d.len()).ok_or_else(|| Error::format("file ends unexpectedly"))?;
        let s = &self.d[self.p..end];
        self.p = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, Error> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, Error> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
}

pub(crate) fn gunzip(d: &[u8]) -> Result<Vec<u8>, Error> {
    let mut o = Vec::new();
    flate2::read::GzDecoder::new(d).read_to_end(&mut o).map_err(|_| Error::format("cannot decompress data"))?;
    Ok(o)
}

pub(crate) fn gzip(d: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(d).expect("write to memory");
    e.finish().expect("write to memory")
}

impl Database {
    pub fn open(data: &[u8], key: &CompositeKey) -> Result<Database, Error> {
        let mut c = Cur::new(data);
        if c.u32()? != SIG1 || c.u32()? != SIG2 {
            return Err(Error::format("this is not a KDBX 3/4 file"));
        }
        let minor = c.u16()?;
        let major = c.u16()?;
        if major != 3 && major != 4 {
            return Err(Error::Unsupported(format!("KDBX version {major}.{minor}")));
        }
        let mut h = Header {
            major,
            minor,
            cipher: [0; 16],
            compression: 0,
            transform_rounds: 0,
            kdf: VarDict::default(),
            comment: None,
            public_custom_data: None,
            master_seed: vec![],
            transform_seed: vec![],
            iv: vec![],
            stream_start: vec![],
        };
        let (mut stream_key, mut stream_id) = (Vec::new(), 0u32);
        loop {
            let id = c.u8()?;
            let len = if major >= 4 { c.u32()? as usize } else { c.u16()? as usize };
            let f = c.take(len)?;
            match id {
                0 => break,
                1 => h.comment = Some(f.to_vec()),
                2 => h.cipher = f.try_into().map_err(|_| Error::format("bad cipher id"))?,
                3 => h.compression = u32::from_le_bytes(f.try_into().map_err(|_| Error::format("bad compression flag"))?),
                4 => h.master_seed = f.to_vec(),
                5 => h.transform_seed = f.to_vec(),
                6 => h.transform_rounds = u64::from_le_bytes(f.try_into().map_err(|_| Error::format("bad transform rounds"))?),
                7 => h.iv = f.to_vec(),
                8 => stream_key = f.to_vec(),
                9 => h.stream_start = f.to_vec(),
                10 => stream_id = u32::from_le_bytes(f.try_into().map_err(|_| Error::format("bad stream id"))?),
                11 => h.kdf = VarDict::parse(f)?,
                12 => h.public_custom_data = Some(f.to_vec()),
                _ => {} // unknown header fields are ignored, as KeePass does
            }
        }
        if h.master_seed.len() != 32 {
            return Err(Error::format("bad master seed"));
        }
        let header_bytes = &data[..c.p];
        let transformed = Kdf::from_header(&h)?.transform(&key.raw())?;
        let cipher_key = sha256(&[&h.master_seed, &transformed]);

        let (xml_bytes, binaries);
        if major >= 4 {
            let stored_sha = c.take(32)?;
            let stored_hmac = c.take(32)?;
            if sha256(&[header_bytes]) != stored_sha {
                return Err(Error::format("header checksum mismatch"));
            }
            let hmac_base = sha512(&[&h.master_seed, &transformed, &[1]]);
            let hk = sha512(&[&u64::MAX.to_le_bytes(), &hmac_base]);
            if !crypto::hmac_sha256_verify(&hk, &[header_bytes], stored_hmac) {
                return Err(Error::WrongKey);
            }
            let mut enc = Vec::new();
            for index in 0u64.. {
                let tag = c.take(32)?;
                let len = c.u32()? as usize;
                let block = c.take(len)?;
                let bk = sha512(&[&index.to_le_bytes(), &hmac_base]);
                if !crypto::hmac_sha256_verify(&bk, &[&index.to_le_bytes(), &(len as u32).to_le_bytes(), block], tag) {
                    return Err(Error::format("data block checksum mismatch (file is damaged)"));
                }
                if len == 0 {
                    break;
                }
                enc.extend_from_slice(block);
            }
            let mut plain = crypto::payload_decrypt(&h.cipher, &cipher_key, &h.iv, &enc)?;
            if h.compression == 1 {
                plain = gunzip(&plain)?;
            }
            // Inner header: stream cipher settings and attachments.
            let mut ic = Cur::new(&plain);
            let mut bins = Vec::new();
            loop {
                let id = ic.u8()?;
                let len = ic.u32()? as usize;
                let f = ic.take(len)?;
                match id {
                    0 => break,
                    1 => stream_id = u32::from_le_bytes(f.try_into().map_err(|_| Error::format("bad stream id"))?),
                    2 => stream_key = f.to_vec(),
                    3 if !f.is_empty() => bins.push((f[0], f[1..].to_vec())),
                    _ => {}
                }
            }
            xml_bytes = plain[ic.p..].to_vec();
            binaries = bins;
        } else {
            let plain = crypto::payload_decrypt(&h.cipher, &cipher_key, &h.iv, &data[c.p..])?;
            if plain.len() < 32 || plain[..32] != h.stream_start[..] {
                return Err(Error::WrongKey);
            }
            let mut bc = Cur::new(&plain[32..]);
            let mut joined = Vec::new();
            loop {
                let _index = bc.u32()?;
                let hash = bc.take(32)?;
                let len = bc.u32()? as usize;
                if len == 0 {
                    break;
                }
                let block = bc.take(len)?;
                if sha256(&[block]) != hash {
                    return Err(Error::format("data block checksum mismatch (file is damaged)"));
                }
                joined.extend_from_slice(block);
            }
            xml_bytes = if h.compression == 1 { gunzip(&joined)? } else { joined };
            binaries = Vec::new();
        }

        let mut xml = xml::parse(&xml_bytes)?;
        if xml.name != "KeePassFile" {
            return Err(Error::format("no KeePassFile element"));
        }
        if major < 4 {
            if let Some(stored) = xml.child("Meta").map(|m| m.child_text("HeaderHash")).filter(|s| !s.is_empty()) {
                if b64_decode(stored).as_deref() != Some(&sha256(&[header_bytes])[..]) {
                    return Err(Error::format("header checksum mismatch"));
                }
            }
        }
        let mut stream = InnerStream::new(stream_id, &stream_key)?;
        let mut bad = false;
        xml.walk_mut(&mut |e| {
            if e.attr("Protected") == Some("True") && e.children.is_empty() {
                match b64_decode(&e.text).map(|mut b| {
                    stream.apply(&mut b);
                    b
                }) {
                    Some(b) => match String::from_utf8(b) {
                        Ok(s) => e.text = s,
                        // Binary data (a KDBX 3 attachment): keep it as base64 and remember that.
                        Err(b) => {
                            e.text = b64_encode(b.as_bytes());
                            e.set_attr("Protected", PROTECTED_RAW);
                        }
                    },
                    None => bad = true,
                }
            }
        });
        if bad {
            return Err(Error::format("cannot decode a protected value"));
        }
        Ok(Database { header: h, xml, binaries, inner_stream_id: stream_id })
    }

    /// Encrypt the database. All seeds, IVs and the protected-value stream key are
    /// replaced with new random values, as KeePass does on every save.
    /// Argon2 cost for a new database (KDBX 4 only): memory in bytes and passes.
    pub fn set_argon2_cost(&mut self, memory_bytes: u64, iterations: u64) {
        for (name, value) in [("M", memory_bytes), ("I", iterations)] {
            if let Some(e) = self.header.kdf.0.iter_mut().find(|e| e.0 == name) {
                e.2 = value.to_le_bytes().to_vec();
            }
        }
    }

    pub fn to_bytes(&self, key: &CompositeKey) -> Result<Vec<u8>, Error> {
        let mut h = self.header.clone();
        let v4 = h.major >= 4;
        h.master_seed = crypto::random(32);
        h.iv = crypto::random(if h.cipher == crypto::CIPHER_CHACHA20 { 12 } else { 16 });
        if v4 {
            let n = h.kdf.bytes("S").map_or(32, |s| s.len());
            h.kdf.set_bytes("S", crypto::random(n));
        } else {
            h.transform_seed = crypto::random(32);
            h.stream_start = crypto::random(32);
        }
        let stream_key = crypto::random(if self.inner_stream_id == 3 { 64 } else { 32 });

        let mut hb = Vec::new();
        hb.extend(SIG1.to_le_bytes());
        hb.extend(SIG2.to_le_bytes());
        hb.extend(h.minor.to_le_bytes());
        hb.extend(h.major.to_le_bytes());
        let mut field = |id: u8, d: &[u8]| {
            hb.push(id);
            if v4 {
                hb.extend((d.len() as u32).to_le_bytes());
            } else {
                hb.extend((d.len() as u16).to_le_bytes());
            }
            hb.extend(d);
        };
        if let Some(c) = &h.comment {
            field(1, c);
        }
        field(2, &h.cipher);
        field(3, &h.compression.to_le_bytes());
        field(4, &h.master_seed);
        if v4 {
            field(11, &h.kdf.serialize());
            field(7, &h.iv);
            if let Some(p) = &h.public_custom_data {
                field(12, p);
            }
        } else {
            field(5, &h.transform_seed);
            field(6, &h.transform_rounds.to_le_bytes());
            field(7, &h.iv);
            field(8, &stream_key);
            field(9, &h.stream_start);
            field(10, &self.inner_stream_id.to_le_bytes());
        }
        field(0, b"\r\n\r\n");

        let transformed = Kdf::from_header(&h)?.transform(&key.raw())?;
        let cipher_key = sha256(&[&h.master_seed, &transformed]);

        let mut xml = self.xml.clone();
        if !v4 {
            if let Some(meta) = xml.child_mut("Meta") {
                match meta.child_mut("HeaderHash") {
                    Some(e) => e.text = b64_encode(&sha256(&[&hb])),
                    None => meta.children.insert(0, Element::leaf("HeaderHash", &b64_encode(&sha256(&[&hb])))),
                }
            }
        }
        let mut stream = InnerStream::new(self.inner_stream_id, &stream_key)?;
        xml.walk_mut(&mut |e| {
            let raw = e.attr("Protected") == Some(PROTECTED_RAW);
            if (raw || e.attr("Protected") == Some("True")) && e.children.is_empty() {
                let mut b = if raw { b64_decode(&e.text).unwrap_or_default() } else { e.text.clone().into_bytes() };
                stream.apply(&mut b);
                e.text = b64_encode(&b);
                e.set_attr("Protected", "True");
            }
        });
        let xml_bytes = xml::serialize(&xml);

        if v4 {
            let mut plain = Vec::new();
            let mut ih = |id: u8, d: &[u8]| {
                plain.push(id);
                plain.extend((d.len() as u32).to_le_bytes());
                plain.extend(d);
            };
            ih(1, &self.inner_stream_id.to_le_bytes());
            ih(2, &stream_key);
            for (flags, d) in &self.binaries {
                let mut v = vec![*flags];
                v.extend(d);
                ih(3, &v);
            }
            ih(0, &[]);
            plain.extend(xml_bytes);
            if h.compression == 1 {
                plain = gzip(&plain);
            }
            let enc = crypto::payload_encrypt(&h.cipher, &cipher_key, &h.iv, &plain)?;

            let hmac_base = sha512(&[&h.master_seed, &transformed, &[1]]);
            let hk = sha512(&[&u64::MAX.to_le_bytes(), &hmac_base]);
            let mut out = hb.clone();
            out.extend(sha256(&[&hb]));
            out.extend(crypto::hmac_sha256(&hk, &[&hb]));
            let mut blocks: Vec<&[u8]> = enc.chunks(BLOCK_SIZE).collect();
            blocks.push(&[]);
            for (i, b) in blocks.iter().enumerate() {
                let idx = (i as u64).to_le_bytes();
                let len = (b.len() as u32).to_le_bytes();
                let bk = sha512(&[&idx, &hmac_base]);
                out.extend(crypto::hmac_sha256(&bk, &[&idx, &len, b]));
                out.extend(len);
                out.extend(*b);
            }
            Ok(out)
        } else {
            let body = if h.compression == 1 { gzip(&xml_bytes) } else { xml_bytes };
            let mut plain = h.stream_start.clone();
            let mut blocks: Vec<&[u8]> = body.chunks(BLOCK_SIZE).collect();
            let zero = [0u8; 0];
            blocks.push(&zero);
            for (i, b) in blocks.iter().enumerate() {
                plain.extend((i as u32).to_le_bytes());
                if b.is_empty() {
                    plain.extend([0u8; 32]);
                } else {
                    plain.extend(sha256(&[b]));
                }
                plain.extend((b.len() as u32).to_le_bytes());
                plain.extend(*b);
            }
            let mut out = hb;
            out.extend(crypto::payload_encrypt(&h.cipher, &cipher_key, &h.iv, &plain)?);
            Ok(out)
        }
    }

    /// Encrypt the database, then open the result again and compare it with the database.
    pub fn to_checked_bytes(&self, key: &CompositeKey) -> Result<Vec<u8>, Error> {
        let bytes = self.to_bytes(key)?;
        let back = Database::open(&bytes, key)?;
        let strip = |d: &Database| {
            let mut x = d.xml.clone();
            if let Some(m) = x.child_mut("Meta") {
                m.children.retain(|c| c.name != "HeaderHash");
            }
            x
        };
        if strip(&back) != strip(self) || back.binaries != self.binaries {
            return Err(Error::format("the saved data does not match the database; nothing was written"));
        }
        Ok(bytes)
    }

    /// Write the database to `path`. The old file is touched only after the check of
    /// [`Database::to_checked_bytes`]; it is kept as `<name>.bak`.
    pub fn save_to(&self, key: &CompositeKey, path: &std::path::Path) -> Result<(), Error> {
        write_file_safely(path, &self.to_checked_bytes(key)?)
    }

    /// A new, empty database. KDBX 4 uses AES-256 and Argon2d, KDBX 3 uses AES-256 and AES-KDF.
    pub fn new(major: u16, name: &str) -> Database {
        let uuid = || b64_encode(&crypto::random(16));
        let mut meta = Element::new("Meta");
        meta.children.push(Element::leaf("Generator", "KiPass"));
        meta.children.push(Element::leaf("DatabaseName", name));
        let mut root_group = Element::new("Group");
        root_group.children.push(Element::leaf("UUID", &uuid()));
        root_group.children.push(Element::leaf("Name", name));
        root_group.children.push(Element::leaf("IconID", "48"));
        let mut root = Element::new("Root");
        root.children.push(root_group);
        let mut xml = Element::new("KeePassFile");
        xml.children.push(meta);
        xml.children.push(root);

        let u64e = |n: &str, v: u64| (n.to_string(), 0x05u8, v.to_le_bytes().to_vec());
        let kdf = if major >= 4 {
            VarDict(vec![
                ("$UUID".into(), 0x42, KDF_ARGON2D.to_vec()),
                ("S".into(), 0x42, crypto::random(32)),
                ("P".into(), 0x04, 2u32.to_le_bytes().to_vec()),
                u64e("M", 16 << 20),
                u64e("I", 2),
                ("V".into(), 0x04, 0x13u32.to_le_bytes().to_vec()),
            ])
        } else {
            VarDict::default()
        };
        Database {
            header: Header {
                major,
                minor: if major >= 4 { 0 } else { 1 },
                cipher: crypto::CIPHER_AES256,
                compression: 1,
                transform_rounds: 60_000,
                kdf,
                comment: None,
                public_custom_data: None,
                master_seed: vec![],
                transform_seed: crypto::random(32),
                iv: vec![],
                stream_start: vec![],
            },
            xml,
            binaries: vec![],
            inner_stream_id: if major >= 4 { 3 } else { 2 },
        }
    }
}

/// Save without risking the existing file: write a temporary file next to it,
/// flush it to disk, keep the previous version as `<name>.bak`, then rename.
pub fn write_file_safely(path: &std::path::Path, data: &[u8]) -> Result<(), Error> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp);
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    if path.exists() {
        let mut bak = path.as_os_str().to_owned();
        bak.push(".bak");
        std::fs::copy(path, bak)?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}
