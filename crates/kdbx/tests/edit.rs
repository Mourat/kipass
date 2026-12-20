//! Editing: add, change, delete, duplicate; everything must survive save and reopen.

use kdbx::{CompositeKey, Database, Entry};
use std::path::PathBuf;

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)).unwrap()
}

fn key() -> CompositeKey {
    CompositeKey::new(Some("pw"), None).unwrap()
}

fn fresh(major: u16) -> Database {
    let mut db = Database::new(major, "Edit test");
    db.header.transform_rounds = 100;
    db
}

fn entry(db: &Database, title: &str, pass: &str) -> Entry {
    let mut e = db.new_entry();
    for f in &mut e.fields {
        match f.key.as_str() {
            "Title" => f.value = title.into(),
            "Password" => f.value = pass.into(),
            _ => {}
        }
    }
    e
}

fn reopen(db: &Database) -> Database {
    Database::open(&db.to_bytes(&key()).unwrap(), &key()).unwrap()
}

fn titles(db: &Database) -> Vec<String> {
    let mut v = Vec::new();
    fn walk(g: &kdbx::Group, v: &mut Vec<String>) {
        v.extend(g.entries.iter().map(|e| e.field("Title").to_string()));
        g.groups.iter().for_each(|s| walk(s, v));
    }
    walk(&db.root_group().unwrap(), &mut v);
    v
}

#[test]
fn add_update_and_history_survive_save() {
    for major in [3, 4] {
        let mut db = fresh(major);
        let root = db.root_group().unwrap().uuid;
        let uuid = db.add_entry(&root, &entry(&db, "Mail", "one"), 1_700_000_000).unwrap();

        let mut e = db.root_group().unwrap().entries.remove(0);
        assert_eq!(e.uuid, uuid);
        assert!(e.fields.iter().any(|f| f.key == "Password" && f.protected));
        assert_eq!(e.created, Some(1_700_000_000));

        // no change, no history
        assert!(!db.update_entry(&e, 1_700_000_100).unwrap());
        assert_eq!(db.entry_history(&uuid).len(), 0);

        e.fields.iter_mut().find(|f| f.key == "Password").unwrap().value = "two".into();
        e.fields.push(kdbx::Field { key: "Pin".into(), value: "1234".into(), protected: true });
        e.tags = vec!["a".into(), "b".into()];
        assert!(db.update_entry(&e, 1_700_000_200).unwrap());

        let db = reopen(&db);
        let got = &db.root_group().unwrap().entries[0];
        assert_eq!(got.field("Password"), "two");
        assert_eq!(got.field("Pin"), "1234");
        assert_eq!(got.tags, vec!["a", "b"]);
        assert_eq!(got.modified, Some(1_700_000_200));
        assert_eq!(got.created, Some(1_700_000_000));
        let h = db.entry_history(&uuid);
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].field("Password"), "one");
    }
}

#[test]
fn history_is_limited() {
    let mut db = fresh(4);
    let root = db.root_group().unwrap().uuid;
    db.add_entry(&root, &entry(&db, "T", "0"), 1).unwrap();
    let mut e = db.root_group().unwrap().entries.remove(0);
    for i in 1..=15 {
        e.fields.iter_mut().find(|f| f.key == "Password").unwrap().value = i.to_string();
        assert!(db.update_entry(&e, 10 + i).unwrap());
    }
    let h = db.entry_history(&e.uuid);
    assert_eq!(h.len(), 10);
    assert_eq!(h.last().unwrap().field("Password"), "14");
}

#[test]
fn delete_goes_to_recycle_bin_then_forever() {
    let mut db = fresh(4);
    let root = db.root_group().unwrap().uuid;
    let u = db.add_entry(&root, &entry(&db, "Gone", "x"), 1).unwrap();
    db.delete_entry(&u, 2, "Корзина").unwrap();
    let db = reopen(&db);
    let r = db.root_group().unwrap();
    assert!(r.entries.is_empty());
    let bin = r.groups.iter().find(|g| g.name == "Корзина").expect("bin created");
    assert_eq!(bin.entries[0].field("Title"), "Gone");
    assert_eq!(db.recycle_bin(), Some(bin.uuid.as_str()));

    let mut db = db;
    db.delete_entry(&u, 3, "Корзина").unwrap(); // already in the bin: gone for good
    assert!(titles(&db).is_empty());
    let deleted = db.xml.child("Root").unwrap().child("DeletedObjects").unwrap();
    assert_eq!(deleted.children.len(), 1);
}

#[test]
fn groups_add_edit_delete() {
    let mut db = fresh(3);
    let root = db.root_group().unwrap().uuid;
    let g = db.add_group(&root, "Work", 12, "notes", 5).unwrap();
    let sub = db.add_group(&g, "Inner", 0, "", 5).unwrap();
    db.add_entry(&sub, &entry(&db, "Deep", "x"), 6).unwrap();
    db.update_group(&g, "Job", 13, None, "n2", 7).unwrap();

    let db2 = reopen(&db);
    let w = &db2.root_group().unwrap().groups[0];
    assert_eq!((w.name.as_str(), w.icon_id, w.notes.as_str()), ("Job", 13, "n2"));
    assert_eq!(titles(&db2), ["Deep"]);

    let mut db = db2;
    assert!(db.delete_group(&root, 8, "Bin").is_err());
    db.delete_group(&g, 8, "Bin").unwrap();
    let r = db.root_group().unwrap();
    assert!(r.groups.iter().any(|x| x.name == "Bin" && x.groups.iter().any(|y| y.name == "Job")));
    let bin = r.groups.iter().find(|x| x.name == "Bin").unwrap().uuid.clone();
    assert!(db.delete_group(&bin, 9, "Bin").is_err(), "recycle bin itself must stay");
    assert_eq!(titles(&db), ["Deep"]);
}

#[test]
fn duplicate_copies_without_history() {
    let mut db = fresh(4);
    let root = db.root_group().unwrap().uuid;
    db.add_entry(&root, &entry(&db, "Orig", "x"), 1).unwrap();
    let mut e = db.root_group().unwrap().entries.remove(0);
    e.fields[2].value = "y".into();
    db.update_entry(&e, 2).unwrap();
    let copy = db.duplicate_entry(&e.uuid, 3, " - Copy").unwrap();
    assert_ne!(copy, e.uuid);
    assert_eq!(titles(&db), ["Orig", "Orig - Copy"]);
    assert_eq!(db.entry_history(&copy).len(), 0);
    assert_eq!(db.entry_history(&e.uuid).len(), 1);
}

#[test]
fn edits_to_real_databases_keep_the_rest() {
    for (file, pw) in [("Format300.kdbx", "a"), ("Format400.kdbx", "t")] {
        let k = CompositeKey::new(Some(pw), None).unwrap();
        let mut db = Database::open(&fixture(file), &k).unwrap();
        let before = titles(&db).len();
        let root = db.root_group().unwrap().uuid;
        let e = entry(&db, "Added by test", "pw");
        db.add_entry(&root, &e, 1_800_000_000).unwrap();
        let back = Database::open(&db.to_bytes(&k).unwrap(), &k).unwrap();
        assert_eq!(titles(&back).len(), before + 1, "{file}");
        // all older XML is still there
        let strip = |d: &Database| {
            let mut x = d.xml.clone();
            x.child_mut("Meta").unwrap().children.retain(|c| c.name != "HeaderHash");
            x
        };
        let (a, b) = (strip(&db), strip(&back));
        assert_eq!(a, b, "{file}");
    }
}

#[test]
fn save_to_verifies_and_keeps_a_backup() {
    let dir = std::env::temp_dir().join(format!("kdbx-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("db.kdbx");
    let mut db = fresh(4);
    db.save_to(&key(), &path).unwrap();
    let root = db.root_group().unwrap().uuid;
    db.add_entry(&root, &entry(&db, "X", "y"), 1).unwrap();
    db.save_to(&key(), &path).unwrap();
    assert_eq!(titles(&Database::open(&std::fs::read(&path).unwrap(), &key()).unwrap()), ["X"]);
    assert!(titles(&Database::open(&std::fs::read(dir.join("db.kdbx.bak")).unwrap(), &key()).unwrap()).is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn move_entries_and_groups() {
    for major in [3, 4] {
        let mut db = fresh(major);
        let root = db.root_group().unwrap().uuid;
        let a = db.add_group(&root, "A", 48, "", 1_000).unwrap();
        let b = db.add_group(&a, "B", 48, "", 1_000).unwrap();
        let e = db.add_entry(&root, &entry(&db, "Mail", "x"), 1_000).unwrap();
        db.move_entry(&e, &b, 2_000).unwrap();
        // A group cannot go into its own subgroup; nothing changes then.
        assert!(db.move_group(&a, &b, 2_000).is_err());
        db.move_group(&b, &root, 2_000).unwrap();
        let db = reopen(&db);
        let r = db.root_group().unwrap();
        assert!(r.entries.is_empty());
        let names: Vec<_> = r.groups.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["A", "B"]);
        assert_eq!(r.groups[1].entries[0].field("Title"), "Mail");
        assert!(r.groups[0].groups.is_empty());
    }
}

#[test]
fn attachments_add_keep_remove() {
    for major in [3, 4] {
        let mut db = fresh(major);
        let root = db.root_group().unwrap().uuid;
        let e = db.add_entry(&root, &entry(&db, "Files", "x"), 1_000).unwrap();
        let bin = vec![0u8, 255, 1, 128, 7];
        assert!(db.set_attachments(&e, &[("a.txt".into(), Some(b"hello".to_vec())), ("b.bin".into(), Some(bin.clone()))], true, 2_000).unwrap());
        let mut db = reopen(&db);
        assert_eq!(db.attachment(&e, "a.txt").unwrap(), b"hello");
        assert_eq!(db.attachment(&e, "b.bin").unwrap(), bin);
        assert_eq!(db.root_group().unwrap().entries[0].attachments, ["a.txt", "b.bin"]);
        // Unchanged list: nothing happens.
        assert!(!db.set_attachments(&e, &[("a.txt".into(), None), ("b.bin".into(), None)], true, 3_000).unwrap());
        // Remove a.txt without history: its data must leave the file too.
        assert!(db.set_attachments(&e, &[("b.bin".into(), None)], false, 3_000).unwrap());
        let db = reopen(&db);
        assert_eq!(db.attachment(&e, "b.bin").unwrap(), bin);
        assert!(db.attachment(&e, "a.txt").is_none());
        // The first change saved the version from before the files; no version keeps a.txt.
        let h = db.entry_history(&e);
        assert!(h.last().unwrap().attachments.is_empty());
        if major == 4 {
            assert_eq!(db.binaries.len(), 1);
        }
        let bytes = db.to_bytes(&key()).unwrap();
        let back = Database::open(&bytes, &key()).unwrap();
        assert_eq!(back.attachment(&e, "b.bin").unwrap(), bin);
    }
}

#[test]
fn deleted_files_leave_the_pool() {
    let mut db = fresh(4);
    let root = db.root_group().unwrap().uuid;
    let e = db.add_entry(&root, &entry(&db, "Files", "x"), 1_000).unwrap();
    db.set_attachments(&e, &[("secret.pdf".into(), Some(vec![1, 2, 3]))], false, 2_000).unwrap();
    assert_eq!(db.binaries.len(), 1);
    db.set_attachments(&e, &[], false, 3_000).unwrap();
    assert!(db.binaries.is_empty());
}

#[test]
fn kdbx3_protected_binary_with_raw_bytes() {
    // KeePass may store a KDBX 3 attachment as a protected value; its bytes are not text.
    let mut db = fresh(3);
    let root = db.root_group().unwrap().uuid;
    let e = db.add_entry(&root, &entry(&db, "Files", "x"), 1_000).unwrap();
    let bin = vec![0xffu8, 0xfe, 0x00, 0x80];
    db.set_attachments(&e, &[("raw.bin".into(), Some(bin.clone()))], false, 2_000).unwrap();
    let pool = db.xml.child_mut("Meta").unwrap().child_mut("Binaries").unwrap();
    let b = pool.child_mut("Binary").unwrap();
    b.remove_attr("Compressed");
    b.text = { use base64::Engine; base64::engine::general_purpose::STANDARD.encode(&bin) };
    b.set_attr("Protected", "True");
    // in memory the plain bytes are kept as base64 with this marker
    b.set_attr("Protected", "KiPassRaw");
    let back = reopen(&db);
    assert_eq!(back.attachment(&e, "raw.bin").unwrap(), bin);
    assert_eq!(reopen(&back).attachment(&e, "raw.bin").unwrap(), bin);
}

#[test]
fn a_saved_key_opens_the_database() {
    let both = CompositeKey::new(Some("demo"), Some(b"any file")).unwrap();
    let data = Database::new(4, "Demo").to_bytes(&both).unwrap();
    let saved = both.to_bytes();
    assert!(Database::open(&data, &CompositeKey::from_bytes(&saved).unwrap()).is_ok());
    assert!(Database::open(&data, &CompositeKey::from_bytes(&saved[..32]).unwrap()).is_err());
    assert!(CompositeKey::from_bytes(&saved[..40]).is_err() && CompositeKey::from_bytes(&[]).is_err());
}

#[test]
fn a_named_custom_icon_is_added_once_and_survives_save() {
    let mut db = fresh(4);
    let a = db.custom_icon_named("kipass:mail", || b"\x89PNGone".to_vec()).unwrap();
    let b = db.custom_icon_named("kipass:mail", || panic!("must reuse")).unwrap();
    assert_eq!(a, b);
    assert_eq!(reopen(&db).custom_icon_png(&a).unwrap(), b"\x89PNGone");
    assert_eq!(reopen(&db).custom_icon_name(&a).unwrap(), "kipass:mail");
}
