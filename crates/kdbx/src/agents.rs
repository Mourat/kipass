//! Groups opened to AI agents. The user marks groups; the program writes a copy of only
//! these groups to a database of its own, which opens with the agents' code. An agent gets
//! that copy and the code, never the master key or the other groups.

use std::path::{Path, PathBuf};

use crate::xml::Element;
use crate::{CompositeKey, Database, Error};

/// Group CustomData item that marks a group as open to agents.
const FLAG: &str = "KiPass.Agents";
/// Meta CustomData item with the agents' code; the main database keeps it, so every device knows it.
const CODE: &str = "KiPass.AgentsCode";

/// The agents' copy of the database at `db`: `name.kdbx` gives `name.agents.kdbx`.
pub fn agents_path(db: &Path) -> PathBuf {
    let stem = db.file_stem().map_or_else(|| "database".into(), |s| s.to_string_lossy().into_owned());
    db.with_file_name(format!("{stem}.agents.kdbx"))
}

fn custom_item<'a>(e: &'a Element, key: &str) -> Option<&'a str> {
    e.child("CustomData")?.children_named("Item").find(|i| i.child_text("Key") == key).map(|i| i.child_text("Value"))
}

fn set_custom_item(e: &mut Element, key: &str, value: Option<&str>) {
    if e.child("CustomData").is_none() {
        if value.is_none() {
            return;
        }
        // KeePass writes CustomData after the group's own fields, before its entries and subgroups.
        let at = e.children.iter().position(|c| c.name == "Entry" || c.name == "Group").unwrap_or(e.children.len());
        e.children.insert(at, Element::new("CustomData"));
    }
    let data = e.child_mut("CustomData").expect("just added");
    data.children.retain(|i| i.child_text("Key") != key);
    if let Some(v) = value {
        let mut item = Element::new("Item");
        item.children.push(Element::leaf("Key", key));
        item.children.push(Element::leaf("Value", v));
        data.children.push(item);
    }
    if data.children.is_empty() {
        e.children.retain(|c| c.name != "CustomData");
    }
}

fn find_group<'a>(g: &'a Element, uuid: &str) -> Option<&'a Element> {
    if g.child_text("UUID") == uuid {
        return Some(g);
    }
    g.children_named("Group").find_map(|c| find_group(c, uuid))
}

fn find_group_mut<'a>(g: &'a mut Element, uuid: &str) -> Option<&'a mut Element> {
    if g.child_text("UUID") == uuid {
        return Some(g);
    }
    g.children.iter_mut().filter(|c| c.name == "Group").find_map(|c| find_group_mut(c, uuid))
}

/// Marked groups that are not inside another marked group (those come with their parent) nor in the bin.
fn marked<'a>(g: &'a Element, bin: Option<&str>, out: &mut Vec<&'a Element>) {
    for c in g.children_named("Group") {
        if Some(c.child_text("UUID")) == bin {
            continue;
        }
        if custom_item(c, FLAG) == Some("1") {
            out.push(c);
        } else {
            marked(c, bin, out);
        }
    }
}

/// A code with about 100 bits of chance, in letters and digits that are not mistaken for each other.
fn new_code() -> String {
    const ABC: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
    let picks: String = crate::crypto::random(20).iter().map(|b| ABC[*b as usize % ABC.len()] as char).collect();
    let parts: Vec<&str> = (0..4).map(|i| &picks[i * 5..i * 5 + 5]).collect();
    format!("kp-{}", parts.join("-"))
}

impl Database {
    fn agents_root(&self) -> Option<&Element> {
        self.xml.child("Root")?.child("Group")
    }

    /// True when the group is marked as open to agents.
    pub fn agents_allowed(&self, group_uuid: &str) -> bool {
        self.agents_root().and_then(|r| find_group(r, group_uuid)).is_some_and(|g| custom_item(g, FLAG) == Some("1"))
    }

    /// Opens the group to agents or closes it.
    pub fn set_agents_allowed(&mut self, group_uuid: &str, allowed: bool) -> Result<(), Error> {
        let root = self.xml.child_mut("Root").and_then(|r| r.child_mut("Group")).ok_or_else(|| Error::format("no root group"))?;
        let g = find_group_mut(root, group_uuid).ok_or_else(|| Error::format("group not found"))?;
        set_custom_item(g, FLAG, allowed.then_some("1"));
        Ok(())
    }

    /// The agents' code, once one was made.
    pub fn agents_code(&self) -> Option<&str> {
        self.xml.child("Meta").and_then(|m| custom_item(m, CODE)).filter(|c| !c.is_empty())
    }

    /// Makes a new agents' code, which replaces the old one, and returns it.
    pub fn new_agents_code(&mut self) -> String {
        let code = new_code();
        if self.xml.child("Meta").is_none() {
            self.xml.children.insert(0, Element::new("Meta"));
        }
        set_custom_item(self.xml.child_mut("Meta").expect("just added"), CODE, Some(&code));
        code
    }

    /// The agents' copy: only the marked groups, without history, locked with the agents' code.
    /// `None` when there is no code yet or no group is marked.
    pub fn agents_copy(&self) -> Option<Database> {
        let mut groups = Vec::new();
        marked(self.agents_root()?, self.recycle_bin(), &mut groups);
        self.agents_code()?;
        if groups.is_empty() {
            return None;
        }
        let mut copy = Database::new(4, &format!("{} (agents)", self.name()));
        let mut list = Vec::new();
        for g in groups {
            let mut g = g.clone();
            let mut failed = false;
            g.walk_mut(&mut |e| {
                if e.name != "Entry" {
                    return;
                }
                e.children.retain(|c| c.name != "History");
                let uuid = e.child_text("UUID").to_string();
                for b in e.children.iter_mut().filter(|c| c.name == "Binary") {
                    let name = b.child_text("Key").to_string();
                    // Attachments (an SSH key, say) move into the copy's own pool.
                    match self.attachment(&uuid, &name) {
                        Some(data) => {
                            copy.binaries.push((0, data));
                            let mut v = Element::new("Value");
                            v.set_attr("Ref", &(copy.binaries.len() - 1).to_string());
                            b.children.retain(|c| c.name != "Value");
                            b.children.push(v);
                        }
                        None => failed = true,
                    }
                }
            });
            if failed {
                return None;
            }
            list.push(g);
        }
        copy.xml.child_mut("Root")?.child_mut("Group")?.children.extend(list);
        Some(copy)
    }

    /// Writes the agents' copy next to the database at `db_path`, if it changed.
    /// Returns false when there is nothing to share with agents.
    pub fn write_agents_copy(&self, db_path: &Path) -> Result<bool, Error> {
        let (Some(copy), Some(code)) = (self.agents_copy(), self.agents_code()) else { return Ok(false) };
        let key = CompositeKey::new(Some(code), None)?;
        let path = agents_path(db_path);
        // Rewriting an unchanged copy would only make the cloud upload it again.
        if let Ok(old) = std::fs::read(&path) {
            if let Ok(old) = Database::open(&old, &key) {
                if old.xml.child("Root") == copy.xml.child("Root") && old.binaries == copy.binaries {
                    return Ok(true);
                }
            }
        }
        crate::write_file_safely(&path, &copy.to_checked_bytes(&key)?)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_holds_only_marked_groups() {
        let mut db = Database::new(4, "Main");
        db.set_argon2_cost(1 << 20, 1);
        let root = db.root_group().unwrap().uuid;
        let open = db.add_group(&root, "Servers", 48, "", 0).unwrap();
        let closed = db.add_group(&root, "Bank", 48, "", 0).unwrap();
        let mut e = db.new_entry();
        e.fields = vec![crate::Field { key: "Title".into(), value: "ssh".into(), protected: false }, crate::Field { key: "Password".into(), value: "s3cret".into(), protected: true }];
        let id = db.add_entry(&open, &e, 0).unwrap();
        db.set_attachments(&id, &[("id_ed25519".into(), Some(b"KEY".to_vec()))], false, 0).unwrap();
        e.fields[0].value = "bank".into();
        db.add_entry(&closed, &e, 0).unwrap();

        assert!(db.agents_copy().is_none(), "no code yet");
        let code = db.new_agents_code();
        assert!(code.starts_with("kp-") && code.len() == 26);
        assert!(db.agents_copy().is_none(), "no marked group");
        db.set_agents_allowed(&open, true).unwrap();
        assert!(db.agents_allowed(&open) && !db.agents_allowed(&closed));

        let dir = std::env::temp_dir().join(format!("kipass-agents-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let main = dir.join("Main.kdbx");
        assert!(db.write_agents_copy(&main).unwrap());
        let bytes = std::fs::read(dir.join("Main.agents.kdbx")).unwrap();
        assert!(Database::open(&bytes, &CompositeKey::new(Some("wrong"), None).unwrap()).is_err());
        let copy = Database::open(&bytes, &CompositeKey::new(Some(&code), None).unwrap()).unwrap();
        let top = copy.root_group().unwrap();
        assert_eq!(top.groups.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["Servers"]);
        assert_eq!(top.groups[0].entries[0].field("Password"), "s3cret");
        assert_eq!(copy.attachment(&id, "id_ed25519").unwrap(), b"KEY");

        db.set_agents_allowed(&open, false).unwrap();
        assert!(db.agents_copy().is_none());
        std::fs::remove_dir_all(&dir).ok();
    }
}
