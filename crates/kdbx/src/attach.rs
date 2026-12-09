//! Entry attachments. KDBX 4 keeps the files in the inner header (`Database::binaries`),
//! KDBX 3 in `Meta/Binaries`; entries refer to them with `<Value Ref="n"/>`.

use crate::format::{gunzip, gzip};
use crate::xml::Element;
use crate::{b64_decode, b64_encode, Database, Error};

/// Plain bytes of a stored value (pool item or inline value).
fn decode(e: &Element) -> Option<Vec<u8>> {
    let data = match e.attr("Protected") {
        Some("True") => e.text.as_bytes().to_vec(), // already decrypted text
        _ => b64_decode(&e.text)?,                  // plain base64, or PROTECTED_RAW bytes
    };
    if e.attr("Compressed") == Some("True") {
        gunzip(&data).ok()
    } else {
        Some(data)
    }
}

fn collect_refs(e: &Element, out: &mut Vec<String>) {
    if e.name == "Binary" {
        if let Some(r) = e.child("Value").and_then(|v| v.attr("Ref")) {
            if !out.iter().any(|x| x == r) {
                out.push(r.to_string());
            }
        }
    }
    e.children.iter().for_each(|c| collect_refs(c, out));
}

impl Database {
    fn pool_item(&self, r: &str) -> Option<Vec<u8>> {
        if self.header.major >= 4 {
            return self.binaries.get(r.parse::<usize>().ok()?).map(|b| b.1.clone());
        }
        let pool = self.xml.child("Meta")?.child("Binaries")?;
        decode(pool.children_named("Binary").find(|b| b.attr("ID") == Some(r))?)
    }

    /// The data of an attachment of the current version of an entry.
    pub fn attachment(&self, entry_uuid: &str, name: &str) -> Option<Vec<u8>> {
        let root = self.xml.child("Root")?.child("Group")?;
        let e = crate::edit::find_entry(root, entry_uuid)?;
        let v = e.children_named("Binary").find(|b| b.child_text("Key") == name)?.child("Value")?;
        match v.attr("Ref") {
            Some(r) => self.pool_item(r),
            None => decode(v),
        }
    }

    /// Store a new file in the pool and return its reference.
    fn add_to_pool(&mut self, data: &[u8]) -> String {
        if self.header.major >= 4 {
            self.binaries.push((0, data.to_vec()));
            return (self.binaries.len() - 1).to_string();
        }
        let compress = self.header.compression == 1;
        let meta = match self.xml.child_mut("Meta") {
            Some(m) => m,
            None => {
                self.xml.children.insert(0, Element::new("Meta"));
                self.xml.child_mut("Meta").expect("just added")
            }
        };
        if meta.child("Binaries").is_none() {
            meta.children.push(Element::new("Binaries"));
        }
        let pool = meta.child_mut("Binaries").expect("just added");
        let id = pool.children_named("Binary").filter_map(|b| b.attr("ID")?.parse::<u64>().ok()).max().map_or(0, |m| m + 1).to_string();
        let mut b = Element::leaf("Binary", &b64_encode(&if compress { gzip(data) } else { data.to_vec() }));
        b.set_attr("ID", &id);
        if compress {
            b.set_attr("Compressed", "True");
        }
        pool.children.push(b);
        id
    }

    /// Set an entry's attachments. Each item is a name and either new data or `None`
    /// to keep the data the entry has now under that name. With `snapshot`, the old
    /// version goes to the history first. Returns false when nothing changed.
    pub fn set_attachments(&mut self, entry_uuid: &str, list: &[(String, Option<Vec<u8>>)], snapshot: bool, now: i64) -> Result<bool, Error> {
        let current: Vec<Element> = {
            let root = self.xml.child("Root").and_then(|r| r.child("Group")).ok_or_else(|| Error::format("no root group"))?;
            let e = crate::edit::find_entry(root, entry_uuid).ok_or_else(|| Error::format("entry not found"))?;
            e.children_named("Binary").cloned().collect()
        };
        let names = |v: &[Element]| v.iter().map(|b| b.child_text("Key").to_string()).collect::<Vec<_>>();
        if list.iter().all(|(_, d)| d.is_none()) && list.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>() == names(&current) {
            return Ok(false);
        }
        let mut new_els = Vec::new();
        for (name, data) in list {
            let value = match data {
                Some(d) => {
                    let mut v = Element::new("Value");
                    v.set_attr("Ref", &self.add_to_pool(d));
                    v
                }
                None => match current.iter().find(|b| b.child_text("Key") == name).and_then(|b| b.child("Value")) {
                    Some(v) => v.clone(),
                    None => return Err(Error::format("attachment to keep not found")),
                },
            };
            let mut b = Element::new("Binary");
            b.children.push(Element::leaf("Key", name));
            b.children.push(value);
            new_els.push(b);
        }
        let major = self.header.major;
        let max_items = self.history_max_items();
        let root = self.xml.child_mut("Root").and_then(|r| r.child_mut("Group")).ok_or_else(|| Error::format("no root group"))?;
        let e = crate::edit::find_entry_mut(root, entry_uuid).ok_or_else(|| Error::format("entry not found"))?;
        if snapshot {
            crate::edit::push_history(e, max_items);
        }
        e.children.retain(|c| c.name != "Binary");
        // KeePass writes attachments after the strings.
        let at = e.children.iter().rposition(|c| c.name == "String").map_or(e.children.len(), |i| i + 1);
        e.children.splice(at..at, new_els);
        if let Some(t) = e.child_mut("Times") {
            crate::edit::set_child(t, "LastModificationTime", &crate::edit::time_text(major, now));
        }
        self.compact_binaries();
        Ok(true)
    }

    /// Drop pool items no entry (or history version) refers to any more, so deleted files
    /// do not stay inside the database. Does nothing if a reference is broken.
    pub(crate) fn compact_binaries(&mut self) {
        let mut refs = Vec::new();
        if let Some(root) = self.xml.child("Root") {
            collect_refs(root, &mut refs);
        }
        if self.header.major >= 4 {
            let Some(pool) = refs.iter().map(|r| r.parse::<usize>().ok().and_then(|i| self.binaries.get(i).cloned())).collect::<Option<Vec<_>>>() else { return };
            self.binaries = pool;
        } else {
            let Some(old) = self.xml.child("Meta").and_then(|m| m.child("Binaries")) else { return };
            let mut pool = Vec::new();
            for (i, r) in refs.iter().enumerate() {
                let Some(b) = old.children_named("Binary").find(|b| b.attr("ID") == Some(r)) else { return };
                let mut b = b.clone();
                b.set_attr("ID", &i.to_string());
                pool.push(b);
            }
            if let Some(old) = self.xml.child_mut("Meta").and_then(|m| m.child_mut("Binaries")) {
                old.children = pool;
            }
        }
        let mut renumber = |e: &mut Element| {
            if e.name == "Binary" {
                if let Some(v) = e.child_mut("Value") {
                    if let Some(i) = v.attr("Ref").and_then(|r| refs.iter().position(|x| x == r)) {
                        v.set_attr("Ref", &i.to_string());
                    }
                }
            }
        };
        if let Some(root) = self.xml.child_mut("Root") {
            root.walk_mut(&mut renumber);
        }
    }
}
