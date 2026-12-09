//! "Which entry?" window of global auto-type (KeePass `AutoTypeCtxForm`).

use crate::strings::tr;
use gtk4::{self as gtk, glib, prelude::*};
use kdbx::Entry;
use std::rc::Rc;

/// `on_pick` gets the index into `items`. The window has no parent on purpose: when it closes,
/// GNOME gives the focus back to the window the user wants to type into, not to KiPass.
pub fn show(window_title: Option<&str>, items: &[Entry], on_pick: impl Fn(usize) + 'static) {
    let win = gtk::Window::builder().title(tr("Auto-Type: Select an Entry")).default_width(560).default_height(380).build();
    let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
    for set in [gtk::Widget::set_margin_top, gtk::Widget::set_margin_bottom, gtk::Widget::set_margin_start, gtk::Widget::set_margin_end] {
        set(root.upcast_ref(), 12);
    }
    let what = match window_title {
        Some(t) => tr("Window: “{t}”. No single matching entry was found, choose one.").replace("{t}", t),
        None => tr("KiPass does not know the title of the active window (the GNOME extension is not enabled). Choose an entry.").into(),
    };
    root.append(&gtk::Label::builder().label(what).wrap(true).xalign(0.0).build());
    let search = gtk::SearchEntry::new();
    root.append(&search);

    // columns: title, user name, URL, index into `items`
    let store = gtk::ListStore::new(&[String::static_type(), String::static_type(), String::static_type(), u32::static_type()]);
    for (i, e) in items.iter().enumerate() {
        store.insert_with_values(None, &[(0, &e.field("Title")), (1, &e.field("UserName")), (2, &e.field("URL")), (3, &(i as u32))]);
    }
    let filter = gtk::TreeModelFilter::new(&store, None);
    {
        let search = search.clone();
        filter.set_visible_func(move |m, it| {
            let q = search.text().to_lowercase();
            q.is_empty() || (0..3).any(|c| m.get::<String>(it, c).to_lowercase().contains(&q))
        });
    }
    let view = gtk::TreeView::with_model(&filter);
    for (i, t) in [(0, tr("Title")), (1, tr("User Name")), (2, "URL")] {
        let c = gtk::TreeViewColumn::new();
        c.set_title(t);
        c.set_resizable(true);
        c.set_expand(i != 1);
        let r = gtk::CellRendererText::new();
        r.set_ellipsize(gtk::pango::EllipsizeMode::End);
        c.pack_start(&r, true);
        c.add_attribute(&r, "text", i);
        view.append_column(&c);
    }
    let select_first = {
        let (view, filter) = (view.clone(), filter.clone());
        move || {
            if let Some(it) = filter.iter_first() {
                view.selection().select_iter(&it);
            }
        }
    };
    select_first();
    {
        let (f, sf) = (filter.clone(), select_first.clone());
        search.connect_search_changed(move |_| {
            f.refilter();
            sf();
        });
    }
    root.append(&gtk::ScrolledWindow::builder().child(&view).vexpand(true).has_frame(true).build());

    let ok = gtk::Button::with_label(tr("Type"));
    ok.add_css_class("suggested-action");
    let cancel = gtk::Button::with_label(tr("Cancel"));
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    buttons.append(&ok);
    buttons.append(&cancel);
    root.append(&buttons);
    win.set_child(Some(&root));
    win.set_default_widget(Some(&ok));

    let pick = {
        let (win, view) = (win.clone(), view.clone());
        Rc::new(move || {
            let Some((m, it)) = view.selection().selected() else { return };
            let i = m.get::<u32>(&it, 3) as usize;
            win.close();
            on_pick(i);
        })
    };
    let p = pick.clone();
    ok.connect_clicked(move |_| p());
    let p = pick.clone();
    view.connect_row_activated(move |_, _, _| p());
    let p = pick.clone();
    search.connect_activate(move |_| p());
    {
        let win = win.clone();
        cancel.connect_clicked(move |_| win.close());
    }
    let keys = gtk::EventControllerKey::new();
    {
        let win = win.clone();
        keys.connect_key_pressed(move |_, k, _, _| {
            if k == gtk::gdk::Key::Escape {
                win.close();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }
    win.add_controller(keys);
    win.present();
    search.grab_focus();
}
