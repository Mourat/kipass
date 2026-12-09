//! Pick a target group ("Move to group"), showing the main window's group tree.

use crate::strings::tr;
use crate::strings;
use gtk4::{self as gtk, prelude::*};

/// `model` is the main group tree (icon, name, group index); `on_pick` gets the group index.
pub fn show(parent: &gtk::Window, model: &gtk::TreeStore, on_pick: impl Fn(u32) + 'static) {
    let win = gtk::Window::builder().transient_for(parent).modal(true).title(strings::plain("KPRes.SelectGroup", tr("Select Group"))).default_width(320).default_height(380).build();
    let view = gtk::TreeView::with_model(model);
    view.set_headers_visible(false);
    let col = gtk::TreeViewColumn::new();
    let pix = gtk::CellRendererPixbuf::new();
    let txt = gtk::CellRendererText::new();
    col.pack_start(&pix, false);
    col.pack_start(&txt, true);
    col.add_attribute(&pix, "gicon", 0);
    col.add_attribute(&txt, "text", 1);
    view.append_column(&col);
    view.expand_all();
    let scroll = gtk::ScrolledWindow::builder().child(&view).vexpand(true).has_frame(true).build();
    let ok = gtk::Button::with_label("OK");
    ok.add_css_class("suggested-action");
    let cancel = gtk::Button::with_label(tr("Cancel"));
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    buttons.append(&ok);
    buttons.append(&cancel);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    for set in [gtk::Widget::set_margin_top, gtk::Widget::set_margin_bottom, gtk::Widget::set_margin_start, gtk::Widget::set_margin_end] {
        set(root.upcast_ref(), 12);
    }
    root.append(&scroll);
    root.append(&buttons);
    win.set_child(Some(&root));
    {
        let win = win.clone();
        cancel.connect_clicked(move |_| win.close());
    }
    let pick = {
        let (win, view) = (win.clone(), view.clone());
        std::rc::Rc::new(move || {
            if let Some((m, it)) = view.selection().selected() {
                on_pick(m.get::<u32>(&it, 2));
                win.close();
            }
        })
    };
    let p = pick.clone();
    ok.connect_clicked(move |_| p());
    view.connect_row_activated(move |_, _, _| pick());
    win.present();
}
