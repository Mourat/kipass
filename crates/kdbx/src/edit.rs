//! Changing a database: entries, groups, recycle bin and entry history.
//!
//! Everything works on the XML tree, so data this program does not know about
//! (attachments, auto-type rules, custom data, plugin data) stays untouched.

use crate::model::entry_from;
use crate::xml::Element;
use crate::{b64_encode, crypto, Database, Entry, Error, Field};

const YEAR1_TO_1970: i64 = 62_135_596_800;
const NO_UUID: &str = "AAAAAAAAAAAAAAAAAAAAAA==";

fn new_uuid() -> String {
    b64_encode(&crypto::random(16))
}

/// Unix seconds to `2024-05-01T10:20:30Z`.
fn iso(t: i64) -> String {
    let (days, secs) = (t.div_euclid(86_400), t.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", secs / 3600, secs % 3600 / 60, secs % 60)
}

/// KDBX 4 stores times as base64 seconds since year 1, KDBX 3 as ISO 8601 text.
pub(crate) fn time_text(major: u16, t: i64) -> String {
    if major >= 4 {
        b64_encode(&(t + YEAR1_TO_1970).to_le_bytes())
    } else {
        iso(t)
    }
}

pub(crate) fn set_child(el: &mut Element, name: &str, text: &str) {
    match el.child_mut(name) {
        Some(c) => {
            c.text = text.into();
            c.children.clear();
        }
        None => el.children.push(Element::leaf(name, text)),
    }
}

fn string_el(f: &Field) -> Element {
    let mut s = Element::new("String");
    s.children.push(Element::leaf("Key", &f.key));
    s.children.push(value_el(f));
    s
}

fn value_el(f: &Field) -> Element {
    let mut v = Element::leaf("Value", &f.value);
    if f.protected {
        v.set_attr("Protected", "True");
    }
    v
}

fn times_el(major: u16, now: i64) -> Element {
    let t = time_text(major, now);
    let mut e = Element::new("Times");
    for n in ["CreationTime", "LastModificationTime", "LastAccessTime", "ExpiryTime"] {
        e.children.push(Element::leaf(n, &t));
    }
    e.children.push(Element::leaf("Expires", "False"));
    e.children.push(Element::leaf("UsageCount", "0"));
    e.children.push(Element::leaf("LocationChanged", &t));
    e
}

/// Write the editable parts of `e` into an `<Entry>` element.
fn apply_entry(el: &mut Element, e: &Entry, major: u16, now: i64) {
    set_child(el, "IconID", &e.icon_id.to_string());
    match &e.custom_icon {
        Some(u) => set_child(el, "CustomIconUUID", u),
        None => el.children.retain(|c| c.name != "CustomIconUUID"),
    }
    set_child(el, "ForegroundColor", &e.fg_color);
    set_child(el, "BackgroundColor", &e.bg_color);
    set_child(el, "OverrideURL", &e.override_url);
    set_child(el, "Tags", &e.tags.join(";"));

    // Update known strings, drop removed ones, append new ones.
    el.children.retain(|c| c.name != "String" || e.fields.iter().any(|f| f.key == c.child_text("Key")));
    for f in &e.fields {
        match el.children.iter_mut().find(|c| c.name == "String" && c.child_text("Key") == f.key) {
            Some(s) => {
                if let Some(v) = s.children.iter_mut().find(|c| c.name == "Value") {
                    *v = value_el(f);
                } else {
                    s.children.push(value_el(f));
                }
            }
            None => el.children.push(string_el(f)),
        }
    }

    if el.child("AutoType").is_none() {
        let mut at = Element::new("AutoType");
        at.children.push(Element::leaf("Enabled", "True"));
        at.children.push(Element::leaf("DataTransferObfuscation", "0"));
        el.children.push(at);
    }
    let at = el.child_mut("AutoType").expect("AutoType exists");
    set_child(at, "Enabled", if e.autotype_enabled { "True" } else { "False" });
    if e.autotype_sequence.is_empty() {
        at.children.retain(|c| c.name != "DefaultSequence");
    } else {
        set_child(at, "DefaultSequence", &e.autotype_sequence);
    }

    if el.child("Times").is_none() {
        el.children.push(times_el(major, now));
    }
    let times = el.child_mut("Times").expect("Times exists");
    set_child(times, "Expires", if e.expires { "True" } else { "False" });
    set_child(times, "ExpiryTime", &time_text(major, e.expiry.unwrap_or(now)));
    set_child(times, "LastModificationTime", &time_text(major, now));
    set_child(times, "LastAccessTime", &time_text(major, now));
}

/// Child indices leading from `g` to the first `name` element with this UUID.
/// Entry histories are not searched.
fn find_path(g: &Element, name: &str, uuid: &str) -> Option<Vec<usize>> {
    for (i, c) in g.children.iter().enumerate() {
        if c.name == name && c.child_text("UUID") == uuid {
            return Some(vec![i]);
        }
        if c.name == "Group" {
            if let Some(mut p) = find_path(c, name, uuid) {
                p.insert(0, i);
                return Some(p);
            }
        }
    }
    None
}

#[cfg(test)]
pub(crate) fn find_group_mut<'a>(db: &'a mut Database, uuid: &str) -> &'a mut Element {
    let root = db.xml.child_mut("Root").unwrap().child_mut("Group").unwrap();
    let p = find_path(root, "Group", uuid).unwrap();
    at_mut(root, &p)
}

pub(crate) fn find_entry<'a>(root: &'a Element, uuid: &str) -> Option<&'a Element> {
    find_path(root, "Entry", uuid).map(|p| at(root, &p))
}

pub(crate) fn find_entry_mut<'a>(root: &'a mut Element, uuid: &str) -> Option<&'a mut Element> {
    find_path(root, "Entry", uuid).map(|p| at_mut(root, &p))
}

/// Copy the entry (without its history) into its history, keeping at most `max_items` versions.
pub(crate) fn push_history(el: &mut Element, max_items: i64) {
    let mut snapshot = el.clone();
    snapshot.children.retain(|c| c.name != "History");
    if el.child("History").is_none() {
        el.children.push(Element::new("History"));
    }
    let h = el.child_mut("History").expect("History exists");
    h.children.push(snapshot);
    if max_items >= 0 {
        let excess = h.children.len().saturating_sub(max_items as usize);
        h.children.drain(..excess);
    }
}

fn at_mut<'a>(g: &'a mut Element, path: &[usize]) -> &'a mut Element {
    path.iter().fold(g, |e, &i| &mut e.children[i])
}

fn at<'a>(g: &'a Element, path: &[usize]) -> &'a Element {
    path.iter().fold(g, |e, &i| &e.children[i])
}

/// UUIDs of every entry and group inside `g` (including `g` itself).
fn all_uuids(g: &Element, out: &mut Vec<String>) {
    out.push(g.child_text("UUID").to_string());
    for c in &g.children {
        match c.name.as_str() {
            "Entry" => out.push(c.child_text("UUID").to_string()),
            "Group" => all_uuids(c, out),
            _ => {}
        }
    }
}

impl Database {
    fn root_el(&self) -> Result<&Element, Error> {
        self.xml.child("Root").and_then(|r| r.child("Group")).ok_or_else(|| Error::format("no root group"))
    }

    fn root_el_mut(&mut self) -> Result<&mut Element, Error> {
        self.xml.child_mut("Root").and_then(|r| r.child_mut("Group")).ok_or_else(|| Error::format("no root group"))
    }

    pub(crate) fn history_max_items(&self) -> i64 {
        self.xml.child("Meta").map(|m| m.child_text("HistoryMaxItems")).and_then(|t| t.parse().ok()).unwrap_or(10)
    }

    fn memory_protected(&self, key: &str) -> bool {
        let name = match key {
            "Title" => "ProtectTitle",
            "UserName" => "ProtectUserName",
            "Password" => "ProtectPassword",
            "URL" => "ProtectURL",
            "Notes" => "ProtectNotes",
            _ => return false,
        };
        match self.xml.child("Meta").and_then(|m| m.child("MemoryProtection")).map(|m| m.child_text(name)) {
            Some(v) if !v.is_empty() => v == "True",
            _ => key == "Password",
        }
    }

    /// An empty entry with the standard fields and this database's protection settings.
    pub fn new_entry(&self) -> Entry {
        Entry {
            fields: ["Title", "UserName", "Password", "URL", "Notes"].iter().map(|k| Field { key: k.to_string(), value: String::new(), protected: self.memory_protected(k) }).collect(),
            autotype_enabled: true,
            ..Default::default()
        }
    }

    pub fn time_text(&self, t: i64) -> String {
        time_text(self.header.major, t)
    }

    /// Earlier versions of an entry, oldest first.
    pub fn entry_history(&self, uuid: &str) -> Vec<Entry> {
        let Ok(root) = self.root_el() else { return vec![] };
        let Some(p) = find_path(root, "Entry", uuid) else { return vec![] };
        at(root, &p).child("History").map(|h| h.children_named("Entry").map(entry_from).collect()).unwrap_or_default()
    }

    /// Add an entry to a group and return its new UUID.
    pub fn add_entry(&mut self, group_uuid: &str, e: &Entry, now: i64) -> Result<String, Error> {
        let major = self.header.major;
        let uuid = new_uuid();
        let mut el = Element::new("Entry");
        el.children.push(Element::leaf("UUID", &uuid));
        el.children.push(times_el(major, now));
        apply_entry(&mut el, e, major, now);
        let root = self.root_el_mut()?;
        let gp = if root.child_text("UUID") == group_uuid { Some(vec![]) } else { find_path(root, "Group", group_uuid) };
        let gp = gp.ok_or_else(|| Error::format("group not found"))?;
        at_mut(root, &gp).children.push(el);
        Ok(uuid)
    }

    /// Save a changed entry. The previous version goes to the entry's history.
    /// Returns false (and changes nothing) when nothing was edited.
    pub fn update_entry(&mut self, e: &Entry, now: i64) -> Result<bool, Error> {
        let major = self.header.major;
        let max_items = self.history_max_items();
        let root = self.root_el_mut()?;
        let p = find_path(root, "Entry", &e.uuid).ok_or_else(|| Error::format("entry not found"))?;
        let el = at_mut(root, &p);
        let old = entry_from(el);
        let sorted = |v: &[Field]| {
            let mut v = v.to_vec();
            v.sort_by(|a, b| a.key.cmp(&b.key));
            v
        };
        if old.icon_id == e.icon_id && old.custom_icon == e.custom_icon && old.fg_color == e.fg_color && old.bg_color == e.bg_color && old.override_url == e.override_url && old.tags == e.tags && sorted(&old.fields) == sorted(&e.fields) && old.expires == e.expires && (!e.expires || old.expiry == e.expiry) && old.autotype_enabled == e.autotype_enabled && old.autotype_sequence == e.autotype_sequence {
            return Ok(false);
        }
        push_history(el, max_items);
        apply_entry(el, e, major, now);
        // Old versions dropped from the history may have been the last users of a file.
        self.compact_binaries();
        Ok(true)
    }

    fn ensure_recycle_bin(&mut self, now: i64, name: &str) -> Result<String, Error> {
        let major = self.header.major;
        let wanted = self.xml.child("Meta").map(|m| m.child_text("RecycleBinUUID").to_string()).unwrap_or_default();
        let root = self.root_el_mut()?;
        if wanted != NO_UUID && !wanted.is_empty() && find_path(root, "Group", &wanted).is_some() {
            return Ok(wanted);
        }
        let uuid = new_uuid();
        let mut g = Element::new("Group");
        g.children.push(Element::leaf("UUID", &uuid));
        g.children.push(Element::leaf("Name", name));
        g.children.push(Element::leaf("IconID", "43"));
        g.children.push(times_el(major, now));
        g.children.push(Element::leaf("IsExpanded", "False"));
        g.children.push(Element::leaf("EnableAutoType", "false"));
        g.children.push(Element::leaf("EnableSearching", "false"));
        root.children.push(g);
        if let Some(m) = self.xml.child_mut("Meta") {
            set_child(m, "RecycleBinUUID", &uuid);
            set_child(m, "RecycleBinChanged", &time_text(major, now));
        }
        Ok(uuid)
    }

    fn recycle_bin_enabled(&self) -> bool {
        self.xml.child("Meta").is_some_and(|m| m.child_text("RecycleBinEnabled") != "False")
    }

    fn record_deleted(&mut self, uuids: &[String], now: i64) {
        let t = time_text(self.header.major, now);
        let Some(root) = self.xml.child_mut("Root") else { return };
        if root.child("DeletedObjects").is_none() {
            root.children.push(Element::new("DeletedObjects"));
        }
        let d = root.child_mut("DeletedObjects").expect("DeletedObjects exists");
        for u in uuids {
            let mut o = Element::new("DeletedObject");
            o.children.push(Element::leaf("UUID", u));
            o.children.push(Element::leaf("DeletionTime", &t));
            d.children.push(o);
        }
    }

    /// Whether the element at `path` lies inside the group `group_uuid`.
    fn inside(&self, path: &[usize], group_uuid: &str) -> bool {
        let Ok(mut g) = self.root_el() else { return false };
        if g.child_text("UUID") == group_uuid {
            return true;
        }
        for &i in &path[..path.len() - 1] {
            g = &g.children[i];
            if g.child_text("UUID") == group_uuid {
                return true;
            }
        }
        false
    }

    /// Move an entry or group to the recycle bin (created when missing), or delete it for good
    /// when the recycle bin is off or the item is already in it. `bin_name` names a new bin.
    fn remove_item(&mut self, kind: &str, uuid: &str, now: i64, bin_name: &str) -> Result<(), Error> {
        let major = self.header.major;
        let to_bin = self.recycle_bin_enabled();
        let bin = if to_bin { Some(self.ensure_recycle_bin(now, bin_name)?) } else { None };
        let root = self.root_el()?;
        let p = find_path(root, kind, uuid).ok_or_else(|| Error::format("item not found"))?;
        if kind == "Group" {
            let item = at(root, &p);
            if bin.as_deref() == Some(uuid) {
                return Err(Error::Unsupported("the recycle bin cannot be deleted".into()));
            }
            if find_path(item, "Group", bin.as_deref().unwrap_or(NO_UUID)).is_some() {
                return Err(Error::Unsupported("a group that contains the recycle bin cannot be deleted".into()));
            }
        }
        let move_it = bin.as_deref().is_some_and(|b| !self.inside(&p, b));
        let root = self.root_el_mut()?;
        let (parent_path, idx) = p.split_at(p.len() - 1);
        let mut el = at_mut(root, parent_path).children.remove(idx[0]);
        if move_it {
            if let Some(t) = el.child_mut("Times") {
                set_child(t, "LocationChanged", &time_text(major, now));
            }
            let root = self.root_el_mut()?;
            let gp = find_path(root, "Group", bin.as_deref().unwrap_or_default()).ok_or_else(|| Error::format("recycle bin not found"))?;
            at_mut(root, &gp).children.push(el);
        } else {
            let mut ids = Vec::new();
            if kind == "Group" {
                all_uuids(&el, &mut ids);
            } else {
                ids.push(uuid.to_string());
            }
            self.record_deleted(&ids, now);
            self.compact_binaries();
        }
        Ok(())
    }

    pub fn delete_entry(&mut self, uuid: &str, now: i64, bin_name: &str) -> Result<(), Error> {
        self.remove_item("Entry", uuid, now, bin_name)
    }

    pub fn delete_group(&mut self, uuid: &str, now: i64, bin_name: &str) -> Result<(), Error> {
        if self.root_el()?.child_text("UUID") == uuid {
            return Err(Error::Unsupported("the root group cannot be deleted".into()));
        }
        self.remove_item("Group", uuid, now, bin_name)
    }

    /// Copy an entry (without its history) next to the original; `suffix` is added to the title.
    pub fn duplicate_entry(&mut self, uuid: &str, now: i64, suffix: &str) -> Result<String, Error> {
        let major = self.header.major;
        let root = self.root_el_mut()?;
        let p = find_path(root, "Entry", uuid).ok_or_else(|| Error::format("entry not found"))?;
        let mut copy = at(root, &p).clone();
        let new = new_uuid();
        copy.children.retain(|c| c.name != "History");
        set_child(&mut copy, "UUID", &new);
        if let Some(t) = copy.children.iter_mut().find(|c| c.name == "Times") {
            for n in ["CreationTime", "LastModificationTime", "LastAccessTime", "LocationChanged"] {
                set_child(t, n, &time_text(major, now));
            }
            set_child(t, "UsageCount", "0");
        }
        for s in copy.children.iter_mut().filter(|c| c.name == "String" && c.child_text("Key") == "Title") {
            if let Some(v) = s.child_mut("Value") {
                v.text.push_str(suffix);
            }
        }
        let (parent_path, _) = p.split_at(p.len() - 1);
        at_mut(root, parent_path).children.push(copy);
        Ok(new)
    }

    pub fn add_group(&mut self, parent_uuid: &str, name: &str, icon_id: u32, notes: &str, now: i64) -> Result<String, Error> {
        let major = self.header.major;
        let uuid = new_uuid();
        let mut g = Element::new("Group");
        g.children.push(Element::leaf("UUID", &uuid));
        g.children.push(Element::leaf("Name", name));
        g.children.push(Element::leaf("Notes", notes));
        g.children.push(Element::leaf("IconID", &icon_id.to_string()));
        g.children.push(times_el(major, now));
        g.children.push(Element::leaf("IsExpanded", "True"));
        g.children.push(Element::leaf("DefaultAutoTypeSequence", ""));
        g.children.push(Element::leaf("EnableAutoType", "null"));
        g.children.push(Element::leaf("EnableSearching", "null"));
        g.children.push(Element::leaf("LastTopVisibleEntry", NO_UUID));
        let root = self.root_el_mut()?;
        let gp = if root.child_text("UUID") == parent_uuid { Some(vec![]) } else { find_path(root, "Group", parent_uuid) };
        let gp = gp.ok_or_else(|| Error::format("group not found"))?;
        at_mut(root, &gp).children.push(g);
        Ok(uuid)
    }

    /// Move an entry or a group into another group. A group cannot go into itself or its own subgroups.
    fn move_item(&mut self, kind: &str, uuid: &str, target_group: &str, now: i64) -> Result<(), Error> {
        let major = self.header.major;
        let root = self.root_el()?;
        let p = find_path(root, kind, uuid).ok_or_else(|| Error::format("item not found"))?;
        let tp = if root.child_text("UUID") == target_group { vec![] } else { find_path(root, "Group", target_group).ok_or_else(|| Error::format("group not found"))? };
        if kind == "Group" && tp.starts_with(&p) {
            return Err(Error::Unsupported("a group cannot be moved into itself".into()));
        }
        let (parent_path, idx) = p.split_at(p.len() - 1);
        if parent_path == tp.as_slice() {
            return Ok(()); // already there
        }
        let root = self.root_el_mut()?;
        let mut el = at_mut(root, parent_path).children.remove(idx[0]);
        if let Some(t) = el.child_mut("Times") {
            set_child(t, "LocationChanged", &time_text(major, now));
        }
        // shortcut: KDBX 4.1 "PreviousParentGroup" is not written; add it with "move to previous parent".
        let root = self.root_el_mut()?;
        let tp = if root.child_text("UUID") == target_group { vec![] } else { find_path(root, "Group", target_group).expect("target was found before") };
        at_mut(root, &tp).children.push(el);
        Ok(())
    }

    pub fn move_entry(&mut self, uuid: &str, target_group: &str, now: i64) -> Result<(), Error> {
        self.move_item("Entry", uuid, target_group, now)
    }

    pub fn move_group(&mut self, uuid: &str, target_group: &str, now: i64) -> Result<(), Error> {
        self.move_item("Group", uuid, target_group, now)
    }

    /// Note in the database that the master key was changed now.
    pub fn touch_master_key(&mut self, now: i64) {
        let t = time_text(self.header.major, now);
        if let Some(m) = self.xml.child_mut("Meta") {
            set_child(m, "MasterKeyChanged", &t);
        }
    }

    /// UUID of the custom icon `name`. A missing one is added with `png`; the UUID comes from the name,
    /// so the same icon has the same UUID in every database.
    pub fn custom_icon_named(&mut self, name: &str, png: impl FnOnce() -> Vec<u8>) -> Result<String, Error> {
        let meta = self.xml.child_mut("Meta").ok_or_else(|| Error::format("no Meta"))?;
        if let Some(i) = meta.child("CustomIcons").and_then(|c| c.children_named("Icon").find(|i| i.child_text("Name") == name)) {
            return Ok(i.child_text("UUID").to_string());
        }
        let uuid = b64_encode(&crypto::sha256(&[name.as_bytes()])[..16]);
        if meta.child("CustomIcons").is_none() {
            meta.children.push(Element::new("CustomIcons"));
        }
        let mut el = Element::new("Icon");
        el.children.push(Element::leaf("UUID", &uuid));
        el.children.push(Element::leaf("Data", &b64_encode(&png())));
        el.children.push(Element::leaf("Name", name));
        meta.child_mut("CustomIcons").ok_or_else(|| Error::format("no CustomIcons"))?.children.push(el);
        Ok(uuid)
    }

    pub fn update_group(&mut self, uuid: &str, name: &str, icon_id: u32, custom_icon: Option<&str>, notes: &str, now: i64) -> Result<(), Error> {
        let major = self.header.major;
        let root = self.root_el_mut()?;
        let gp = if root.child_text("UUID") == uuid { Some(vec![]) } else { find_path(root, "Group", uuid) };
        let g = at_mut(root, &gp.ok_or_else(|| Error::format("group not found"))?);
        set_child(g, "Name", name);
        set_child(g, "Notes", notes);
        set_child(g, "IconID", &icon_id.to_string());
        match custom_icon {
            Some(u) => set_child(g, "CustomIconUUID", u),
            None => g.children.retain(|c| c.name != "CustomIconUUID"),
        }
        if let Some(t) = g.child_mut("Times") {
            set_child(t, "LastModificationTime", &time_text(major, now));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::iso;
    use crate::model::parse_time;

    #[test]
    fn iso_roundtrips() {
        for t in [0, 951_912_001, 1_700_000_000, 4_102_444_799, -1] {
            assert_eq!(parse_time(&iso(t)), Some(t));
        }
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
    }
}
