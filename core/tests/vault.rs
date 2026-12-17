//! Runs on databases made here, with made-up passwords.

use kdbx::{CompositeKey, Database, Error};
use kipass_core::{set_groups, Vault};

fn demo() -> Vec<u8> {
    let mut db = Database::new(4, "Demo");
    db.set_argon2_cost(1 << 20, 1);
    let root = db.root_group().unwrap().uuid;
    let bank = db.add_group(&root, "Bank", 37, "", 0).unwrap();
    let mut e = db.new_entry();
    for (k, v) in [("Title", "Мой банк 🏦"), ("UserName", "john"), ("Password", "s3cret"), ("URL", "https://bank.example")] {
        match e.fields.iter_mut().find(|f| f.key == k) {
            Some(f) => f.value = v.into(),
            None => e.fields.push(kdbx::Field { key: k.into(), value: v.into(), protected: k == "Password" }),
        }
    }
    e.fields.push(kdbx::Field { key: "otp".into(), value: "otpauth://totp/x?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&digits=8".into(), protected: false });
    db.add_entry(&bank, &e, 0).unwrap();
    db.to_bytes(&CompositeKey::new(Some("demo"), None).unwrap()).unwrap()
}

#[test]
fn shows_names_but_never_secrets() {
    let v = Vault::open(&demo(), Some("demo"), None).unwrap();
    let id = v.search("банк", 0);
    assert_eq!(id.len(), 1);
    let entry = v.entry(&id[0]).unwrap();
    assert_eq!(entry["path"], serde_json::json!(["Bank"]));
    for text in [v.tree().to_string(), entry.to_string()] {
        assert!(!text.contains("s3cret") && !text.contains("GEZDGNBV"), "{text}");
    }
    assert!(v.tree().to_string().contains("Мой банк 🏦"));
    assert!(v.search("s3cret", 0).is_empty());
    assert_eq!(v.value(&id[0], "Password"), Some("s3cret"));
    assert_eq!(v.totp(&id[0], 59), Some(("94287082".into(), 1, 30)));
    assert_eq!(v.entry("nope"), None);
}

#[test]
fn opens_with_a_saved_key() {
    let key = Vault::open(&demo(), Some("demo"), None).unwrap().key();
    assert!(Vault::open_saved(&demo(), &key).is_ok());
    assert!(matches!(Vault::open_saved(&demo(), &[7; 32]), Err(Error::WrongKey)));
}

#[test]
fn tells_a_wrong_password_from_a_damaged_file() {
    let data = demo();
    assert!(matches!(Vault::open(&data, Some("no"), None), Err(Error::WrongKey)));
    assert!(!matches!(Vault::open(&data[..data.len() / 2], Some("demo"), None), Ok(_) | Err(Error::WrongKey)));
    assert!(matches!(Vault::open(b"hello", Some("demo"), None), Err(Error::Format(_))));
}

#[test]
fn puts_an_entry_into_several_groups_and_keeps_the_rest() {
    let key = CompositeKey::new(Some("demo"), None).unwrap();
    let mut db = Database::open(&demo(), &key).unwrap();
    let root = db.root_group().unwrap();
    let bank = root.groups.iter().find(|g| g.name == "Bank").unwrap();
    let mut e = bank.entries[0].clone();
    e.tags = vec!["my own".into()];
    let mail = db.add_group(&root.uuid, "Mail; work, home", 19, "", 0).unwrap();
    db.update_entry(&e, 0).unwrap();
    let file = db.to_bytes(&key).unwrap();
    let key = key.to_bytes();
    let old = Vault::open_saved(&file, &key).unwrap().entry(&e.uuid).unwrap();

    // Two groups: the second one is a tag.
    let two = set_groups(&file, &key, &e.uuid, &bank.uuid, &[&mail], 0).unwrap();
    let v = Vault::open(&two, Some("demo"), None).unwrap();
    let new = v.entry(&e.uuid).unwrap();
    assert_eq!((&new["path"], &new["tags"]), (&serde_json::json!(["Bank"]), &serde_json::json!(["my own", "Mail  work  home"])));
    assert_eq!(new["fields"], old["fields"]);
    assert_eq!(v.value(&e.uuid, "Password"), Some("s3cret"));

    // Only the second one: moved, and the tag is gone.
    let one = set_groups(&two, &key, &e.uuid, &mail, &[], 0).unwrap();
    let new = Vault::open_saved(&one, &key).unwrap().entry(&e.uuid).unwrap();
    assert_eq!((&new["path"], &new["tags"]), (&serde_json::json!(["Mail; work, home"]), &serde_json::json!(["my own"])));

    assert!(set_groups(&file, &key, &e.uuid, "no such group", &[], 0).is_err());
    assert!(set_groups(&file, &[7; 32], &e.uuid, &mail, &[], 0).is_err());
}
