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
        kdbx::write_file_safely(&std::path::Path::new(&dir).join(format!("ours{major}.kdbx")), &db.to_bytes(&key).unwrap()).unwrap();
    }
}
