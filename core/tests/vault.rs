//! Runs on databases made here, with made-up passwords.

use kdbx::{CompositeKey, Database, Error};
use kipass_core::{move_entry, Vault};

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
fn moves_an_entry_and_keeps_the_rest() {
    let file = demo();
    let old = Vault::open(&file, Some("demo"), None).unwrap();
    let (id, root) = (old.search("банк", 0).remove(0), old.tree()["root"]["id"].as_str().unwrap().to_string());
    let data = move_entry(&file, &old.key(), &id, &root, 0).unwrap();
    let new = Vault::open(&data, Some("demo"), None).unwrap();
    assert_eq!(new.entry(&id).unwrap()["path"], serde_json::json!([]));
    assert_eq!(new.value(&id, "Password"), Some("s3cret"));
    assert_eq!(new.entry(&id).unwrap()["fields"], old.entry(&id).unwrap()["fields"]);
    assert!(move_entry(&data, &old.key(), &id, "no such group", 0).is_err());
    assert!(move_entry(&data, &[7; 32], &id, &root, 0).is_err());
}
