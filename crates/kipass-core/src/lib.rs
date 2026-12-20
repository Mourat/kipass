//! The open database, kept in native memory. The app gets names and non-secret fields
//! as JSON and asks for each protected value by itself, only when it is needed.

#[cfg(feature = "ffi")]
pub mod ffi;
#[cfg(feature = "ffi")]
uniffi::setup_scaffolding!();

use kdbx::search::{Matcher, Query};
use kdbx::{otp::Totp, CompositeKey, Database, Entry, Error, Group};
use serde_json::{json, Value};

pub struct Vault {
    db: Database,
    root: Group,
    key: CompositeKey,
}

impl Vault {
    pub fn open(data: &[u8], password: Option<&str>, key_file: Option<&[u8]>) -> Result<Vault, Error> {
        Vault::open_with(data, CompositeKey::new(password, key_file)?)
    }

    /// Opens with a key from [`Vault::key`].
    pub fn open_saved(data: &[u8], key: &[u8]) -> Result<Vault, Error> {
        Vault::open_with(data, CompositeKey::from_bytes(key)?)
    }

    fn open_with(data: &[u8], key: CompositeKey) -> Result<Vault, Error> {
        let db = Database::open(data, &key)?;
        let root = db.root_group().ok_or_else(|| Error::Format("no root group".into()))?;
        Ok(Vault { db, root, key })
    }

    /// The key of this database, for the PIN and fingerprint unlock. As secret as the master password.
    pub fn key(&self) -> Vec<u8> {
        self.key.to_bytes()
    }

    /// Groups and entries without any protected value.
    pub fn tree(&self) -> Value {
        // Icons of the KiPass set by id; the app draws them itself instead of their pictures.
        let icons: serde_json::Map<String, Value> = custom_icons(&self.db)
            .filter(|i| i.child_text("Name").starts_with(OWN_ICON))
            .map(|i| (i.child_text("UUID").to_string(), Value::from(&i.child_text("Name")[OWN_ICON.len()..])))
            .collect();
        json!({ "name": self.db.name(), "bin": self.db.recycle_bin(), "root": group_json(&self.root), "icons": icons })
    }

    /// Ids of the entries that match the quick search, as in KiPass for Linux. The recycle bin is left out.
    pub fn search(&self, text: &str, now: i64) -> Vec<String> {
        let Ok(m) = Matcher::new(&Query { text: text.into(), ..Query::default() }) else { return vec![] };
        let mut found = vec![];
        self.walk(&self.root, &mut |g, e| {
            if m.matches(e, &g.name, now) {
                found.push(e.uuid.clone());
            }
        });
        found
    }

    pub fn entry(&self, uuid: &str) -> Option<Value> {
        let (path, e) = find(&self.root, uuid, &mut vec![])?;
        let fields: Vec<Value> = e
            .fields
            .iter()
            .map(|f| {
                // Keys that hold one-time code secrets are secret even when a program stored them unprotected.
                let secret = f.protected || f.key == "Password" || f.key == "otp" || f.key.starts_with("TimeOtp-Secret") || f.key.starts_with("HmacOtp-Secret");
                json!({ "key": f.key, "secret": secret, "empty": f.value.is_empty(), "value": if secret { "" } else { &f.value } })
            })
            .collect();
        Some(json!({
            "id": e.uuid, "path": path, "fields": fields, "tags": e.tags, "attachments": e.attachments,
            "created": e.created, "modified": e.modified, "expiry": e.expiry.filter(|_| e.expires),
            "totp": Totp::from_entry(e).is_some(),
        }))
    }

    pub fn value(&self, uuid: &str, key: &str) -> Option<&str> {
        Some(find(&self.root, uuid, &mut vec![])?.1.field(key))
    }

    /// One-time code, seconds left and period.
    pub fn totp(&self, uuid: &str, now: i64) -> Option<(String, u64, u64)> {
        let t = Totp::from_entry(find(&self.root, uuid, &mut vec![])?.1)?;
        Some((t.code(now), t.seconds_left(now), t.period))
    }

    pub fn icon(&self, uuid: &str) -> Option<Vec<u8>> {
        self.db.custom_icon_png(uuid)
    }

    fn walk<'a>(&'a self, g: &'a Group, f: &mut impl FnMut(&'a Group, &'a Entry)) {
        if self.db.recycle_bin() == Some(g.uuid.as_str()) {
            return;
        }
        g.entries.iter().for_each(|e| f(g, e));
        g.groups.iter().for_each(|c| self.walk(c, f));
    }
}

/// The database `data` with the entry in the group `home` and also listed in the groups `others`.
/// A KeePass entry has one group only, so the others are written as tags with the names of the groups.
/// Tags that are not the name of a group stay.
pub fn set_groups(data: &[u8], key: &[u8], entry: &str, home: &str, others: &[&str], now: i64) -> Result<Vec<u8>, Error> {
    let gone = || Error::Format("the entry or group is not in the file any more".into());
    let key = CompositeKey::from_bytes(key)?;
    let mut db = Database::open(data, &key)?;
    let root = db.root_group().ok_or_else(gone)?;
    let mut groups = vec![];
    list(&root, &mut groups);
    let names = |uuid: &str| groups.iter().find(|g| g.uuid == uuid).map(|g| tag(&g.name)).ok_or_else(gone);
    let mut e = find(&root, entry, &mut vec![]).ok_or_else(gone)?.1.clone();
    e.tags.retain(|t| !groups.iter().any(|g| tag(&g.name) == *t));
    for other in others {
        let t = names(other)?;
        if other != &home && !e.tags.contains(&t) {
            e.tags.push(t);
        }
    }
    db.update_entry(&e, now)?;
    db.move_entry(entry, home, now)?;
    db.to_checked_bytes(&key)
}

/// The database `data` with an entry saved from the editor. `edit` is JSON:
/// `{"id": null or the entry, "group": where a new entry goes, "fields": [{"key", "value", "secret"}],
///   "icon": standard icon number, "custom": null to drop a custom icon or {"name", "png" in base64} for one of the KiPass set,
///   "expiry": null or Unix seconds,
///   "attachments": [{"name", "data": null to keep the current file of that name, or base64}]}`.
/// Only "fields" is required. The fields replace all fields of the entry; the old version goes to its history.
pub fn save_entry(data: &[u8], key: &[u8], edit: &str, now: i64) -> Result<Vec<u8>, Error> {
    let bad = |what: &str| Error::Format(format!("bad entry: {what}"));
    let edit: Value = serde_json::from_str(edit).map_err(|e| bad(&e.to_string()))?;
    let key = CompositeKey::from_bytes(key)?;
    let mut db = Database::open(data, &key)?;
    let custom = custom_choice(&mut db, &edit)?;
    let standard = db.new_entry();
    let mut fields = vec![];
    for f in edit["fields"].as_array().ok_or_else(|| bad("fields"))? {
        let name = f["key"].as_str().ok_or_else(|| bad("key"))?.trim();
        let value = f["value"].as_str().ok_or_else(|| bad("value"))?;
        if name.is_empty() || fields.iter().any(|x: &kdbx::Field| x.key == name) {
            continue;
        }
        let protected = f["secret"].as_bool().unwrap_or(false) || standard.fields.iter().any(|s| s.key == name && s.protected);
        fields.push(kdbx::Field { key: name.to_string(), value: value.to_string(), protected });
    }
    let attachments = match edit.get("attachments").filter(|a| !a.is_null()) {
        None => None,
        Some(list) => Some(
            list.as_array()
                .ok_or_else(|| bad("attachments"))?
                .iter()
                .map(|a| {
                    let name = a["name"].as_str().ok_or_else(|| bad("attachment name"))?.to_string();
                    let data = match a["data"].as_str() {
                        Some(b) => Some(base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b).map_err(|_| bad("attachment data"))?),
                        None => None,
                    };
                    Ok((name, data))
                })
                .collect::<Result<Vec<_>, Error>>()?,
        ),
    };
    let set = |e: &mut Entry| {
        e.fields = fields.clone();
        if let Some(icon) = edit["icon"].as_u64().map(|i| i as u32).filter(|i| *i != e.icon_id) {
            e.icon_id = icon;
            e.custom_icon = None;
        }
        if let Some(c) = &custom {
            e.custom_icon = c.clone();
        }
        if let Some(v) = edit.get("expiry") {
            e.expires = !v.is_null();
            if let Some(t) = v.as_i64() {
                e.expiry = Some(t);
            }
        }
    };
    let id = match edit["id"].as_str() {
        Some(id) => {
            let root = db.root_group().ok_or_else(|| bad("no root"))?;
            let mut e = find(&root, id, &mut vec![]).ok_or_else(|| Error::Format("the entry is not in the file any more".into()))?.1.clone();
            set(&mut e);
            let changed = db.update_entry(&e, now)?;
            if let Some(list) = &attachments {
                // One history step for one save: the fields may have made it already.
                db.set_attachments(id, list, !changed, now)?;
            }
            return db.to_checked_bytes(&key);
        }
        None => {
            let mut e = Entry { ..standard };
            set(&mut e);
            db.add_entry(edit["group"].as_str().ok_or_else(|| bad("group"))?, &e, now)?
        }
    };
    if let Some(list) = attachments.filter(|l| !l.is_empty()) {
        db.set_attachments(&id, &list, false, now)?;
    }
    db.to_checked_bytes(&key)
}

/// The database `data` with an entry or a group moved to the recycle bin, which is made if needed.
pub fn delete(data: &[u8], key: &[u8], id: &str, group: bool, bin_name: &str, now: i64) -> Result<Vec<u8>, Error> {
    let key = CompositeKey::from_bytes(key)?;
    let mut db = Database::open(data, &key)?;
    if group { db.delete_group(id, now, bin_name)? } else { db.delete_entry(id, now, bin_name)? }
    db.to_checked_bytes(&key)
}

/// The database `data` with a new group named `name` in `parent`, or with the group `id` renamed.
/// `icon` is JSON as in `save_entry` ("icon" and "custom"); empty keeps the icon.
pub fn save_group(data: &[u8], key: &[u8], id: Option<&str>, parent: &str, name: &str, icon: &str, now: i64) -> Result<Vec<u8>, Error> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Format("a group needs a name".into()));
    }
    let icon: Value = if icon.is_empty() { Value::Null } else { serde_json::from_str(icon).map_err(|_| Error::Format("bad icon".into()))? };
    let key = CompositeKey::from_bytes(key)?;
    let mut db = Database::open(data, &key)?;
    let custom = custom_choice(&mut db, &icon)?;
    let id = match id {
        Some(id) => id.to_string(),
        // 48 is the folder icon of KeePass.
        None => db.add_group(parent, name, 48, "", now)?,
    };
    let root = db.root_group().ok_or_else(|| Error::Format("no root group".into()))?;
    let mut all = vec![];
    list(&root, &mut all);
    let g = all.into_iter().find(|g| g.uuid == id).ok_or_else(|| Error::Format("the group is not in the file any more".into()))?;
    let number = icon["icon"].as_u64().map_or(g.icon_id, |n| n as u32);
    let custom = custom.unwrap_or_else(|| g.custom_icon.clone());
    db.update_group(&id, name, number, custom.as_deref(), &g.notes, now)?;
    db.to_checked_bytes(&key)
}

impl Vault {
    /// The file attached to an entry.
    pub fn attachment(&self, uuid: &str, name: &str) -> Option<Vec<u8>> {
        self.db.attachment(uuid, name)
    }
}

/// KeePass 2 fields for one-time codes from an `otpauth://totp/` address or a bare base32 key,
/// as they are shown under a QR code or a "key" link. None when the text is neither.
pub fn otp_fields(text: &str) -> Option<Vec<(&'static str, String)>> {
    let text = text.trim();
    let t = if text.starts_with("otpauth://") {
        Totp::from_uri(text)?
    } else {
        Totp { secret: kdbx::otp::base32_decode(text).filter(|s| s.len() >= 10)?, digits: 6, period: 30, algo: kdbx::otp::Algo::Sha1 }
    };
    Some(t.to_fields())
}

/// One account from the export of Google Authenticator: title, user name and code fields.
pub struct Account {
    pub title: String,
    pub user: String,
    pub fields: Vec<(&'static str, String)>,
}

/// The time-based accounts in an `otpauth-migration://offline?data=…` address from the export
/// QR codes of Google Authenticator, and how many counter-based ones were left out.
pub fn migration(uri: &str) -> Option<(Vec<Account>, usize)> {
    let data = uri.trim().strip_prefix("otpauth-migration://offline?")?.split('&').find_map(|p| p.strip_prefix("data="))?;
    let data = percent_decode(data);
    let data = base64::Engine::decode(&base64::engine::general_purpose::STANDARD_NO_PAD, data.trim_end_matches('=')).ok()?;
    let (mut found, mut skipped) = (vec![], 0);
    for (field, value) in protobuf(&data)? {
        let Proto::Bytes(params) = value else { continue };
        if field != 1 {
            continue;
        }
        let (mut secret, mut name, mut issuer, mut algo, mut digits, mut kind) = (vec![], String::new(), String::new(), 0, 0, 0);
        for (f, v) in protobuf(params)? {
            match (f, v) {
                (1, Proto::Bytes(b)) => secret = b.to_vec(),
                (2, Proto::Bytes(b)) => name = String::from_utf8_lossy(b).into_owned(),
                (3, Proto::Bytes(b)) => issuer = String::from_utf8_lossy(b).into_owned(),
                (4, Proto::Int(n)) => algo = n,
                (5, Proto::Int(n)) => digits = n,
                (6, Proto::Int(n)) => kind = n,
                _ => {}
            }
        }
        // Type 1 is a counter (HOTP), which KeePass keeps in other fields; 0 and 2 are time based.
        if kind == 1 || secret.is_empty() {
            skipped += 1;
            continue;
        }
        let algo = match algo {
            2 => kdbx::otp::Algo::Sha256,
            3 => kdbx::otp::Algo::Sha512,
            _ => kdbx::otp::Algo::Sha1,
        };
        let fields = Totp { secret, digits: if digits == 2 { 8 } else { 6 }, period: 30, algo }.to_fields();
        // Names are often "Issuer:user".
        let user = name.split_once(':').map(|(_, u)| u.trim().to_string()).unwrap_or(name.clone());
        let title = if issuer.is_empty() { name.split_once(':').map(|(i, _)| i.trim().to_string()).unwrap_or(name) } else { issuer };
        found.push(Account { title, user, fields });
    }
    Some((found, skipped))
}

/// The database `data` with an entry for every account of a Google Authenticator export in `group`.
pub fn import_codes(data: &[u8], key: &[u8], group: &str, uri: &str, now: i64) -> Result<Vec<u8>, Error> {
    let (accounts, _) = migration(uri).ok_or_else(|| Error::Format("not an export of Google Authenticator".into()))?;
    let key = CompositeKey::from_bytes(key)?;
    let mut db = Database::open(data, &key)?;
    for a in accounts {
        let mut e = db.new_entry();
        for f in &mut e.fields {
            match f.key.as_str() {
                "Title" => f.value = a.title.clone(),
                "UserName" => f.value = a.user.clone(),
                _ => {}
            }
        }
        for (k, v) in a.fields {
            e.fields.push(kdbx::Field { key: k.into(), value: v, protected: k == "TimeOtp-Secret-Base32" });
        }
        db.add_entry(group, &e, now)?;
    }
    db.to_checked_bytes(&key)
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(n) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(n);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

enum Proto<'a> {
    Int(u64),
    Bytes(&'a [u8]),
}

/// The fields of one protocol buffers message: number and value. None if it is cut short.
fn protobuf(mut b: &[u8]) -> Option<Vec<(u64, Proto<'_>)>> {
    fn varint(b: &mut &[u8]) -> Option<u64> {
        let mut n = 0u64;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = b.split_first()?;
            *b = rest;
            n |= ((byte & 0x7f) as u64) << shift;
            if byte & 0x80 == 0 {
                return Some(n);
            }
        }
        None
    }
    let mut out = vec![];
    while !b.is_empty() {
        let tag = varint(&mut b)?;
        let value = match tag & 7 {
            0 => Proto::Int(varint(&mut b)?),
            2 => {
                let len = varint(&mut b)? as usize;
                if len > b.len() {
                    return None;
                }
                let (v, rest) = b.split_at(len);
                b = rest;
                Proto::Bytes(v)
            }
            1 => {
                b = b.get(8..)?;
                continue;
            }
            5 => {
                b = b.get(4..)?;
                continue;
            }
            _ => return None,
        };
        out.push((tag >> 3, value));
    }
    Some(out)
}

/// A new random password: 20 letters and digits, without look-alike characters.
/// A new password. `options` is JSON with the names of `kdbx::generator::Options`; missing names keep
/// their defaults. None when no character is allowed.
pub fn generate(options: &str) -> Option<String> {
    let v: Value = serde_json::from_str(options).unwrap_or(Value::Null);
    let mut o = kdbx::generator::Options::default();
    let flag = |name: &str, d: bool| v[name].as_bool().unwrap_or(d);
    o.length = v["length"].as_u64().map_or(o.length, |n| n.clamp(1, 1024) as usize);
    o.upper = flag("upper", o.upper);
    o.lower = flag("lower", o.lower);
    o.digits = flag("digits", o.digits);
    o.minus = flag("minus", o.minus);
    o.underline = flag("underline", o.underline);
    o.space = flag("space", o.space);
    o.special = flag("special", o.special);
    o.brackets = flag("brackets", o.brackets);
    o.exclude_lookalike = flag("exclude_lookalike", o.exclude_lookalike);
    o.unique = flag("unique", o.unique);
    o.custom = v["custom"].as_str().unwrap_or_default().to_string();
    o.exclude = v["exclude"].as_str().unwrap_or_default().to_string();
    kdbx::generator::generate(&o).ok()
}

/// Rough strength of a password in bits from its length and character classes, as in KiPass for Linux.
pub fn quality(p: &str) -> u32 {
    let has = |f: fn(char) -> bool| p.chars().any(f);
    let pool: f64 = [
        (has(|c| c.is_ascii_lowercase()), 26.0),
        (has(|c| c.is_ascii_uppercase()), 26.0),
        (has(|c| c.is_ascii_digit()), 10.0),
        (has(|c| c.is_ascii_punctuation() || c == ' '), 33.0),
        (has(|c| !c.is_ascii()), 100.0),
    ]
    .iter()
    .filter(|(on, _)| *on)
    .map(|(_, n)| n)
    .sum();
    if pool == 0.0 { 0 } else { (p.chars().count() as f64 * pool.log2()) as u32 }
}

/// The key bytes for a master password and an optional key file.
pub fn make_key(password: &str, key_file: Option<&[u8]>) -> Result<Vec<u8>, Error> {
    Ok(CompositeKey::new(Some(password), key_file)?.to_bytes())
}

/// The database `data` encrypted with `new_key` instead of `key`.
pub fn change_key(data: &[u8], key: &[u8], new_key: &[u8], now: i64) -> Result<Vec<u8>, Error> {
    let mut db = Database::open(data, &CompositeKey::from_bytes(key)?)?;
    db.touch_master_key(now);
    db.to_checked_bytes(&CompositeKey::from_bytes(new_key)?)
}

/// A new, empty KDBX 4 database.
pub fn create(name: &str, password: &str) -> Result<Vec<u8>, Error> {
    Database::new(4, name).to_checked_bytes(&CompositeKey::new(Some(password), None)?)
}

/// A new, empty agents' database with a light key derivation, and the generated code that opens it.
pub fn create_agents() -> Result<(Vec<u8>, String), Error> {
    kdbx::agents::create_agents_database()
}

/// The database `data` with a copy of the entry next to it.
pub fn duplicate(data: &[u8], key: &[u8], id: &str, suffix: &str, now: i64) -> Result<Vec<u8>, Error> {
    let key = CompositeKey::from_bytes(key)?;
    let mut db = Database::open(data, &key)?;
    db.duplicate_entry(id, now, suffix)?;
    db.to_checked_bytes(&key)
}

/// The database `data` with the entry moved to the group `target`, for example out of the recycle bin.
pub fn move_entry(data: &[u8], key: &[u8], id: &str, target: &str, now: i64) -> Result<Vec<u8>, Error> {
    let key = CompositeKey::from_bytes(key)?;
    let mut db = Database::open(data, &key)?;
    db.move_entry(id, target, now)?;
    db.to_checked_bytes(&key)
}

/// The database `data` with everything in the recycle bin deleted for good.
pub fn empty_bin(data: &[u8], key: &[u8], now: i64) -> Result<Vec<u8>, Error> {
    let key = CompositeKey::from_bytes(key)?;
    let mut db = Database::open(data, &key)?;
    let bin = db.recycle_bin().map(str::to_string);
    let mut all = vec![];
    let root = db.root_group().ok_or_else(|| Error::Format("no root group".into()))?;
    list(&root, &mut all);
    if let Some(b) = all.iter().find(|g| Some(&g.uuid) == bin.as_ref()) {
        // Items in the bin are deleted for good, not moved again.
        for e in &b.entries {
            db.delete_entry(&e.uuid, now, "")?;
        }
        for g in &b.groups {
            db.delete_group(&g.uuid, now, "")?;
        }
    }
    db.to_checked_bytes(&key)
}

/// The database `data` with the fields, icon, tags and expiry of the older version `index`
/// (as `Vault::history` lists it) put back into the entry. Attachments stay as they are.
pub fn restore(data: &[u8], key: &[u8], id: &str, index: usize, now: i64) -> Result<Vec<u8>, Error> {
    let gone = || Error::Format("the entry or its version is not in the file any more".into());
    let key = CompositeKey::from_bytes(key)?;
    let mut db = Database::open(data, &key)?;
    let mut old = db.entry_history(id);
    old.reverse();
    let v = old.get(index).ok_or_else(gone)?;
    let root = db.root_group().ok_or_else(gone)?;
    let mut e = find(&root, id, &mut vec![]).ok_or_else(gone)?.1.clone();
    e.fields = v.fields.clone();
    e.icon_id = v.icon_id;
    e.custom_icon = v.custom_icon.clone();
    e.tags = v.tags.clone();
    e.expires = v.expires;
    e.expiry = v.expiry;
    db.update_entry(&e, now)?;
    db.to_checked_bytes(&key)
}

impl Vault {
    /// Older versions of an entry, newest first: when each was saved and what it showed.
    pub fn history(&self, uuid: &str) -> Value {
        let now = find(&self.root, uuid, &mut vec![]).map(|(_, e)| e.field("Password").to_string()).unwrap_or_default();
        let list: Vec<Value> = self
            .db
            .entry_history(uuid)
            .iter()
            .rev()
            .map(|v| json!({ "modified": v.modified, "title": v.field("Title"), "user": v.field("UserName"), "url": v.field("URL"),
                "samePassword": v.field("Password") == now }))
            .collect();
        Value::Array(list)
    }
}

/// Names of the icons of the KiPass set start with this; the rest is the name of the symbol.
const OWN_ICON: &str = "kipass:";

fn custom_icons(db: &Database) -> impl Iterator<Item = &kdbx::xml::Element> {
    db.xml.child("Meta").and_then(|m| m.child("CustomIcons")).into_iter().flat_map(|c| c.children_named("Icon"))
}

/// The id of the icon `name` of the KiPass set. A missing one is added with its PNG picture, which
/// KeePass shows; the id comes from the name, so the same icon has the same id in every database.
fn own_icon(db: &mut Database, icon: &Value) -> Result<String, Error> {
    let bad = || Error::Format("bad icon".into());
    let name = format!("{OWN_ICON}{}", icon["name"].as_str().ok_or_else(bad)?);
    if let Some(i) = custom_icons(db).find(|i| i.child_text("Name") == name) {
        return Ok(i.child_text("UUID").to_string());
    }
    let b64 = &base64::engine::general_purpose::STANDARD;
    let png = base64::Engine::decode(b64, icon["png"].as_str().ok_or_else(bad)?).map_err(|_| bad())?;
    if !png.starts_with(b"\x89PNG") {
        return Err(bad());
    }
    let uuid = base64::Engine::encode(b64, &kdbx::sha256(&[name.as_bytes()])[..16]);
    let meta = db.xml.child_mut("Meta").ok_or_else(bad)?;
    if meta.child("CustomIcons").is_none() {
        meta.children.push(kdbx::xml::Element::new("CustomIcons"));
    }
    let mut el = kdbx::xml::Element::new("Icon");
    el.children.push(kdbx::xml::Element::leaf("UUID", &uuid));
    el.children.push(kdbx::xml::Element::leaf("Data", &base64::Engine::encode(b64, &png)));
    el.children.push(kdbx::xml::Element::leaf("Name", &name));
    meta.child_mut("CustomIcons").ok_or_else(bad)?.children.push(el);
    Ok(uuid)
}

/// What `"custom"` of an edit asks: None keeps the icon, Some(None) drops the custom one, Some(Some(id)) sets it.
fn custom_choice(db: &mut Database, edit: &Value) -> Result<Option<Option<String>>, Error> {
    match edit.get("custom") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(icon) => Ok(Some(Some(own_icon(db, icon)?))),
    }
}

/// The name of a group as a tag. Tags are separated by these two characters.
/// shortcut: groups with the same name share a tag, use ids in custom data if that matters.
fn tag(name: &str) -> String {
    name.replace([';', ','], " ").trim().to_string()
}

fn list<'a>(g: &'a Group, all: &mut Vec<&'a Group>) {
    all.push(g);
    g.groups.iter().for_each(|c| list(c, all));
}

fn group_json(g: &Group) -> Value {
    let entries: Vec<Value> = g
        .entries
        .iter()
        .map(|e| {
            json!({ "id": e.uuid, "title": e.field("Title"), "user": e.field("UserName"), "url": e.field("URL"), "icon": e.icon_id,
                "custom": e.custom_icon, "tags": e.tags, "expiry": e.expiry.filter(|_| e.expires), "totp": Totp::from_entry(e).is_some() })
        })
        .collect();
    json!({ "id": g.uuid, "name": g.name, "tag": tag(&g.name), "icon": g.icon_id, "custom": g.custom_icon,
        "groups": g.groups.iter().map(group_json).collect::<Vec<_>>(), "entries": entries })
}

/// The entry and the names of the groups above it, without the root.
fn find<'a>(g: &'a Group, uuid: &str, path: &mut Vec<&'a str>) -> Option<(Vec<&'a str>, &'a Entry)> {
    if let Some(e) = g.entries.iter().find(|e| e.uuid == uuid) {
        return Some((path.clone(), e));
    }
    for c in &g.groups {
        path.push(&c.name);
        if let Some(r) = find(c, uuid, path) {
            return Some(r);
        }
        path.pop();
    }
    None
}
