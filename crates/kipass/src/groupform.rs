//! Add or edit a group (KeePass `GroupForm`).

use crate::strings::tr;
use crate::{iconpick, strings};
use gtk4::{self as gtk, prelude::*};
use std::{cell::Cell, rc::Rc};

pub struct GroupData {
    pub name: String,
    pub notes: String,
    pub icon_id: u32,
}

pub fn show(parent: &gtk::Window, title: &str, initial: GroupData, on_ok: impl Fn(GroupData) + 'static) {
    let win = gtk::Window::builder().transient_for(parent).modal(true).title(title).resizable(false).build();
    let grid = gtk::Grid::builder().row_spacing(8).column_spacing(10).margin_top(14).margin_bottom(14).margin_start(14).margin_end(14).build();
    let label = |key: &str, fallback: &str| {
        let l = gtk::Label::with_mnemonic(&strings::mnemonic(&format!("GroupForm.{key}"), fallback));
        l.set_xalign(0.0);
        l
    };
    let name = gtk::Entry::builder().text(&initial.name).width_chars(36).hexpand(true).activates_default(true).build();
    let icon_id = Rc::new(Cell::new(initial.icon_id));
    let icon_btn = gtk::Button::new();
    icon_btn.set_child(Some(&iconpick::image(initial.icon_id)));
    let notes = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).build();
    notes.buffer().set_text(&initial.notes);
    let notes_scroll = gtk::ScrolledWindow::builder().child(&notes).min_content_height(90).has_frame(true).build();

    let l = label("m_lblName", tr("_Name:"));
    l.set_mnemonic_widget(Some(&name));
    grid.attach(&l, 0, 0, 1, 1);
    grid.attach(&name, 1, 0, 1, 1);
    grid.attach(&label("m_lblIcon", tr("_Icon:")), 0, 1, 1, 1);
    icon_btn.set_halign(gtk::Align::Start);
    grid.attach(&icon_btn, 1, 1, 1, 1);
    let l = label("m_lblNotes", tr("N_otes:"));
    l.set_mnemonic_widget(Some(&notes));
    l.set_valign(gtk::Align::Start);
    grid.attach(&l, 0, 2, 1, 1);
    grid.attach(&notes_scroll, 1, 2, 1, 1);

    {
        let (win, icon_id, icon_btn) = (win.clone(), icon_id.clone(), icon_btn.clone());
        icon_btn.clone().connect_clicked(move |_| {
            let (icon_id, icon_btn) = (icon_id.clone(), icon_btn.clone());
            iconpick::show(&win, icon_id.get(), move |id| {
                icon_id.set(id);
                icon_btn.set_child(Some(&iconpick::image(id)));
            });
        });
    }

    let ok = gtk::Button::with_label(&strings::plain("GroupForm.m_btnOK", "OK"));
    ok.add_css_class("suggested-action");
    let cancel = gtk::Button::with_label(&strings::plain("GroupForm.m_btnCancel", "Cancel"));
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    buttons.append(&ok);
    buttons.append(&cancel);
    grid.attach(&buttons, 0, 3, 2, 1);
    win.set_child(Some(&grid));
    win.set_default_widget(Some(&ok));

    {
        let win = win.clone();
        cancel.connect_clicked(move |_| win.close());
    }
    {
        let win = win.clone();
        ok.connect_clicked(move |_| {
            let b = notes.buffer();
            on_ok(GroupData {
                name: name.text().to_string(),
                notes: b.text(&b.start_iter(), &b.end_iter(), false).to_string(),
                icon_id: icon_id.get(),
            });
            win.close();
        });
    }
    win.present();
}
