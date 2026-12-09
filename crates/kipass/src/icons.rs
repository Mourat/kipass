//! KeePass icons (GPL-2.0-or-later, from the KeePass 2.60 source) embedded in the program.

use gtk4::{gdk, gio, glib, prelude::*};
use std::{cell::RefCell, collections::HashMap};

include!(concat!(env!("OUT_DIR"), "/icons.rs"));

thread_local! {
    static CACHE: RefCell<HashMap<String, gdk::Texture>> = RefCell::new(HashMap::new());
}

fn texture(key: &str, find: impl Fn() -> Option<&'static [u8]>) -> Option<gdk::Texture> {
    CACHE.with(|c| {
        if let Some(t) = c.borrow().get(key) {
            return Some(t.clone());
        }
        let t = gdk::Texture::from_bytes(&glib::Bytes::from_static(find()?)).ok()?;
        c.borrow_mut().insert(key.to_string(), t.clone());
        Some(t)
    })
}

/// Standard entry/group icon number 0..=68, as stored in the database.
pub fn client(id: u32) -> Option<gio::Icon> {
    let prefix = format!("C{id:02}_");
    texture(&prefix, || CLIENT.iter().find(|(n, _)| n.starts_with(&prefix)).map(|(_, d)| *d)).map(|t| t.upcast())
}

/// Custom icon stored inside the database (PNG).
pub fn from_png(png: Vec<u8>) -> Option<gio::Icon> {
    gdk::Texture::from_bytes(&glib::Bytes::from_owned(png)).ok().map(|t| t.upcast())
}

/// Toolbar icon such as `B16x16_FileNew`.
pub fn toolbar(name: &str) -> Option<gdk::Texture> {
    texture(name, || TOOLBAR.iter().find(|(n, _)| *n == name).map(|(_, d)| *d))
}
