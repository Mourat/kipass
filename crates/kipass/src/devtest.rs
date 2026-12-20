//! Debug builds only: lets a script open a TEST database and save window screenshots
//! without a screen or keyboard. Never compiled into release builds.

use gtk4::{self as gtk, graphene, prelude::*};

pub fn shoot(w: &impl IsA<gtk::Widget>, path: &str) {
    let paintable = gtk::WidgetPaintable::new(Some(w));
    let snap = gtk::Snapshot::new();
    paintable.snapshot(&snap, w.width() as f64, w.height() as f64);
    if let (Some(node), Some(native)) = (snap.to_node(), w.native()) {
        if let Some(r) = native.renderer() {
            r.render_texture(&node, None::<&graphene::Rect>).save_to_png(path).ok();
        }
    }
}

pub fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|s| !s.is_empty())
}

/// Writes a TEST database with made-up groups and entries; the password is "test-pass".
pub fn demo(path: &str, kind: &str) {
    use kdbx::{CompositeKey, Database};
    let key = CompositeKey::new(Some("test-pass"), None).unwrap();
    let mut db = Database::new(4, kind);
    db.set_argon2_cost(1 << 20, 2);
    let root = db.root_group().unwrap().uuid;
    let sets: &[(&str, u32, &[(&str, u32)])] = if kind == "agents" {
        &[("Services", 3, &[("Build server", 3), ("Mail relay", 19), ("Backup bucket", 27)]), ("Tokens", 0, &[("Docs API", 13), ("Issue tracker", 1)])]
    } else {
        &[
            ("Internet", 1, &[("Example Shop", 1), ("Video Club", 11), ("Forum", 5)]),
            ("Banking", 37, &[("Example Bank", 37), ("Card", 62)]),
            ("Mail", 19, &[("Personal mail", 19), ("Work mail", 25)]),
            ("Computers", 31, &[("Laptop login", 31), ("Home router", 3), ("Wi-Fi", 61)]),
        ]
    };
    for (name, icon, entries) in sets {
        let g = db.add_group(&root, name, *icon, "", 1_700_000_000).unwrap();
        for (title, icon) in *entries {
            let mut e = db.new_entry();
            e.icon_id = *icon;
            e.fields[0].value = title.to_string();
            e.fields[1].value = "demo".into();
            e.fields[2].value = "demo-secret".into();
            e.fields[3].value = "https://example.org".into();
            db.add_entry(&g, &e, 1_700_000_000).unwrap();
        }
    }
    db.save_to(&key, std::path::Path::new(path)).unwrap();
}

/// Every widget below `w`, depth first.
pub fn descendants(w: &gtk::Widget, out: &mut Vec<gtk::Widget>) {
    let mut c = w.first_child();
    while let Some(x) = c {
        out.push(x.clone());
        descendants(&x, out);
        c = x.next_sibling();
    }
}

/// In the open settings dialog: set the check box with this label and press OK.
pub fn settings_set(label: &str, on: bool) {
    let tops = gtk::Window::list_toplevels();
    let Some(d) = tops.iter().find(|w| w.is::<gtk::Window>() && !w.is::<gtk::ApplicationWindow>() && w.is_visible()) else { return };
    let mut all = Vec::new();
    descendants(d.upcast_ref(), &mut all);
    for w in &all {
        if let Some(c) = w.downcast_ref::<gtk::CheckButton>().filter(|c| c.label().as_deref() == Some(label)) {
            c.set_active(on);
        }
    }
    for w in &all {
        if let Some(b) = w.downcast_ref::<gtk::Button>().filter(|b| b.has_css_class("suggested-action")) {
            b.emit_clicked();
        }
    }
}
