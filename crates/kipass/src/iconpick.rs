//! Choose one of the 69 standard icon numbers of KeePass (KeePass `IconPickerForm`), drawn as symbols.

use crate::{icons, strings};
use gtk4::{self as gtk, prelude::*};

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

pub fn show(parent: &gtk::Window, current: u32, on_pick: impl Fn(u32) + 'static) {
    let win = gtk::Window::builder().transient_for(parent).modal(true).title(strings::plain("IconPickerForm.#title", "Select Icon")).default_width(470).default_height(330).build();
    let flow = gtk::FlowBox::builder().max_children_per_line(10).min_children_per_line(10).selection_mode(gtk::SelectionMode::Single).homogeneous(true).activate_on_single_click(false).margin_top(8).margin_bottom(8).margin_start(8).margin_end(8).build();
    for id in 0..ICON_COUNT {
        let img = picture(id, icons::Tint::Gray, 32);
        img.set_margin_top(3);
        img.set_margin_bottom(3);
        flow.append(&img);
    }
    if let Some(c) = flow.child_at_index(current as i32) {
        flow.select_child(&c);
    }
    let scroll = gtk::ScrolledWindow::builder().child(&flow).vexpand(true).build();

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
