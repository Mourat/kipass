//! Choose an icon (KeePass `IconPickerForm`): suggestions for the title, the KiPass set, the 69 standard icon numbers of KeePass; all drawn as symbols.

use crate::{icons, strings};
use gtk4::{self as gtk, prelude::*};
use std::{cell::{Cell, RefCell}, rc::Rc};

pub const ICON_COUNT: u32 = 69;

/// Picture of standard icon `id`, `size` pixels wide.
fn picture(id: u32, tint: icons::Tint, size: i32) -> gtk::Image {
    let img = gtk::Image::from_gicon(&icons::badge(id, None, tint));
    img.set_pixel_size(size);
    img
}

/// Small picture of standard icon `id` for the icon button of an edit window.
pub fn image(id: u32) -> gtk::Image {
    picture(id, icons::Tint::Accent, 20)
}

/// What the user picked: a standard number or a symbol of the KiPass set.
#[derive(Clone, Copy)]
pub enum Pick {
    Standard(u32),
    Own(&'static str),
}

/// Small picture of a symbol of the KiPass set.
pub fn own_image(name: &str) -> gtk::Image {
    let img = gtk::Image::from_gicon(&icons::badge(0, Some(name), icons::Tint::Accent));
    img.set_pixel_size(20);
    img
}

/// `current`: the standard number to mark, or `None` when the item has another picture.
/// `title`: the name of the item, for the "fit the name" section.
pub fn show(parent: &gtk::Window, current: Option<u32>, title: &str, on_pick: impl Fn(Pick) + 'static) {
    let win = gtk::Window::builder().transient_for(parent).modal(true).title(strings::plain("IconPickerForm.#title", "Select Icon")).default_width(470).default_height(430).build();
    let chosen: Rc<Cell<Option<Pick>>> = Rc::new(Cell::new(None));
    let boxes: Rc<RefCell<Vec<gtk::FlowBox>>> = Rc::default();
    let list = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let section = |heading: Option<&str>, items: Vec<(Pick, gtk::Image, Option<String>)>, selected: Option<usize>| {
        if items.is_empty() {
            return;
        }
        if let Some(h) = heading {
            let l = gtk::Label::builder().label(h).xalign(0.0).margin_start(10).margin_top(8).build();
            l.add_css_class("heading");
            list.append(&l);
        }
        let flow = gtk::FlowBox::builder().max_children_per_line(10).min_children_per_line(10).selection_mode(gtk::SelectionMode::Single).homogeneous(true).activate_on_single_click(false).margin_top(4).margin_bottom(4).margin_start(8).margin_end(8).build();
        let picks: Vec<Pick> = items.iter().map(|i| i.0).collect();
        for (_, img, tip) in items {
            img.set_margin_top(3);
            img.set_margin_bottom(3);
            img.set_tooltip_text(tip.as_deref());
            flow.append(&img);
        }
        if let Some(c) = selected.and_then(|i| flow.child_at_index(i as i32)) {
            flow.select_child(&c);
            chosen.set(Some(picks[selected.unwrap_or(0)]));
        }
        {
            // One choice over all sections: selecting here clears the others.
            let (chosen, boxes) = (chosen.clone(), boxes.clone());
            flow.connect_selected_children_changed(move |f| {
                let Some(c) = f.selected_children().first().cloned() else { return };
                chosen.set(picks.get(c.index() as usize).copied());
                for other in boxes.borrow().iter().filter(|o| *o != f) {
                    other.unselect_all();
                }
            });
        }
        boxes.borrow_mut().push(flow.clone());
        list.append(&flow);
    };
    let picture_of = |n: &'static str| {
        let img = gtk::Image::from_gicon(&icons::badge(0, Some(n), icons::Tint::Gray));
        img.set_pixel_size(32);
        (Pick::Own(n), img, Some(n.replace('_', " ")))
    };
    let suggested: Vec<&'static str> = kdbx::iconhint::suggest(title, 8);
    section(Some(&strings::tr("Fit the name")), suggested.iter().map(|n| picture_of(n)).collect(), None);
    section(Some(&strings::tr("Icons by meaning")), icons::own_names().iter().map(|n| picture_of(n)).collect(), None);
    section(Some(&strings::tr("More icons")), (0..ICON_COUNT).map(|id| (Pick::Standard(id), picture(id, icons::Tint::Gray, 32), None)).collect(), current.map(|c| c as usize));
    let scroll = gtk::ScrolledWindow::builder().child(&list).vexpand(true).build();

    let ok = gtk::Button::with_label(&strings::plain("IconPickerForm.m_btnOK", "OK"));
    ok.add_css_class("suggested-action");
    let cancel = gtk::Button::with_label(&strings::plain("IconPickerForm.m_btnCancel", "Cancel"));
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    buttons.set_margin_bottom(10);
    buttons.set_margin_end(10);
    buttons.append(&ok);
    buttons.append(&cancel);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.append(&scroll);
    root.append(&buttons);
    win.set_child(Some(&root));

    let pick = {
        let (chosen, win) = (chosen.clone(), win.clone());
        std::rc::Rc::new(move || {
            if let Some(p) = chosen.get() {
                on_pick(p);
            }
            win.close();
        })
    };
    {
        let pick = pick.clone();
        ok.connect_clicked(move |_| pick());
    }
    for f in boxes.borrow().iter() {
        let pick = pick.clone();
        f.connect_child_activated(move |_, _| pick());
    }
    {
        let win = win.clone();
        cancel.connect_clicked(move |_| win.close());
    }
    // A flow box selects the child that gets the first focus: start on the OK button.
    GtkWindowExt::set_focus(&win, Some(&ok));
    win.present();
}
