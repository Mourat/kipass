//! Add or edit an entry (KeePass `PwEntryForm`).

use crate::strings::tr;
use crate::{genwin, iconpick, otpform, strings};
use gtk4::{self as gtk, gdk, gio, glib, prelude::*};
use kdbx::{Entry, Field};
use std::{cell::{Cell, RefCell}, rc::Rc};

const STD: [&str; 5] = ["Title", "UserName", "Password", "URL", "Notes"];

pub struct Args {
    pub title: String,
    pub entry: Entry,
    pub group_name: String,
    /// Icon to show when the entry uses a custom icon stored in the database.
    pub custom_icon: Option<gio::Icon>,
    /// Older versions, oldest first.
    pub history: Vec<Entry>,
    /// The entry's attachments with their data.
    pub files: Vec<(String, Vec<u8>)>,
    /// The auto-type sequence the entry gets from its group (or the default one).
    pub inherited_sequence: String,
    /// New entry: the icon follows the title and the address until the user picks one.
    pub follow_title: bool,
}

/// Attachments after editing: name and new data, or `None` for a file kept unchanged.
pub type Files = Vec<(String, Option<Vec<u8>>)>;

fn kp(key: &str, fallback: &str) -> String {
    strings::mnemonic(&format!("PwEntryForm.{key}"), fallback)
}

/// Rough strength in bits from length and character classes.
fn quality_bits(p: &str) -> f64 {
    let mut pool = 0.0;
    if p.chars().any(|c| c.is_ascii_lowercase()) {
        pool += 26.0;
    }
    if p.chars().any(|c| c.is_ascii_uppercase()) {
        pool += 26.0;
    }
    if p.chars().any(|c| c.is_ascii_digit()) {
        pool += 10.0;
    }
    if p.chars().any(|c| c.is_ascii_punctuation() || c == ' ') {
        pool += 33.0;
    }
    if p.chars().any(|c| !c.is_ascii()) {
        pool += 100.0;
    }
    if pool == 0.0 {
        0.0
    } else {
        p.chars().count() as f64 * f64::log2(pool)
    }
}

fn parse_local(s: &str) -> Option<i64> {
    let (d, t) = s.trim().split_once(' ')?;
    let mut dp = d.split('-').map(|x| x.parse::<i32>().ok());
    let mut tp = t.split(':').map(|x| x.parse::<i32>().ok());
    let (y, m, day) = (dp.next()??, dp.next()??, dp.next()??);
    let (h, mi, sec) = (tp.next()??, tp.next()??, tp.next().unwrap_or(Some(0))?);
    glib::DateTime::from_local(y, m, day, h, mi, sec as f64).ok().map(|d| d.to_unix())
}

fn fmt_local(t: i64) -> String {
    glib::DateTime::from_unix_local(t).ok().and_then(|d| d.format("%Y-%m-%d %H:%M:%S").ok()).map(|s| s.to_string()).unwrap_or_default()
}

fn fmt_opt(t: Option<i64>) -> String {
    t.map(fmt_local).unwrap_or_default()
}

fn label(text: &str) -> gtk::Label {
    let l = gtk::Label::with_mnemonic(text);
    l.set_xalign(0.0);
    l
}

pub fn show(parent: &gtk::Window, args: Args, on_ok: impl Fn(Entry, Files) + 'static) {
    let orig = args.entry.clone();
    let win = gtk::Window::builder().transient_for(parent).modal(true).title(&args.title).default_width(560).default_height(520).build();
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let notebook = gtk::Notebook::new();
    notebook.set_vexpand(true);
    root.append(&notebook);

    // ---- General tab
    let grid = gtk::Grid::builder().row_spacing(8).column_spacing(10).margin_top(12).margin_bottom(12).margin_start(12).margin_end(12).build();
    let field = |k: &str| orig.field(k).to_string();
    let title = gtk::Entry::builder().text(field("Title")).hexpand(true).build();
    let title_focus = title.clone();
    let user = gtk::Entry::builder().text(field("UserName")).hexpand(true).build();
    let pass = gtk::Entry::builder().text(field("Password")).visibility(false).hexpand(true).build();
    let repeat = gtk::Entry::builder().text(field("Password")).visibility(false).hexpand(true).build();
    let url = gtk::Entry::builder().text(field("URL")).hexpand(true).build();
    let notes = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).build();
    notes.buffer().set_text(&field("Notes"));
    let notes_scroll = gtk::ScrolledWindow::builder().child(&notes).min_content_height(110).vexpand(true).has_frame(true).build();

    let icon_id = Rc::new(Cell::new(orig.icon_id));
    let custom_icon = Rc::new(RefCell::new(orig.custom_icon.clone()));
    let icon_btn = gtk::Button::new();
    match (&orig.custom_icon, &args.custom_icon) {
        (Some(_), Some(i)) => {
            let img = gtk::Image::from_gicon(i);
            img.set_pixel_size(16);
            icon_btn.set_child(Some(&img));
        }
        _ => icon_btn.set_child(Some(&iconpick::image(orig.icon_id))),
    }

    let hide = gtk::ToggleButton::with_label("***");
    hide.set_active(true);
    for e in [&pass, &repeat] {
        hide.bind_property("active", e, "visibility").transform_to(|_, a: bool| Some(!a)).sync_create().build();
    }
    let gen = gtk::Button::with_label("⚙");
    gen.set_tooltip_text(Some(&strings::plain("MainForm.m_menuMain.m_menuToolsPwGenerator", "Generate Password...").trim_end_matches('.').to_string()));
    let quality = gtk::LevelBar::for_interval(0.0, 128.0);
    quality.set_hexpand(true);
    let qlabel = gtk::Label::new(None);
    let update_quality = {
        let (quality, qlabel) = (quality.clone(), qlabel.clone());
        move |p: &str| {
            let bits = quality_bits(p);
            quality.set_value(bits.min(128.0));
            qlabel.set_text(&tr("{bits} bits, {chars} chars").replace("{bits}", &format!("{bits:.0}")).replace("{chars}", &p.chars().count().to_string()));
        }
    };
    update_quality(&pass.text());
    {
        let u = update_quality.clone();
        pass.connect_changed(move |e| u(&e.text()));
    }
    {
        let (win, pass, repeat) = (win.clone(), pass.clone(), repeat.clone());
        gen.connect_clicked(move |_| {
            let (pass, repeat) = (pass.clone(), repeat.clone());
            genwin::show(&win, Some(Box::new(move |p| {
                pass.set_text(&p);
                repeat.set_text(&p);
            })));
        });
    }

    let l = label(&kp("m_lblTitle", tr("_Title:")));
    l.set_mnemonic_widget(Some(&title));
    grid.attach(&l, 0, 0, 1, 1);
    grid.attach(&title, 1, 0, 2, 1);
    grid.attach(&icon_btn, 3, 0, 1, 1);
    let l = label(&kp("m_lblUserName", tr("_User name:")));
    l.set_mnemonic_widget(Some(&user));
    grid.attach(&l, 0, 1, 1, 1);
    grid.attach(&user, 1, 1, 3, 1);
    let l = label(&kp("m_lblPassword", tr("_Password:")));
    l.set_mnemonic_widget(Some(&pass));
    grid.attach(&l, 0, 2, 1, 1);
    grid.attach(&pass, 1, 2, 1, 1);
    grid.attach(&hide, 2, 2, 1, 1);
    grid.attach(&gen, 3, 2, 1, 1);
    let l = label(&kp("m_lblPasswordRepeat", tr("_Repeat:")));
    l.set_mnemonic_widget(Some(&repeat));
    grid.attach(&l, 0, 3, 1, 1);
    grid.attach(&repeat, 1, 3, 3, 1);
    grid.attach(&label(&kp("m_lblQuality", tr("Quality:"))), 0, 4, 1, 1);
    let q = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    q.append(&quality);
    q.append(&qlabel);
    grid.attach(&q, 1, 4, 3, 1);
    let l = label(&kp("m_lblUrl", tr("U_RL:")));
    l.set_mnemonic_widget(Some(&url));
    grid.attach(&l, 0, 5, 1, 1);
    grid.attach(&url, 1, 5, 3, 1);
    let l = label(&kp("m_lblNotes", tr("_Notes:")));
    l.set_mnemonic_widget(Some(&notes));
    l.set_valign(gtk::Align::Start);
    grid.attach(&l, 0, 6, 1, 1);
    grid.attach(&notes_scroll, 1, 6, 3, 1);
    let expires = gtk::CheckButton::with_mnemonic(&kp("m_cbExpires", tr("_Expires:")));
    expires.set_active(orig.expires);
    let expiry = gtk::Entry::builder().text(fmt_local(orig.expiry.unwrap_or_else(|| glib::real_time() / 1_000_000 + 365 * 86_400))).width_chars(20).sensitive(orig.expires).build();
    expires.bind_property("active", &expiry, "sensitive").sync_create().build();
    grid.attach(&expires, 0, 7, 1, 1);
    grid.attach(&expiry, 1, 7, 2, 1);
    let err = gtk::Label::builder().xalign(0.0).wrap(true).build();
    err.add_css_class("error");
    grid.attach(&err, 0, 8, 4, 1);
    notebook.append_page(&grid, Some(&gtk::Label::new(Some(&strings::plain("PwEntryForm.m_tabEntry", "General")))));

    // A symbol of the KiPass set is held as the custom icon "kipass:<name>"; the caller turns it into a database icon.
    let set_icon = {
        let (icon_id, custom_icon, icon_btn) = (icon_id.clone(), custom_icon.clone(), icon_btn.clone());
        let default_id = orig.icon_id;
        Rc::new(move |pick: Option<iconpick::Pick>| match pick {
            Some(iconpick::Pick::Own(n)) => {
                *custom_icon.borrow_mut() = Some(format!("kipass:{n}"));
                icon_btn.set_child(Some(&iconpick::own_image(n)));
            }
            other => {
                let id = if let Some(iconpick::Pick::Standard(id)) = other { id } else { default_id };
                icon_id.set(id);
                *custom_icon.borrow_mut() = None; // a standard icon replaces a custom one
                icon_btn.set_child(Some(&iconpick::image(id)));
            }
        })
    };
    let manual = Rc::new(Cell::new(false));
    {
        let (win, icon_id, custom_icon, title, set_icon, manual) = (win.clone(), icon_id.clone(), custom_icon.clone(), title.clone(), set_icon.clone(), manual.clone());
        icon_btn.connect_clicked(move |_| {
            let (set_icon, manual) = (set_icon.clone(), manual.clone());
            let current = if custom_icon.borrow().is_some() { None } else { Some(icon_id.get()) };
            iconpick::show(&win, current, &title.text(), move |p| {
                manual.set(true);
                set_icon(Some(p));
            });
        });
    }
    if args.follow_title {
        let follow = {
            let (title, url) = (title.clone(), url.clone());
            move |_: &gtk::Entry| {
                if !manual.get() {
                    let first = kdbx::iconhint::suggest(&format!("{} {}", title.text(), url.text()), 1).first().copied();
                    set_icon(first.map(iconpick::Pick::Own));
                }
            }
        };
        title.connect_changed(follow.clone());
        url.connect_changed(follow);
    }

    // ---- Advanced tab: extra string fields and attachments
    let strings_store = gtk::ListStore::new(&[String::static_type(), String::static_type(), bool::static_type()]);
    let extra: Rc<RefCell<Vec<Field>>> = Rc::new(RefCell::new(orig.fields.iter().filter(|f| !STD.contains(&f.key.as_str())).cloned().collect()));
    let refill = {
        let (store, extra) = (strings_store.clone(), extra.clone());
        Rc::new(move || {
            store.clear();
            for f in extra.borrow().iter() {
                store.insert_with_values(None, &[(0, &f.key), (1, &if f.protected { "********".to_string() } else { f.value.clone() }), (2, &f.protected)]);
            }
        })
    };
    refill();
    let sview = gtk::TreeView::with_model(&strings_store);
    for (i, t) in [(0, tr("Name")), (1, tr("Value"))] {
        let c = gtk::TreeViewColumn::new();
        c.set_title(t);
        c.set_resizable(true);
        c.set_expand(i == 1);
        let r = gtk::CellRendererText::new();
        r.set_ellipsize(gtk::pango::EllipsizeMode::End);
        c.pack_start(&r, true);
        c.add_attribute(&r, "text", i);
        sview.append_column(&c);
    }
    let sscroll = gtk::ScrolledWindow::builder().child(&sview).vexpand(true).has_frame(true).build();
    let add = gtk::Button::with_mnemonic(&kp("m_btnStrAdd", tr("_Add")));
    let edit = gtk::Button::with_mnemonic(&kp("m_btnStrEdit", tr("_Edit")));
    let del = gtk::Button::with_mnemonic(&kp("m_btnStrDelete", tr("_Delete")));
    let sbtn = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let otp = gtk::Button::with_label(tr("One-Time Password..."));
    for b in [&add, &edit, &del, &otp] {
        sbtn.append(b);
    }
    {
        let (win, extra, refill) = (win.clone(), extra.clone(), refill.clone());
        otp.connect_clicked(move |_| {
            let cur = kdbx::otp::Totp::from_entry(&Entry { fields: extra.borrow().clone(), ..Default::default() });
            let (extra, refill) = (extra.clone(), refill.clone());
            otpform::show(&win, cur, move |t| {
                let mut x = extra.borrow_mut();
                // Replace all earlier settings, KeePass and KeePassXC style alike.
                x.retain(|f| !f.key.starts_with("TimeOtp-") && f.key != "otp");
                for (k, v) in t.map(|t| t.to_fields()).unwrap_or_default() {
                    x.push(Field { key: k.into(), value: v, protected: k.starts_with("TimeOtp-Secret") });
                }
                drop(x);
                refill();
            });
        });
    }
    let adv = gtk::Box::new(gtk::Orientation::Vertical, 8);
    for set in [gtk::Widget::set_margin_top, gtk::Widget::set_margin_bottom, gtk::Widget::set_margin_start, gtk::Widget::set_margin_end] {
        set(adv.upcast_ref(), 12);
    }
    adv.append(&label(&strings::plain("PwEntryForm.m_grpStringFields", "String fields")));
    adv.append(&sscroll);
    adv.append(&sbtn);
    adv.append(&label(&strings::plain("PwEntryForm.m_grpAttachments", "File attachments")));
    // (name, data, changed): files stay in memory until OK, as in KeePass.
    let files: Rc<RefCell<Vec<(String, Vec<u8>, bool)>>> = Rc::new(RefCell::new(args.files.iter().map(|(n, d)| (n.clone(), d.clone(), false)).collect()));
    let files_store = gtk::ListStore::new(&[String::static_type(), String::static_type()]);
    let refill_files = {
        let (store, files) = (files_store.clone(), files.clone());
        Rc::new(move || {
            store.clear();
            for (n, d, _) in files.borrow().iter() {
                store.insert_with_values(None, &[(0, n), (1, &glib::format_size(d.len() as u64).to_string())]);
            }
        })
    };
    refill_files();
    let fview = gtk::TreeView::with_model(&files_store);
    for (i, t) in [(0, tr("Name")), (1, tr("Size"))] {
        let c = gtk::TreeViewColumn::new();
        c.set_title(t);
        c.set_expand(i == 0);
        let r = gtk::CellRendererText::new();
        c.pack_start(&r, true);
        c.add_attribute(&r, "text", i);
        fview.append_column(&c);
    }
    adv.append(&gtk::ScrolledWindow::builder().child(&fview).min_content_height(70).vexpand(true).has_frame(true).build());
    let fadd = gtk::Button::with_mnemonic(&kp("m_btnBinAdd", tr("A_dd")));
    let fsave = gtk::Button::with_mnemonic(&kp("m_btnBinSave", tr("_Save")));
    let fdel = gtk::Button::with_mnemonic(&kp("m_btnBinDelete", tr("De_lete")));
    let fbtn = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    for b in [&fadd, &fsave, &fdel] {
        fbtn.append(b);
    }
    adv.append(&fbtn);
    let fsel = {
        let fview = fview.clone();
        move || fview.selection().selected().and_then(|(m, it)| m.path(&it).indices().first().copied()).map(|i| i as usize)
    };
    {
        let (win, files, refill) = (win.clone(), files.clone(), refill_files.clone());
        fadd.connect_clicked(move |_| {
            let (files, refill, w) = (files.clone(), refill.clone(), win.clone());
            gtk::FileDialog::new().open(Some(&win), gio::Cancellable::NONE, move |r| {
                let Some(p) = r.ok().and_then(|f| f.path()) else { return };
                match std::fs::read(&p) {
                    Ok(data) => {
                        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
                        let mut f = files.borrow_mut();
                        // Same name replaces the old file, as in KeePass.
                        f.retain(|(n, ..)| *n != name);
                        f.push((name, data, true));
                        drop(f);
                        refill();
                    }
                    Err(e) => gtk::AlertDialog::builder().message(tr("Could not read the file")).detail(e.to_string()).build().show(Some(&w)),
                }
            });
        });
    }
    {
        let (win, files, sel) = (win.clone(), files.clone(), fsel.clone());
        fsave.connect_clicked(move |_| {
            let Some(i) = sel() else { return };
            let (name, data, _) = files.borrow()[i].clone();
            let w = win.clone();
            gtk::FileDialog::builder().initial_name(name.as_str()).build().save(Some(&win), gio::Cancellable::NONE, move |r| {
                let Some(p) = r.ok().and_then(|f| f.path()) else { return };
                if let Err(e) = std::fs::write(&p, &data) {
                    gtk::AlertDialog::builder().message(tr("Could not save the file")).detail(e.to_string()).build().show(Some(&w));
                }
            });
        });
    }
    {
        let (files, refill, sel) = (files.clone(), refill_files.clone(), fsel.clone());
        fdel.connect_clicked(move |_| {
            if let Some(i) = sel() {
                files.borrow_mut().remove(i);
                refill();
            }
        });
    }
    notebook.append_page(&adv, Some(&gtk::Label::new(Some(&strings::plain("PwEntryForm.m_tabAdvanced", "Advanced")))));

    let selected_index = {
        let sview = sview.clone();
        move || sview.selection().selected().and_then(|(m, it)| m.path(&it).indices().first().copied()).map(|i| i as usize)
    };
    {
        let (win, extra, refill) = (win.clone(), extra.clone(), refill.clone());
        add.connect_clicked(move |_| {
            let (extra, refill) = (extra.clone(), refill.clone());
            field_dialog(&win, None, move |f| {
                put_field(&mut extra.borrow_mut(), None, f);
                refill();
            });
        });
    }
    {
        let (win, extra, refill, sel) = (win.clone(), extra.clone(), refill.clone(), selected_index.clone());
        edit.connect_clicked(move |_| {
            let Some(i) = sel() else { return };
            let cur = extra.borrow()[i].clone();
            let (extra, refill) = (extra.clone(), refill.clone());
            field_dialog(&win, Some(cur), move |f| {
                put_field(&mut extra.borrow_mut(), Some(i), f);
                refill();
            });
        });
    }
    {
        let (extra, refill, sel) = (extra.clone(), refill.clone(), selected_index.clone());
        del.connect_clicked(move |_| {
            if let Some(i) = sel() {
                extra.borrow_mut().remove(i);
                refill();
            }
        });
    }

    // ---- Properties tab
    let props = gtk::Grid::builder().row_spacing(8).column_spacing(10).margin_top(12).margin_bottom(12).margin_start(12).margin_end(12).build();
    let tags = gtk::Entry::builder().text(orig.tags.join("; ")).hexpand(true).build();
    let l = label(&kp("m_lblTags", tr("_Tags:")));
    l.set_mnemonic_widget(Some(&tags));
    props.attach(&l, 0, 0, 1, 1);
    props.attach(&tags, 1, 0, 2, 1);
    let color_row = |row: i32, key: &str, fallback: &str, value: &str| {
        let cb = gtk::CheckButton::with_mnemonic(&kp(key, fallback));
        let rgba = gdk::RGBA::parse(value).ok();
        cb.set_active(rgba.is_some());
        let btn = gtk::ColorDialogButton::new(Some(gtk::ColorDialog::new()));
        btn.set_rgba(&rgba.unwrap_or_else(|| gdk::RGBA::new(1.0, 1.0, 1.0, 1.0)));
        cb.bind_property("active", &btn, "sensitive").sync_create().build();
        props.attach(&cb, 0, row, 1, 1);
        props.attach(&btn, 1, row, 1, 1);
        (cb, btn)
    };
    let (fg_on, fg) = color_row(1, "m_cbCustomForegroundColor", tr("Custom _foreground color:"), &orig.fg_color);
    let (bg_on, bg) = color_row(2, "m_cbCustomBackgroundColor", tr("Custom _background color:"), &orig.bg_color);
    let ourl = gtk::Entry::builder().text(&orig.override_url).hexpand(true).build();
    props.attach(&label(&kp("m_lblOverrideUrl", tr("_Override URL:"))), 0, 3, 1, 1);
    props.attach(&ourl, 1, 3, 2, 1);
    let info = |row: i32, caption: &str, value: String| {
        props.attach(&label(caption), 0, row, 1, 1);
        let v = gtk::Label::builder().xalign(0.0).label(value).selectable(true).build();
        props.attach(&v, 1, row, 2, 1);
    };
    info(4, &strings::plain("PwEntryForm.m_lblCreated", "Created:"), fmt_opt(orig.created));
    info(5, &strings::plain("PwEntryForm.m_lblModified", "Modified:"), fmt_opt(orig.modified));
    info(6, &strings::plain("KPRes.LastAccessTime", "Accessed"), fmt_opt(orig.accessed));
    info(7, &strings::plain("PwEntryForm.m_lblUuid", "UUID:"), orig.uuid.clone());
    info(8, &strings::plain("KPRes.Group", "Group"), args.group_name.clone());
    notebook.append_page(&props, Some(&gtk::Label::new(Some(&strings::plain("PwEntryForm.m_tabProperties", "Properties")))));

    // ---- Auto-Type tab
    let at = gtk::Box::new(gtk::Orientation::Vertical, 8);
    for set in [gtk::Widget::set_margin_top, gtk::Widget::set_margin_bottom, gtk::Widget::set_margin_start, gtk::Widget::set_margin_end] {
        set(at.upcast_ref(), 12);
    }
    let at_on = gtk::CheckButton::with_mnemonic(&kp("m_cbAutoTypeEnabled", tr("Enable _auto-type for this entry")));
    at_on.set_active(orig.autotype_enabled);
    let inherit = gtk::CheckButton::with_mnemonic(&kp("m_rbAutoTypeSeqInherit", tr("_Inherit default auto-type sequence from group")));
    let own = gtk::CheckButton::with_mnemonic(&kp("m_rbAutoTypeOverride", tr("Override _default sequence:")));
    own.set_group(Some(&inherit));
    let seq = gtk::Entry::builder().text(&orig.autotype_sequence).placeholder_text(&args.inherited_sequence).margin_start(24).build();
    if orig.autotype_sequence.is_empty() {
        inherit.set_active(true);
    } else {
        own.set_active(true);
    }
    let inherited_label = gtk::Label::builder().label(&args.inherited_sequence).xalign(0.0).margin_start(24).selectable(true).build();
    inherited_label.add_css_class("dim-label");
    own.bind_property("active", &seq, "sensitive").sync_create().build();
    let help = gtk::Label::builder()
        .label(tr("Commands: {USERNAME} {PASSWORD} {TITLE} {URL} {NOTES} {S:field name} {TIMEOTP} — field values; {TAB} {ENTER} {SPACE} {BS} {DEL} {UP} {DOWN} {LEFT} {RIGHT} {HOME} {END} {ESC} {F1}…{F16} — keys, {TAB 3} — three times; {DELAY 500} — 0.5 s pause; + Shift, ^ Ctrl, % Alt before a key."))
        .wrap(true)
        .xalign(0.0)
        .build();
    help.add_css_class("dim-label");
    let note = gtk::Label::builder()
        .label(tr("How to use: select an entry in KiPass and press Ctrl+V. KiPass minimizes itself and types into the window that was open before it. In any window you can also press Ctrl+Alt+A. The first time, GNOME asks for permission to control the keyboard."))
        .wrap(true)
        .xalign(0.0)
        .build();
    let opts = gtk::Box::new(gtk::Orientation::Vertical, 8);
    for w in [inherit.upcast_ref::<gtk::Widget>(), inherited_label.upcast_ref(), own.upcast_ref(), seq.upcast_ref(), help.upcast_ref()] {
        opts.append(w);
    }
    at_on.bind_property("active", &opts, "sensitive").sync_create().build();
    at.append(&at_on);
    at.append(&opts);
    at.append(&note);
    notebook.append_page(&at, Some(&gtk::Label::new(Some(&strings::plain("PwEntryForm.m_tabAutoType", "Auto-Type")))));

    // ---- History tab
    let hist_store = gtk::ListStore::new(&[String::static_type(), String::static_type(), String::static_type(), u32::static_type()]);
    for (i, h) in args.history.iter().enumerate().rev() {
        hist_store.insert_with_values(None, &[(0, &fmt_opt(h.modified)), (1, &h.field("Title")), (2, &h.field("UserName")), (3, &(i as u32))]);
    }
    let hview = gtk::TreeView::with_model(&hist_store);
    for (i, t) in [(0, tr("Modified")), (1, tr("Title")), (2, tr("User Name"))] {
        let c = gtk::TreeViewColumn::new();
        c.set_title(t);
        c.set_resizable(true);
        let r = gtk::CellRendererText::new();
        c.pack_start(&r, true);
        c.add_attribute(&r, "text", i);
        hview.append_column(&c);
    }
    let restore = gtk::Button::with_mnemonic(&kp("m_btnHistoryRestore", tr("_Restore")));
    let hbox = gtk::Box::new(gtk::Orientation::Vertical, 8);
    for set in [gtk::Widget::set_margin_top, gtk::Widget::set_margin_bottom, gtk::Widget::set_margin_start, gtk::Widget::set_margin_end] {
        set(hbox.upcast_ref(), 12);
    }
    hbox.append(&label(&kp("m_lblVersions", tr("Ve_rsions:"))));
    hbox.append(&gtk::ScrolledWindow::builder().child(&hview).vexpand(true).has_frame(true).build());
    let hint = gtk::Label::builder().xalign(0.0).wrap(true).label(tr("“Restore” puts the fields of the selected version into this form. The changes take effect after OK.")).build();
    hint.add_css_class("dim-label");
    hbox.append(&hint);
    hbox.append(&restore);
    restore.set_halign(gtk::Align::Start);
    notebook.append_page(&hbox, Some(&gtk::Label::new(Some(&format!("{} ({})", strings::plain("PwEntryForm.m_tabHistory", "History"), args.history.len())))));
    {
        let history = args.history.clone();
        let (title, user, pass, repeat, url, notes, extra, refill) = (title.clone(), user.clone(), pass.clone(), repeat.clone(), url.clone(), notes.clone(), extra.clone(), refill.clone());
        restore.connect_clicked(move |_| {
            let Some((m, it)) = hview.selection().selected() else { return };
            let Some(h) = history.get(m.get::<u32>(&it, 3) as usize) else { return };
            title.set_text(h.field("Title"));
            user.set_text(h.field("UserName"));
            pass.set_text(h.field("Password"));
            repeat.set_text(h.field("Password"));
            url.set_text(h.field("URL"));
            notes.buffer().set_text(h.field("Notes"));
            *extra.borrow_mut() = h.fields.iter().filter(|f| !STD.contains(&f.key.as_str())).cloned().collect();
            refill();
        });
    }

    // ---- Buttons
    let ok = gtk::Button::with_label(&strings::plain("PwEntryForm.m_btnOK", "OK"));
    ok.add_css_class("suggested-action");
    let cancel = gtk::Button::with_label(&strings::plain("PwEntryForm.m_btnCancel", "Cancel"));
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    buttons.set_margin_top(8);
    buttons.set_margin_bottom(10);
    buttons.set_margin_end(12);
    buttons.append(&ok);
    buttons.append(&cancel);
    root.append(&buttons);
    win.set_child(Some(&root));
    win.set_default_widget(Some(&ok));
    {
        let win = win.clone();
        cancel.connect_clicked(move |_| win.close());
    }
    {
        let (win, nb) = (win.clone(), notebook.clone());
        ok.connect_clicked(move |_| {
            if pass.text() != repeat.text() {
                err.set_text(tr("The password and its repetition do not match."));
                return;
            }
            let expiry_t = if expires.is_active() {
                match parse_local(&expiry.text()) {
                    Some(t) => Some(t),
                    None => {
                        err.set_text(tr("The expiry date must look like YYYY-MM-DD HH:MM:SS."));
                        return;
                    }
                }
            } else {
                orig.expiry
            };
            let b = notes.buffer();
            let values = [title.text().to_string(), user.text().to_string(), pass.text().to_string(), url.text().to_string(), b.text(&b.start_iter(), &b.end_iter(), false).to_string()];
            let mut e = orig.clone();
            let mut fields: Vec<Field> = STD
                .iter()
                .zip(values)
                .map(|(k, v)| Field { key: k.to_string(), value: v, protected: orig.fields.iter().find(|f| f.key == *k).map_or(*k == "Password", |f| f.protected) })
                .collect();
            fields.extend(extra.borrow().iter().cloned());
            e.fields = fields;
            e.icon_id = icon_id.get();
            e.custom_icon = custom_icon.borrow().clone();
            e.expires = expires.is_active();
            e.expiry = expiry_t;
            e.tags = tags.text().split([';', ',']).map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect();
            let hex = |c: gdk::RGBA| format!("#{:02X}{:02X}{:02X}", (c.red() * 255.0).round() as u8, (c.green() * 255.0).round() as u8, (c.blue() * 255.0).round() as u8);
            e.fg_color = if fg_on.is_active() { hex(fg.rgba()) } else { String::new() };
            e.bg_color = if bg_on.is_active() { hex(bg.rgba()) } else { String::new() };
            e.override_url = ourl.text().to_string();
            e.autotype_enabled = at_on.is_active();
            e.autotype_sequence = if own.is_active() { seq.text().trim().to_string() } else { String::new() };
            if !e.autotype_sequence.is_empty() {
                if let Err(m) = kdbx::autotype::compile(&e.autotype_sequence, &e, 0) {
                    nb.set_current_page(Some(0)); // the error line is on the first tab
                    err.set_text(&tr("Auto-type sequence: {m}").replace("{m}", &crate::strings::tr_msg(&m)));
                    return;
                }
            }
            on_ok(e, files.borrow().iter().map(|(n, d, changed)| (n.clone(), changed.then(|| d.clone()))).collect());
            win.close();
        });
    }
    #[cfg(debug_assertions)]
    if let Some(n) = crate::devtest::env("KIPASS_DEV_TAB").and_then(|n| n.parse().ok()) {
        notebook.set_current_page(Some(n));
    }
    win.present();
    title_focus.grab_focus();
}

/// Replace field `at` (or append); a field with the same name is overwritten, never duplicated.
fn put_field(list: &mut Vec<Field>, at: Option<usize>, f: Field) {
    if let Some(i) = at {
        list.remove(i);
    }
    match list.iter_mut().find(|x| x.key == f.key) {
        Some(x) => *x = f,
        None => list.push(f),
    }
}

/// Name, value and "protect" switch of a custom string field.
fn field_dialog(parent: &gtk::Window, cur: Option<Field>, on_ok: impl Fn(Field) + 'static) {
    let win = gtk::Window::builder().transient_for(parent).modal(true).title(strings::plain("KPRes.EditStringField", "String Field")).resizable(false).build();
    let grid = gtk::Grid::builder().row_spacing(8).column_spacing(10).margin_top(12).margin_bottom(12).margin_start(12).margin_end(12).build();
    let name = gtk::Entry::builder().text(cur.as_ref().map_or("", |f| f.key.as_str())).hexpand(true).width_chars(34).build();
    let value = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).build();
    value.buffer().set_text(cur.as_ref().map_or("", |f| f.value.as_str()));
    let scroll = gtk::ScrolledWindow::builder().child(&value).min_content_height(80).has_frame(true).build();
    let protect = gtk::CheckButton::with_label(tr("Protect the value in the database"));
    protect.set_active(cur.as_ref().is_some_and(|f| f.protected));
    let err = gtk::Label::builder().xalign(0.0).build();
    err.add_css_class("error");
    grid.attach(&label(tr("Name:")), 0, 0, 1, 1);
    grid.attach(&name, 1, 0, 1, 1);
    grid.attach(&label(tr("Value:")), 0, 1, 1, 1);
    grid.attach(&scroll, 1, 1, 1, 1);
    grid.attach(&protect, 1, 2, 1, 1);
    grid.attach(&err, 0, 3, 2, 1);
    let ok = gtk::Button::with_label("OK");
    ok.add_css_class("suggested-action");
    let cancel = gtk::Button::with_label(tr("Cancel"));
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    buttons.append(&ok);
    buttons.append(&cancel);
    grid.attach(&buttons, 0, 4, 2, 1);
    win.set_child(Some(&grid));
    {
        let win = win.clone();
        cancel.connect_clicked(move |_| win.close());
    }
    {
        let win = win.clone();
        ok.connect_clicked(move |_| {
            let key = name.text().trim().to_string();
            if key.is_empty() {
                err.set_text(tr("Enter a field name."));
                return;
            }
            if STD.contains(&key.as_str()) {
                err.set_text(tr("This name is used by a standard field."));
                return;
            }
            let b = value.buffer();
            on_ok(Field { key, value: b.text(&b.start_iter(), &b.end_iter(), false).to_string(), protected: protect.is_active() });
            win.close();
        });
    }
    win.present();
}
