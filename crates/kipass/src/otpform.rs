//! Time-based one-time password settings of an entry (stored as KeePass `TimeOtp-*` fields).

use crate::strings::tr;
use gtk4::{self as gtk, glib, prelude::*};
use kdbx::otp::{Algo, Totp};

/// `on_ok` gets the new settings, or `None` to remove them.
pub fn show(parent: &gtk::Window, cur: Option<Totp>, on_ok: impl Fn(Option<Totp>) + 'static) {
    let win = gtk::Window::builder().transient_for(parent).modal(true).resizable(false).title(tr("One-Time Password (TOTP)")).build();
    let grid = gtk::Grid::builder().row_spacing(8).column_spacing(10).margin_top(14).margin_bottom(14).margin_start(14).margin_end(14).build();
    let hint = gtk::Label::builder()
        .label(tr("Paste the secret key that the site shows when you turn on two-factor sign-in (usually next to the QR code), or an otpauth:// link."))
        .wrap(true)
        .max_width_chars(52)
        .xalign(0.0)
        .build();
    hint.add_css_class("dim-label");
    grid.attach(&hint, 0, 0, 2, 1);

    let cur_fields = cur.as_ref().map(|t| t.to_fields());
    let secret = gtk::Entry::builder().hexpand(true).width_chars(36).visibility(false).text(cur_fields.as_ref().map_or(String::new(), |f| f[0].1.clone())).build();
    let digits = gtk::SpinButton::with_range(4.0, 10.0, 1.0);
    digits.set_value(cur.as_ref().map_or(6, |t| t.digits) as f64);
    let period = gtk::SpinButton::with_range(1.0, 3600.0, 1.0);
    period.set_value(cur.as_ref().map_or(30, |t| t.period) as f64);
    let algo = gtk::DropDown::from_strings(&["SHA-1", "SHA-256", "SHA-512"]);
    algo.set_selected(match cur.as_ref().map(|t| t.algo) {
        Some(Algo::Sha256) => 1,
        Some(Algo::Sha512) => 2,
        _ => 0,
    });
    let preview = gtk::Label::builder().xalign(0.0).selectable(true).build();
    let rows: [(&str, gtk::Widget); 5] = [
        (tr("Secret key:"), secret.clone().upcast()),
        (tr("Digits:"), digits.clone().upcast()),
        (tr("Period (s):"), period.clone().upcast()),
        (tr("Algorithm:"), algo.clone().upcast()),
        (tr("Current code:"), preview.clone().upcast()),
    ];
    for (i, (l, w)) in rows.into_iter().enumerate() {
        grid.attach(&gtk::Label::builder().label(l).xalign(0.0).build(), 0, i as i32 + 1, 1, 1);
        grid.attach(&w, 1, i as i32 + 1, 1, 1);
    }

    // Settings from the form; a pasted otpauth:// link brings its own digits, period and algorithm.
    let read = {
        let (secret, digits, period, algo) = (secret.clone(), digits.clone(), period.clone(), algo.clone());
        move || -> Option<Totp> {
            let text = secret.text();
            if let Some(t) = Totp::from_uri(&text) {
                return Some(t);
            }
            Some(Totp {
                secret: kdbx::otp::base32_decode(&text)?,
                digits: digits.value() as u32,
                period: period.value() as u64,
                algo: [Algo::Sha1, Algo::Sha256, Algo::Sha512][algo.selected().min(2) as usize],
            })
        }
    };
    let update = {
        let (read, preview) = (read.clone(), preview.clone());
        move || {
            let now = glib::real_time() / 1_000_000;
            preview.set_text(&match read() {
                Some(t) => tr("{code}  ({seconds} s left)").replace("{code}", &t.code(now)).replace("{seconds}", &t.seconds_left(now).to_string()),
                None => "—".into(),
            });
        }
    };
    update();
    {
        let u = update.clone();
        secret.connect_changed(move |_| u());
        let u = update.clone();
        digits.connect_value_changed(move |_| u());
        let u = update.clone();
        period.connect_value_changed(move |_| u());
        let u = update.clone();
        algo.connect_selected_notify(move |_| u());
    }
    {
        let (w, u) = (win.downgrade(), update.clone());
        glib::timeout_add_seconds_local(1, move || {
            if w.upgrade().is_none() {
                return glib::ControlFlow::Break;
            }
            u();
            glib::ControlFlow::Continue
        });
    }

    let err = gtk::Label::builder().xalign(0.0).build();
    err.add_css_class("error");
    grid.attach(&err, 0, 6, 2, 1);
    let ok = gtk::Button::with_label("OK");
    ok.add_css_class("suggested-action");
    let remove = gtk::Button::with_label(tr("Remove"));
    remove.set_sensitive(cur.is_some());
    let cancel = gtk::Button::with_label(tr("Cancel"));
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    for b in [&remove, &ok, &cancel] {
        buttons.append(b);
    }
    grid.attach(&buttons, 0, 7, 2, 1);
    win.set_child(Some(&grid));
    win.set_default_widget(Some(&ok));
    let on_ok = std::rc::Rc::new(on_ok);
    {
        let win = win.clone();
        cancel.connect_clicked(move |_| win.close());
    }
    {
        let (win, on_ok) = (win.clone(), on_ok.clone());
        remove.connect_clicked(move |_| {
            on_ok(None);
            win.close();
        });
    }
    {
        let win = win.clone();
        ok.connect_clicked(move |_| match read() {
            Some(t) => {
                on_ok(Some(t));
                win.close();
            }
            None => err.set_text(tr("Key not recognized: use letters A–Z and digits 2–7, or an otpauth:// link.")),
        });
    }
    win.present();
}
