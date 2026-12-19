//! Add or edit a group (KeePass `GroupForm`).

use crate::strings::tr;
use crate::{iconpick, strings};
use gtk4::{self as gtk, prelude::*};
use std::{cell::Cell, rc::Rc};

pub struct GroupData {
    pub name: String,
    pub notes: String,
    pub icon_id: u32,
    /// Open to AI agents: they get a read-only copy of the group with the agents' code.
    pub agents: bool,
    /// The agents' code, once one was made; shown so it can be given to an agent again.
    pub code: Option<String>,
    /// The user asked for a new agents' code.
    pub new_code: bool,
}

pub fn show(parent: &gtk::Window, title: &str, initial: GroupData, copy: impl Fn(String) + 'static, on_ok: impl Fn(GroupData) + 'static) {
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

    let agents = gtk::CheckButton::with_mnemonic(tr("Open to _AI agents"));
    agents.set_active(initial.agents);
    let hint = gtk::Label::new(Some(tr("Agents get a read-only copy of this group and the groups in it, opened with the agents' code. They never get the master password.")));
    hint.set_wrap(true);
    hint.set_max_width_chars(48);
    hint.set_xalign(0.0);
    hint.add_css_class("dim-label");
    let agents_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
    agents_box.append(&agents);
    agents_box.append(&hint);
    let new_code = Rc::new(Cell::new(false));
    if let Some(code) = initial.code.clone() {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.append(&gtk::Label::new(Some(tr("Agents' code:"))));
        let shown = gtk::Label::new(Some(&code));
        shown.set_selectable(true);
        shown.add_css_class("monospace");
        row.append(&shown);
        let copy_btn = gtk::Button::with_label(tr("Copy code"));
        copy_btn.connect_clicked(move |_| copy(code.clone()));
        row.append(&copy_btn);
        let renew = gtk::Button::with_label(tr("New code"));
        {
            let (new_code, shown, copy_btn) = (new_code.clone(), shown.clone(), copy_btn.clone());
            renew.connect_clicked(move |b| {
                new_code.set(true);
                shown.set_text(tr("A new code is made when you click OK. Agents need the new code."));
                shown.set_wrap(true);
                shown.set_max_width_chars(30);
                copy_btn.set_visible(false);
                b.set_visible(false);
            });
        }
        row.append(&renew);
        agents_box.append(&row);
    }
    grid.attach(&agents_box, 1, 3, 1, 1);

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
    grid.attach(&buttons, 0, 4, 2, 1);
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
                agents: agents.is_active(),
                code: None,
                new_code: new_code.get(),
            });
            win.close();
        });
    }
    win.present();
}
