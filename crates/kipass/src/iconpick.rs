//! Choose one of the 69 standard KeePass icons (KeePass `IconPickerForm`).

use crate::{icons, strings};
use gtk4::{self as gtk, prelude::*};

pub const ICON_COUNT: u32 = 69;

/// Small picture of standard icon `id` for buttons.
pub fn image(id: u32) -> gtk::Image {
    let img = gtk::Image::new();
    if let Some(icon) = icons::client(id) {
        img.set_from_gicon(&icon);
    }
    img.set_pixel_size(16);
    img
}

pub fn show(parent: &gtk::Window, current: u32, on_pick: impl Fn(u32) + 'static) {
    let win = gtk::Window::builder().transient_for(parent).modal(true).title(strings::plain("IconPickerForm.#title", "Выбор значка")).default_width(380).default_height(300).build();
    let flow = gtk::FlowBox::builder().max_children_per_line(10).min_children_per_line(10).selection_mode(gtk::SelectionMode::Single).homogeneous(true).activate_on_single_click(false).margin_top(8).margin_bottom(8).margin_start(8).margin_end(8).build();
    for id in 0..ICON_COUNT {
        let img = image(id);
        img.set_margin_top(4);
        img.set_margin_bottom(4);
        flow.append(&img);
    }
    if let Some(c) = flow.child_at_index(current as i32) {
        flow.select_child(&c);
    }
    let scroll = gtk::ScrolledWindow::builder().child(&flow).vexpand(true).build();

    let ok = gtk::Button::with_label(&strings::plain("IconPickerForm.m_btnOK", "OK"));
    ok.add_css_class("suggested-action");
    let cancel = gtk::Button::with_label(&strings::plain("IconPickerForm.m_btnCancel", "Отмена"));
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
        let (flow, win) = (flow.clone(), win.clone());
        std::rc::Rc::new(move || {
            if let Some(c) = flow.selected_children().first() {
                on_pick(c.index() as u32);
            }
            win.close();
        })
    };
    {
        let pick = pick.clone();
        ok.connect_clicked(move |_| pick());
    }
    flow.connect_child_activated(move |_, _| pick());
    {
        let win = win.clone();
        cancel.connect_clicked(move |_| win.close());
    }
    win.present();
}
