//! The open database, kept in native memory. The app gets names and non-secret fields
//! as JSON and asks for each protected value by itself, only when it is needed.

mod jni_api;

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
        json!({ "name": self.db.name(), "bin": self.db.recycle_bin(), "root": group_json(&self.root) })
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
/// `{"id": null or the entry, "group": where a new entry goes, "fields": [{"key", "value", "secret"}]}`.
/// The fields replace all fields of the entry; the old version goes to its history.
pub fn save_entry(data: &[u8], key: &[u8], edit: &str, now: i64) -> Result<Vec<u8>, Error> {
    let bad = |what: &str| Error::Format(format!("bad entry: {what}"));
    let edit: Value = serde_json::from_str(edit).map_err(|e| bad(&e.to_string()))?;
    let key = CompositeKey::from_bytes(key)?;
    let mut db = Database::open(data, &key)?;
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
    match edit["id"].as_str() {
        Some(id) => {
            let root = db.root_group().ok_or_else(|| bad("no root"))?;
            let mut e = find(&root, id, &mut vec![]).ok_or_else(|| Error::Format("the entry is not in the file any more".into()))?.1.clone();
            e.fields = fields;
            db.update_entry(&e, now)?;
        }
        None => {
            let e = Entry { fields, ..standard };
            db.add_entry(edit["group"].as_str().ok_or_else(|| bad("group"))?, &e, now)?;
        }
    }
    db.to_checked_bytes(&key)
}

/// A new random password: 20 letters and digits, without look-alike characters.
pub fn generate() -> String {
    kdbx::generator::generate(&kdbx::generator::Options::default()).unwrap_or_default()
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
                "custom": e.custom_icon, "tags": e.tags, "expiry": e.expiry.filter(|_| e.expires) })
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
