//! Runs on databases made here, with made-up passwords.

use kdbx::{CompositeKey, Database, Error};
use kipass_core::{save_entry, set_groups, Vault};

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

#[test]
fn adds_and_changes_entries() {
    let data = demo();
    let v = Vault::open(&data, Some("demo"), None).unwrap();
    let key = v.key();
    let bank = v.tree()["root"]["groups"][0]["id"].as_str().unwrap().to_string();
    let id = v.search("банк", 0)[0].clone();
    let fields = r#"[{"key":"Title","value":"Почта","secret":false},{"key":"Password","value":"p4ss","secret":false},
        {"key":"PIN","value":"1234","secret":true},{"key":" ","value":"dropped","secret":false}]"#;

    let added = save_entry(&data, &key, &format!(r#"{{"id":null,"group":"{bank}","fields":{fields}}}"#), 10).unwrap();
    let v = Vault::open_saved(&added, &key).unwrap();
    let new = v.search("почта", 0);
    assert_eq!(new.len(), 1);
    assert_eq!(v.value(&new[0], "Password"), Some("p4ss"));
    let e = v.entry(&new[0]).unwrap();
    assert_eq!(e["path"], serde_json::json!(["Bank"]));
    let pin = e["fields"].as_array().unwrap().iter().find(|f| f["key"] == "PIN").unwrap();
    assert_eq!(pin["secret"], true);
    assert!(!added.windows(7).any(|w| w == b"dropped"));

    let changed = save_entry(&data, &key, &format!(r#"{{"id":"{id}","group":"","fields":{fields}}}"#), 10).unwrap();
    let v = Vault::open_saved(&changed, &key).unwrap();
    assert_eq!(v.search("банк", 0).len(), 0);
    assert_eq!(v.value(&id, "Title"), Some("Почта"));
    assert_eq!(v.value(&id, "UserName"), Some(""));

    assert!(save_entry(&data, &key, r#"{"id":"nope","group":"","fields":[]}"#, 10).is_err());
    assert!(save_entry(&data, &key, "{", 10).is_err());
    assert_eq!(kipass_core::generate("{}").unwrap().len(), 20);
}

#[test]
fn deletes_renames_and_attaches() {
    use kipass_core::{delete, save_group};
    let data = demo();
    let v = Vault::open(&data, Some("demo"), None).unwrap();
    let key = v.key();
    let bank = v.tree()["root"]["groups"][0]["id"].as_str().unwrap().to_string();
    let root = v.tree()["root"]["id"].as_str().unwrap().to_string();
    let id = v.search("банк", 0)[0].clone();

    // Icon, expiry and a new file; then the file is kept by name and another one dropped.
    let edit = |extra: &str| format!(r#"{{"id":"{id}","fields":[{{"key":"Title","value":"Bank","secret":false}}]{extra}}}"#);
    let one = save_entry(&data, &key, &edit(r#","icon":12,"expiry":1900000000,"attachments":[{"name":"a.txt","data":"aGVsbG8="}]"#), 5).unwrap();
    let v = Vault::open_saved(&one, &key).unwrap();
    assert_eq!(v.attachment(&id, "a.txt").as_deref(), Some(&b"hello"[..]));
    let e = v.entry(&id).unwrap();
    assert_eq!(e["expiry"], 1900000000);
    assert_eq!(v.tree()["root"]["groups"][0]["entries"][0]["icon"], 12);
    let two = save_entry(&one, &key, &edit(r#","expiry":null,"attachments":[{"name":"a.txt","data":null}]"#), 6).unwrap();
    let v = Vault::open_saved(&two, &key).unwrap();
    assert_eq!(v.attachment(&id, "a.txt").as_deref(), Some(&b"hello"[..]));
    assert!(v.entry(&id).unwrap()["expiry"].is_null());
    let three = save_entry(&two, &key, &edit(r#","attachments":[]"#), 7).unwrap();
    assert!(Vault::open_saved(&three, &key).unwrap().attachment(&id, "a.txt").is_none());

    // Groups: new, renamed, deleted with its entry into the bin.
    let g = save_group(&data, &key, None, &root, " Работа ", "", 5).unwrap();
    let v = Vault::open_saved(&g, &key).unwrap();
    assert!(v.tree().to_string().contains(r#""name":"Работа""#));
    assert!(save_group(&data, &key, None, &root, "  ", "", 5).is_err());
    let r = save_group(&data, &key, Some(&bank), &root, "Банки", "", 5).unwrap();
    assert!(Vault::open_saved(&r, &key).unwrap().tree().to_string().contains(r#""name":"Банки""#));
    let d = delete(&data, &key, &bank, true, "Корзина", 5).unwrap();
    let v = Vault::open_saved(&d, &key).unwrap();
    assert!(v.search("банк", 0).is_empty());
    assert!(v.tree()["bin"].is_string());
    let d = delete(&data, &key, &id, false, "Корзина", 5).unwrap();
    assert!(Vault::open_saved(&d, &key).unwrap().search("банк", 0).is_empty());
    assert!(delete(&data, &key, "nope", false, "Корзина", 5).is_err());
}

#[test]
fn reads_keys_and_google_authenticator_exports() {
    use kipass_core::{import_codes, migration, otp_fields};
    let f = otp_fields("otpauth://totp/Ex:a?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&digits=8").unwrap();
    assert!(f.contains(&("TimeOtp-Length", "8".into())));
    assert!(otp_fields(" gezd gnbv gy3t qojq gezd gnbv gy3t qojq ").is_some());
    assert!(otp_fields("hello").is_none() && otp_fields("https://x").is_none());

    // One TOTP account and one HOTP account, as Google Authenticator writes them.
    let msg = |secret: &[u8], name: &str, kind: u8| {
        let mut p = vec![0x0a, secret.len() as u8];
        p.extend(secret);
        p.extend([0x12, name.len() as u8]);
        p.extend(name.as_bytes());
        p.extend([0x1a, 7]);
        p.extend(b"Example");
        p.extend([0x20, 1, 0x28, 1, 0x30, kind]);
        let mut m = vec![0x0a, p.len() as u8];
        m.extend(p);
        m
    };
    let mut payload = msg(b"12345678901234567890", "Example:alice", 2);
    payload.extend(msg(b"12345678901234567890", "bob", 1));
    payload.extend([0x10, 1]);
    let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &payload);
    let uri = format!("otpauth-migration://offline?data={}", b64.replace('+', "%2B").replace('/', "%2F").replace('=', "%3D"));
    let (found, skipped) = migration(&uri).unwrap();
    assert_eq!((found.len(), skipped), (1, 1));
    assert_eq!((found[0].title.as_str(), found[0].user.as_str()), ("Example", "alice"));
    assert!(migration("otpauth-migration://offline?data=%%%").is_none());

    let data = demo();
    let v = Vault::open(&data, Some("demo"), None).unwrap();
    let key = v.key();
    let root = v.tree()["root"]["id"].as_str().unwrap().to_string();
    let new = import_codes(&data, &key, &root, &uri, 5).unwrap();
    let v = Vault::open_saved(&new, &key).unwrap();
    let id = v.search("alice", 0);
    assert_eq!(id.len(), 1);
    assert_eq!(v.totp(&id[0], 59).unwrap().0, "287082");
    assert!(v.tree().to_string().contains(r#""totp":true"#));
    assert!(!v.entry(&id[0]).unwrap().to_string().contains("GEZDGNBV"));
}

#[test]
fn generator_history_bin_copy_and_key() {
    let p = kipass_core::generate(r#"{"length": 32, "upper": false, "lower": false, "digits": true}"#).unwrap();
    assert!(p.len() == 32 && p.chars().all(|c| c.is_ascii_digit()));
    assert!(kipass_core::generate(r#"{"upper": false, "lower": false, "digits": false}"#).is_none());
    assert_eq!(kipass_core::quality(""), 0);
    assert!(kipass_core::quality("Abc1!xyz") > kipass_core::quality("abcdefgh"));

    let pw = kipass_core::make_key("test", None).unwrap();
    let data = kipass_core::create("Test", "test").unwrap();
    let v = kipass_core::Vault::open(&data, Some("test"), None).unwrap();
    let root = v.tree()["root"]["id"].as_str().unwrap().to_string();
    let data = kipass_core::save_entry(&data, &pw, &format!(r#"{{"group": "{root}", "fields": [{{"key": "Title", "value": "Old"}}, {{"key": "Password", "value": "one", "secret": true}}]}}"#), 100).unwrap();
    let id = kipass_core::Vault::open(&data, Some("test"), None).unwrap().tree()["root"]["entries"][0]["id"].as_str().unwrap().to_string();
    let data = kipass_core::save_entry(&data, &pw, &format!(r#"{{"id": "{id}", "fields": [{{"key": "Title", "value": "New"}}, {{"key": "Password", "value": "two", "secret": true}}]}}"#), 200).unwrap();
    let v = kipass_core::Vault::open(&data, Some("test"), None).unwrap();
    let h = v.history(&id);
    assert_eq!((h[0]["title"].as_str(), h[0]["samePassword"].as_bool()), (Some("Old"), Some(false)));

    let data = kipass_core::restore(&data, &pw, &id, 0, 300).unwrap();
    let v = kipass_core::Vault::open(&data, Some("test"), None).unwrap();
    assert_eq!(v.value(&id, "Password"), Some("one"));
    assert_eq!(v.history(&id).as_array().unwrap().len(), 2);

    let data = kipass_core::duplicate(&data, &pw, &id, " - copy", 400).unwrap();
    let data = kipass_core::delete(&data, &pw, &id, false, "Bin", 500).unwrap();
    let t = kipass_core::Vault::open(&data, Some("test"), None).unwrap().tree();
    let bin = t["bin"].as_str().unwrap().to_string();
    assert_eq!(t["root"]["entries"].as_array().unwrap().len(), 1);
    let data = kipass_core::move_entry(&data, &pw, &id, &root, 600).unwrap();
    assert_eq!(kipass_core::Vault::open(&data, Some("test"), None).unwrap().tree()["root"]["entries"].as_array().unwrap().len(), 2);
    let data = kipass_core::delete(&data, &pw, &id, false, "Bin", 700).unwrap();
    let data = kipass_core::empty_bin(&data, &pw, 800).unwrap();
    let t = kipass_core::Vault::open(&data, Some("test"), None).unwrap().tree();
    let bin_group = t["root"]["groups"].as_array().unwrap().iter().find(|g| g["id"] == bin.as_str()).unwrap().clone();
    assert!(bin_group["entries"].as_array().unwrap().is_empty());
    assert!(kipass_core::Vault::open(&data, Some("test"), None).unwrap().entry(&id).is_none());

    let new = kipass_core::make_key("other", None).unwrap();
    let data = kipass_core::change_key(&data, &pw, &new, 900).unwrap();
    assert!(kipass_core::Vault::open(&data, Some("test"), None).is_err());
    assert!(kipass_core::Vault::open(&data, Some("other"), None).is_ok());
}

#[test]
fn icons_of_the_kipass_set() {
    let pw = kipass_core::make_key("test", None).unwrap();
    let data = kipass_core::create("Test", "test").unwrap();
    let root = Vault::open(&data, Some("test"), None).unwrap().tree()["root"]["id"].as_str().unwrap().to_string();
    // A 1x1 PNG.
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let icon = format!(r#"{{"custom": {{"name": "shopping_cart", "png": "{png}"}}}}"#);
    let data = kipass_core::save_group(&data, &pw, None, &root, "Покупки", &icon, 10).unwrap();
    let data = kipass_core::save_entry(&data, &pw, &format!(r#"{{"group": "{root}", "fields": [{{"key": "Title", "value": "Shop"}}], "icon": 0, "custom": {{"name": "shopping_cart", "png": "{png}"}}}}"#), 20).unwrap();
    let t = Vault::open(&data, Some("test"), None).unwrap().tree();
    let id = t["icons"].as_object().unwrap().iter().find(|(_, n)| *n == "shopping_cart").unwrap().0.clone();
    assert_eq!(t["icons"].as_object().unwrap().len(), 1, "one picture for both");
    let g = &t["root"]["groups"].as_array().unwrap().iter().find(|g| g["name"] == "Покупки").unwrap().clone();
    assert_eq!(g["custom"], id.as_str());
    let e = t["root"]["entries"][0].clone();
    assert_eq!(e["custom"], id.as_str());
    // Back to a standard icon; renaming without an icon keeps it.
    let eid = e["id"].as_str().unwrap();
    let data = kipass_core::save_entry(&data, &pw, &format!(r#"{{"id": "{eid}", "fields": [{{"key": "Title", "value": "Shop"}}], "icon": 1, "custom": null}}"#), 30).unwrap();
    let gid = g["id"].as_str().unwrap();
    let data = kipass_core::save_group(&data, &pw, Some(gid), &root, "Магазины", "", 40).unwrap();
    let t = Vault::open(&data, Some("test"), None).unwrap().tree();
    assert!(t["root"]["entries"][0]["custom"].is_null());
    assert_eq!(t["root"]["groups"].as_array().unwrap().iter().find(|g| g["name"] == "Магазины").unwrap()["custom"], id.as_str());
    assert!(kipass_core::save_group(&data, &pw, None, &root, "X", r#"{"custom": {"name": "x", "png": "AAAA"}}"#, 50).is_err());
}
