//! The UniFFI layer end to end, on a database made here with a made-up password.
#![cfg(feature = "ffi")]

use kipass_core::ffi::*;

#[test]
fn creates_saves_reopens_and_rejects_a_wrong_password() {
    let file = create_database("Demo".into(), "demo".into()).unwrap();
    let key = make_key("demo".into(), None).unwrap();
    let db = OpenDatabase::open(file.clone(), Some("demo".into()), None).unwrap();
    let tree: serde_json::Value = serde_json::from_str(&db.tree()).unwrap();
    let root = tree["root"]["id"].as_str().unwrap().to_string();

    let edit = format!(r#"{{"id":null,"group":"{root}","fields":[{{"key":"Title","value":"Mail","secret":false}},{{"key":"Password","value":"p4ss","secret":true}}]}}"#);
    let saved = save_entry(file.clone(), key.clone(), edit, 10).unwrap();
    let db = OpenDatabase::open_saved(saved, db.key()).unwrap();
    let found = db.search("mail".into(), 0);
    assert_eq!(found.len(), 1);
    assert_eq!(db.value(found[0].clone(), "Password".into()).as_deref(), Some("p4ss"));

    assert!(matches!(OpenDatabase::open(file, Some("nope".into()), None), Err(KipassError::WrongKey)));
    assert!(matches!(OpenDatabase::open(b"not a database".to_vec(), Some("x".into()), None), Err(KipassError::Damaged { .. })));
}
