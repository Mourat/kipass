//! Writes small test databases (test password "test-pass") into the given folder.
//! Used to check our files with other KeePass implementations.
use kdbx::{xml::Element, CompositeKey, Database};

fn main() {
    let dir = std::env::args().nth(1).expect("usage: make_test_db <folder>");
    let key = CompositeKey::new(Some("test-pass"), None).unwrap();
    for major in [3u16, 4] {
        let mut db = Database::new(major, "Interop");
        db.header.transform_rounds = 1000;
        let mut e = Element::new("Entry");
        e.children.push(Element::leaf("UUID", "AAAAAAAAAAAAAAAAAAAAAA=="));
        for (k, v, p) in [("Title", "Mail", false), ("UserName", "me", false), ("Password", "s3cret-ä密", true)] {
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
        // Exercise the editing code too: change the password (history), add and delete an entry (recycle bin).
        let root = db.root_group().unwrap().uuid;
        let mut first = db.root_group().unwrap().entries.remove(0);
        first.fields[2].value = "changed-pw".into();
        db.update_entry(&first, 1_800_000_000).unwrap();
        let mut gone = db.new_entry();
        gone.fields[0].value = "ToDelete".into();
        let gone_id = db.add_entry(&root, &gone, 1_800_000_001).unwrap();
        db.delete_entry(&gone_id, 1_800_000_002, "Recycle Bin").unwrap();
        db.add_group(&root, "Subgroup", 12, "", 1_800_000_003).unwrap();
        let mut first = db.root_group().unwrap().entries.remove(0);
        first.fields.push(kdbx::Field { key: "TimeOtp-Secret-Base32".into(), value: "JBSWY3DPEHPK3PXP".into(), protected: true });
        db.update_entry(&first, 1_800_000_003).unwrap();
        let mut cyr = db.new_entry();
        cyr.fields[0].value = "Кириллица".into();
        cyr.fields[1].value = "иван".into();
        db.add_entry(&root, &cyr, 1_800_000_003).unwrap();
        db.set_attachments(&first.uuid, &[("readme.txt".into(), Some(b"test attachment".to_vec()))], true, 1_800_000_004).unwrap();
        kdbx::write_file_safely(&std::path::Path::new(&dir).join(format!("ours{major}.kdbx")), &db.to_bytes(&key).unwrap()).unwrap();
    }
}
