//! Opens real databases made by other programs (KeePassXC test data, public,
//! with public test passwords) and checks that our own files read back unchanged.

use kdbx::{xml::Element, CompositeKey, Database, Error, Group};
use std::path::PathBuf;

fn data(name: &str) -> Vec<u8> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name);
    std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn count(g: &Group) -> (usize, usize) {
    g.groups.iter().fold((1, g.entries.len()), |(a, b), s| {
        let (x, y) = count(s);
        (a + x, b + y)
    })
}

/// (file, password, key file, KDBX major version)
const CASES: &[(&str, Option<&str>, Option<&str>, u16)] = &[
    ("Format300.kdbx", Some("a"), None, 3),
    ("Format400.kdbx", Some("t"), None, 4),
    ("Compressed.kdbx", Some(""), None, 3),
    ("NonAscii.kdbx", Some("Δöض"), None, 3),
    ("ProtectedStrings.kdbx", Some("masterpw"), None, 3),
];

fn key(pw: Option<&str>, kf: Option<&str>) -> CompositeKey {
    CompositeKey::new(pw, kf.map(data).as_deref()).unwrap()
}

#[test]
fn opens_databases_made_by_keepassxc() {
    for &(file, pw, kf, major) in CASES {
        let db = Database::open(&data(file), &key(pw, kf)).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert_eq!(db.header.major, major, "{file}");
        let root = db.root_group().unwrap_or_else(|| panic!("{file}: no root group"));
        let (groups, entries) = count(&root);
        eprintln!("{file}: db '{}', {groups} groups, {entries} entries", db.name());
        assert!(groups >= 1, "{file}");
    }
}

#[test]
fn wrong_password_is_reported() {
    for file in ["Format300.kdbx", "Format400.kdbx"] {
        match Database::open(&data(file), &key(Some("definitely wrong"), None)) {
            Err(Error::WrongKey) => {}
            other => panic!("{file}: expected WrongKey, got {:?}", other.map(|_| ())),
        }
    }
}

#[test]
fn broken_header_hash_is_detected() {
    let r = Database::open(&data("BrokenHeaderHash.kdbx"), &key(Some(""), None));
    assert!(matches!(r, Err(Error::Format(_))), "got {:?}", r.map(|_| ()));
}

#[test]
fn protected_values_are_decrypted() {
    let db = Database::open(&data("ProtectedStrings.kdbx"), &key(Some("masterpw"), None)).unwrap();
    let root = db.root_group().unwrap();
    let e = &root.entries[0];
    assert!(e.fields.iter().any(|f| f.protected && !f.value.is_empty()), "{e:?}");
    assert!(!e.field("Password").starts_with("==") && !e.field("Password").is_empty());
}

#[test]
fn load_save_load_keeps_everything() {
    for &(file, pw, kf, _) in CASES {
        let k = key(pw, kf);
        let db = Database::open(&data(file), &k).unwrap();
        let bytes = db.to_bytes(&k).unwrap();
        let db2 = Database::open(&bytes, &k).unwrap_or_else(|e| panic!("{file} after save: {e}"));
        let (mut a, mut b) = (db.xml.clone(), db2.xml.clone());
        // Only the header hash (KDBX 3) legitimately changes.
        for t in [&mut a, &mut b] {
            if let Some(m) = t.child_mut("Meta") {
                m.children.retain(|c| c.name != "HeaderHash");
            }
        }
        assert_eq!(a, b, "{file}: XML changed");
        assert_eq!(db.binaries, db2.binaries, "{file}: attachments changed");
        assert_eq!(db.header.major, db2.header.major);
    }
}

fn add_entry(db: &mut Database, title: &str, password: &str) {
    let mut e = Element::new("Entry");
    e.children.push(Element::leaf("UUID", "AAAAAAAAAAAAAAAAAAAAAA=="));
    for (k, v, p) in [("Title", title, false), ("UserName", "me", false), ("Password", password, true)] {
        let mut s = Element::new("String");
        s.children.push(Element::leaf("Key", k));
        let mut val = Element::leaf("Value", v);
        if p {
            val.set_attr("Protected", "True");
        }
        s.children.push(val);
        e.children.push(s);
    }
    db.xml.child_mut("Root").unwrap().child_mut("Group").unwrap().children.push(e);
}

#[test]
fn new_databases_roundtrip_in_both_versions() {
    for major in [3, 4] {
        let mut db = Database::new(major, "Test");
        db.header.transform_rounds = 1000;
        add_entry(&mut db, "Mail", "p@ss <&> \"wörd\" 密码");
        for cipher_chacha in [false, true] {
            if cipher_chacha {
                db.header.cipher = [0xD6, 0x03, 0x8A, 0x2B, 0x8B, 0x6F, 0x4C, 0xB5, 0xA5, 0x24, 0x33, 0x9A, 0x31, 0xDB, 0xB5, 0x9A];
            }
            let k = CompositeKey::new(Some("secret"), None).unwrap();
            let bytes = db.to_bytes(&k).unwrap();
            let back = Database::open(&bytes, &k).unwrap();
            let root = back.root_group().unwrap();
            assert_eq!(root.entries[0].field("Password"), "p@ss <&> \"wörd\" 密码");
            assert!(root.entries[0].fields.iter().any(|f| f.key == "Password" && f.protected));
            assert!(matches!(Database::open(&bytes, &CompositeKey::new(Some("nope"), None).unwrap()), Err(Error::WrongKey)));
            // The password must not appear in the file in clear text.
            assert!(!bytes.windows(4).any(|w| w == b"p@ss"));
        }
    }
}

#[test]
fn every_save_uses_new_random_values() {
    let db = Database::new(4, "T");
    let k = CompositeKey::new(Some("x"), None).unwrap();
    assert_ne!(db.to_bytes(&k).unwrap(), db.to_bytes(&k).unwrap());
}

/// The sample key files are attached to old KDBX 2.x databases we do not read,
/// so check them against our own databases: each kind must give a stable key.
#[test]
fn all_key_file_kinds_work() {
    for kf in ["FileKeyXml.key", "FileKeyXmlV2.keyx", "FileKeyHex.key", "FileKeyBinary.key", "FileKeyHashed.key"] {
        for major in [3, 4] {
            let mut db = Database::new(major, "K");
            db.header.transform_rounds = 100;
            let k = key(Some("pw"), Some(kf));
            let back = Database::open(&db.to_bytes(&k).unwrap(), &k).unwrap_or_else(|e| panic!("{kf}: {e}"));
            assert_eq!(back.name(), "K");
            // password alone must not open it
            assert!(matches!(Database::open(&db.to_bytes(&k).unwrap(), &key(Some("pw"), None)), Err(Error::WrongKey)), "{kf}");
        }
    }
}
