//! Create a master key: for a new database or "Change Master Key" (KeePass `KeyCreationForm`).

use crate::strings::tr;
use crate::{prompt::KeyInput, strings};
use gtk4::{self as gtk, gio, prelude::*};
use std::{cell::RefCell, path::PathBuf, rc::Rc};

fn kp(key: &str, fallback: &str) -> String {
    strings::mnemonic(&format!("KeyCreationForm.{key}"), fallback)
}

pub fn show(parent: &gtk::Window, title: &str, on_ok: impl Fn(KeyInput) + 'static) {
    let win = gtk::Window::builder().transient_for(parent).modal(true).resizable(false).title(title).build();
    let grid = gtk::Grid::builder().row_spacing(8).column_spacing(8).margin_top(14).margin_bottom(14).margin_start(14).margin_end(14).build();
    let intro = gtk::Label::builder().label(strings::plain("KeyCreationForm.m_lblIntro", "Specify the new master key.")).xalign(0.0).wrap(true).max_width_chars(60).build();
    let multi = gtk::Label::builder().label(strings::plain("KeyCreationForm.m_lblMultiInfo", "")).xalign(0.0).wrap(true).max_width_chars(60).build();
    multi.add_css_class("dim-label");
    grid.attach(&intro, 0, 0, 4, 1);
    grid.attach(&multi, 0, 1, 4, 1);

    let cb_pw = gtk::CheckButton::with_mnemonic(&kp("m_cbPassword", tr("_Master password:")));
    cb_pw.set_active(true);
    let pw = gtk::Entry::builder().visibility(false).hexpand(true).width_chars(34).build();
    let repeat = gtk::Entry::builder().visibility(false).hexpand(true).activates_default(true).build();
    let hide = gtk::ToggleButton::with_label("***");
    hide.set_active(true);
    for e in [&pw, &repeat] {
        hide.bind_property("active", e, "visibility").transform_to(|_, a: bool| Some(!a)).sync_create().build();
        cb_pw.bind_property("active", e, "sensitive").sync_create().build();
    }
    grid.attach(&cb_pw, 0, 2, 1, 1);
    grid.attach(&pw, 1, 2, 2, 1);
    grid.attach(&hide, 3, 2, 1, 1);
    let l = gtk::Label::builder().label(kp("m_lblRepeatPassword", tr("_Repeat password:"))).use_underline(true).mnemonic_widget(&repeat).xalign(0.0).margin_start(24).build();
    grid.attach(&l, 0, 3, 1, 1);
    grid.attach(&repeat, 1, 3, 2, 1);

    let cb_kf = gtk::CheckButton::with_mnemonic(&kp("m_cbKeyFile", tr("_Key file:")));
    let kf_path: Rc<RefCell<Option<PathBuf>>> = Rc::default();
    let kf_label = gtk::Label::builder().label("—").xalign(0.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::Middle).build();
    let browse = gtk::Button::with_mnemonic(&kp("m_btnOpenKeyFile", tr("_Browse...")));
    let create = gtk::Button::with_mnemonic(&kp("m_btnSaveKeyFile", tr("_Create...")));
    grid.attach(&cb_kf, 0, 4, 1, 1);
    grid.attach(&kf_label, 1, 4, 1, 1);
    grid.attach(&browse, 2, 4, 1, 1);
    grid.attach(&create, 3, 4, 1, 1);
    let warn = gtk::Label::builder().label(strings::plain("KeyCreationForm.m_lblKeyFileWarning", "")).xalign(0.0).wrap(true).max_width_chars(60).build();
    warn.add_css_class("dim-label");
    grid.attach(&warn, 0, 5, 4, 1);
    let err = gtk::Label::builder().xalign(0.0).wrap(true).build();
    err.add_css_class("error");
    grid.attach(&err, 0, 6, 4, 1);

    let set_kf = {
        let (kf_path, kf_label, cb_kf) = (kf_path.clone(), kf_label.clone(), cb_kf.clone());
        Rc::new(move |p: PathBuf| {
            kf_label.set_text(&p.display().to_string());
            *kf_path.borrow_mut() = Some(p);
            cb_kf.set_active(true);
        })
    };
    {
        let (win, set_kf) = (win.clone(), set_kf.clone());
        browse.connect_clicked(move |_| {
            let set_kf = set_kf.clone();
            gtk::FileDialog::new().open(Some(&win), gio::Cancellable::NONE, move |r| {
                if let Some(p) = r.ok().and_then(|f| f.path()) {
                    set_kf(p);
                }
            });
        });
    }
    {
        let (win, set_kf, err) = (win.clone(), set_kf.clone(), err.clone());
        create.connect_clicked(move |_| {
            let (set_kf, err) = (set_kf.clone(), err.clone());
            gtk::FileDialog::builder().initial_name(tr("key.keyx")).build().save(Some(&win), gio::Cancellable::NONE, move |r| {
                let Some(p) = r.ok().and_then(|f| f.path()) else { return };
                match std::fs::write(&p, kdbx::generate_key_file()) {
                    Ok(()) => set_kf(p),
                    Err(e) => err.set_text(&tr("Could not write the key file: {e}").replace("{e}", &e.to_string())),
                }
            });
        });
    }

    let ok = gtk::Button::with_label(&strings::plain("KeyCreationForm.m_btnOK", "OK"));
    ok.add_css_class("suggested-action");
    let cancel = gtk::Button::with_label(&strings::plain("KeyCreationForm.m_btnCancel", "Cancel"));
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    buttons.append(&ok);
    buttons.append(&cancel);
    grid.attach(&buttons, 0, 7, 4, 1);
    win.set_child(Some(&grid));
    win.set_default_widget(Some(&ok));
    {
        let win = win.clone();
        cancel.connect_clicked(move |_| win.close());
    }
    {
        let (win, pw) = (win.clone(), pw.clone());
        ok.connect_clicked(move |_| {
            let use_pw = cb_pw.is_active();
            let key_file = if cb_kf.is_active() { kf_path.borrow().clone() } else { None };
            if use_pw && pw.text() != repeat.text() {
                return err.set_text(tr("The password and its repetition do not match."));
            }
            if cb_kf.is_active() && key_file.is_none() {
                return err.set_text(tr("Select or create a key file."));
            }
            if !use_pw && key_file.is_none() {
                return err.set_text(tr("At least one component is needed: a password or a key file."));
            }
            if use_pw && pw.text().is_empty() && key_file.is_none() {
                return err.set_text(tr("An empty master password does not protect the database. Enter a password."));
            }
            on_ok(KeyInput { password: use_pw.then(|| pw.text().to_string()), key_file });
            win.close();
        });
    }
    win.present();
    pw.grab_focus();
}
