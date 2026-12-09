//! Prints the group tree and entry titles of a database (never passwords).
//! Usage: dump <file.kdbx> <password> [key file]
use kdbx::{CompositeKey, Database, Group};

fn show(g: &Group, depth: usize) {
    println!("{}[{}] {} entries", "  ".repeat(depth), g.name, g.entries.len());
    for e in &g.entries {
        println!("{}- {} ({})", "  ".repeat(depth + 1), e.field("Title"), e.field("UserName"));
    }
    g.groups.iter().for_each(|s| show(s, depth + 1));
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let kf = a.get(3).map(|p| std::fs::read(p).expect("key file"));
    let key = CompositeKey::new(Some(&a[2]), kf.as_deref()).expect("key");
    let db = Database::open(&std::fs::read(&a[1]).expect("file"), &key).unwrap_or_else(|e| panic!("{e}"));
    println!("{} (KDBX {}.{})", db.name(), db.header.major, db.header.minor);
    show(&db.root_group().expect("no root group"), 0);
}
