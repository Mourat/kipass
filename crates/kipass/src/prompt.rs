//! The master key window (KeePass `KeyPromptForm`).

use crate::strings::tr;
use crate::{icons, strings};
use gtk4::{self as gtk, gio, glib, prelude::*};
use std::{cell::RefCell, path::{Path, PathBuf}, rc::Rc};

pub struct KeyInput {
    pub password: Option<String>,
    pub key_file: Option<PathBuf>,
}

/// Shows the window and calls `done` once: with the key, or `None` when cancelled.
pub fn show(parent: &gtk::Window, db_path: &Path, error: Option<&str>, done: impl FnOnce(Option<KeyInput>) + 'static) {
    let win = gtk::Window::builder().transient_for(parent).modal(true).resizable(false).title(strings::plain("KPRes.OpenDatabase", "Open Database")).build();
    let done: Rc<RefCell<Option<Box<dyn FnOnce(Option<KeyInput>)>>>> = Rc::new(RefCell::new(Some(Box::new(done))));
    let finish = {
        let win = win.clone();
        move |r: Option<KeyInput>| {
            if let Some(d) = done.borrow_mut().take() {
                d(r);
            }
            win.destroy();
        }
    };
    let finish = Rc::new(finish);

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);

    // Banner, as in KeePass: key icon, bold title, file name below.
    let banner = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    banner.add_css_class("view");
    banner.set_margin_start(0);
    let icon = gtk::Image::new();
    if let Some(t) = icons::toolbar("B16x16_KGPG_Key3") {
        icon.set_paintable(Some(&t));
    }
    icon.set_pixel_size(32);
    icon.set_margin_start(12);
    banner.append(&icon);
    let texts = gtk::Box::new(gtk::Orientation::Vertical, 2);
    texts.set_margin_top(10);
    texts.set_margin_bottom(10);
    let title = gtk::Label::builder().xalign(0.0).use_markup(true).build();
    title.set_markup(&format!("<b>{}</b>", glib::markup_escape_text(&strings::plain("KPRes.EnterCompositeKey", "Enter Master Key"))));
    let name = db_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let sub = gtk::Label::builder().xalign(0.0).label(name).ellipsize(gtk::pango::EllipsizeMode::Middle).max_width_chars(60).build();
    sub.set_tooltip_text(Some(&db_path.display().to_string()));
    texts.append(&title);
    texts.append(&sub);
    banner.append(&texts);
    root.append(&banner);
    root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

    let grid = gtk::Grid::builder().row_spacing(8).column_spacing(8).margin_top(14).margin_bottom(8).margin_start(14).margin_end(14).build();

    let cb_pw = gtk::CheckButton::with_mnemonic(&strings::mnemonic("KeyPromptForm.m_cbPassword", "_Master password:"));
    cb_pw.set_active(true);
    let pw = gtk::Entry::builder().visibility(false).hexpand(true).width_chars(36).activates_default(true).build();
    let hide = gtk::ToggleButton::with_label("***");
    hide.set_active(true);
    hide.bind_property("active", &pw, "visibility").transform_to(|_, a: bool| Some(!a)).sync_create().build();
    cb_pw.bind_property("active", &pw, "sensitive").sync_create().build();
    cb_pw.bind_property("active", &hide, "sensitive").sync_create().build();
    grid.attach(&cb_pw, 0, 0, 1, 1);
    grid.attach(&pw, 1, 0, 1, 1);
    grid.attach(&hide, 2, 0, 1, 1);

    let cb_kf = gtk::CheckButton::with_mnemonic(&strings::mnemonic("KeyPromptForm.m_cbKeyFile", "_Key file:"));
    let kf = gtk::Entry::builder().hexpand(true).sensitive(false).editable(false).build();
    let browse = gtk::Button::with_label("...");
    browse.set_sensitive(false);
    cb_kf.bind_property("active", &kf, "sensitive").sync_create().build();
    cb_kf.bind_property("active", &browse, "sensitive").sync_create().build();
    grid.attach(&cb_kf, 0, 1, 1, 1);
    grid.attach(&kf, 1, 1, 1, 1);
    grid.attach(&browse, 2, 1, 1, 1);

    let msg = gtk::Label::builder().xalign(0.0).wrap(true).max_width_chars(48).build();
    msg.add_css_class("error");
    if let Some(e) = error {
        msg.set_text(e);
    }
    grid.attach(&msg, 0, 2, 3, 1);
    root.append(&grid);

    {
        let (kf, cb_kf, win) = (kf.clone(), cb_kf.clone(), win.clone());
        browse.connect_clicked(move |_| {
            let dlg = gtk::FileDialog::builder().title(strings::plain("KPRes.KeyFileSelect", "Select Key File")).build();
            let (kf, cb_kf) = (kf.clone(), cb_kf.clone());
            dlg.open(Some(&win), gio::Cancellable::NONE, move |r| {
                if let Some(p) = r.ok().and_then(|f| f.path()) {
                    kf.set_text(&p.display().to_string());
                    cb_kf.set_active(true);
                }
            });
        });
    }

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    buttons.set_margin_bottom(12);
    buttons.set_margin_end(14);
    let ok = gtk::Button::with_label(&strings::plain("KeyPromptForm.m_btnOK", "OK"));
    ok.add_css_class("suggested-action");
    let cancel = gtk::Button::with_label(&strings::plain("KeyPromptForm.m_btnCancel", "Cancel"));
    buttons.append(&ok);
    buttons.append(&cancel);
    root.append(&buttons);
    win.set_child(Some(&root));
    win.set_default_widget(Some(&ok));

    {
        let (finish, cb_pw, pw, cb_kf, kf, msg) = (finish.clone(), cb_pw.clone(), pw.clone(), cb_kf.clone(), kf.clone(), msg.clone());
        ok.connect_clicked(move |_| {
            let password = cb_pw.is_active().then(|| pw.text().to_string());
            let key_file = (cb_kf.is_active() && !kf.text().is_empty()).then(|| PathBuf::from(kf.text().as_str()));
            if password.is_none() && key_file.is_none() {
                msg.set_text(tr("Choose a master password or a key file."));
                return;
            }
            pw.set_text(""); // do not leave the password in the widget
            finish(Some(KeyInput { password, key_file }));
        });
    }
    {
        let finish = finish.clone();
        cancel.connect_clicked(move |_| finish(None));
    }
    {
        let finish = finish.clone();
        win.connect_close_request(move |_| {
            finish(None);
            glib::Propagation::Stop
        });
    }
    let esc = gtk::EventControllerKey::new();
    {
        let finish = finish.clone();
        esc.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape {
                finish(None);
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
    }
    win.add_controller(esc);
    win.present();
    pw.grab_focus();
    #[cfg(debug_assertions)]
    {
        if let Some(path) = crate::devtest::env("KIPASS_DEV_PROMPT_SHOT") {
            let w = win.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(500), move || crate::devtest::shoot(&w, &path));
        }
        if let Some(p) = crate::devtest::env("KIPASS_DEV_PASSWORD") {
            let ok = ok.clone();
            // Later prompts (after a lock) may wait longer, to test what happens meanwhile.
            static SHOWN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let later = SHOWN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) > 0;
            let wait = crate::devtest::env("KIPASS_DEV_PROMPT_WAIT").filter(|_| later).and_then(|w| w.parse().ok()).unwrap_or(1000);
            glib::timeout_add_local_once(std::time::Duration::from_millis(wait), move || {
                pw.set_text(&p);
                ok.emit_clicked();
            });
        }
    }
}
