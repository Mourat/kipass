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
