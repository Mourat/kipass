// KiPass: a KeePass 2 style password manager for Linux.
// GtkTreeView and friends are "deprecated" in GTK 4 but give the classic KeePass look.
#![allow(deprecated)]

#[cfg(debug_assertions)]
mod devtest;
mod autopick;
mod autotype;
mod entryform;
mod find;
mod genwin;
mod groupform;
mod grouppick;
mod iconpick;
mod icons;
mod keyform;
mod menu_def;
mod otpform;
mod prompt;
mod settings;
mod strings;
mod tray;
mod update;

use crate::strings::tr;
use gtk4::{self as gtk, gio, glib, prelude::*};
use kdbx::{CompositeKey, Database, Entry, Group};
use menu_def::{Item, MENU};
use std::{cell::{Cell, RefCell}, path::PathBuf, rc::Rc};

const APP_NAME: &str = "KiPass";

fn main() -> glib::ExitCode {
    #[cfg(debug_assertions)]
    if let (Some(p), Some(kind)) = (devtest::env("KIPASS_DEV_DEMO"), devtest::env("KIPASS_DEV_DEMO_KIND")) {
        devtest::demo(&p, &kind);
        return glib::ExitCode::SUCCESS;
    }
    let app = gtk::Application::builder().application_id("org.kipass.KiPass").flags(gio::ApplicationFlags::HANDLES_OPEN).build();
    let ui: Rc<RefCell<Option<Rc<Ui>>>> = Rc::default();
    // Global auto-type: a GNOME keyboard shortcut runs `kipass --auto-type`. That process reads the
    // active window's title and hands it to the running KiPass, or starts KiPass with it.
    app.add_main_option("auto-type", glib::Char::from(b'a'), glib::OptionFlags::NONE, glib::OptionArg::None, "Auto-type into the active window", None);
    app.add_main_option("hidden", glib::Char::from(0), glib::OptionFlags::NONE, glib::OptionArg::None, "Start without a window, in the tray", None);
    let hidden: Rc<Cell<bool>> = Rc::default();
    let started_for: Rc<RefCell<Option<Option<String>>>> = Rc::default();
    {
        let (started_for, hidden) = (started_for.clone(), hidden.clone());
        app.connect_handle_local_options(move |app, opts| {
            hidden.set(opts.contains("hidden"));
            // A hidden start when KiPass already runs (a second autostart) has nothing to do.
            if hidden.get() && app.register(gio::Cancellable::NONE).is_ok() && app.is_remote() {
                return std::ops::ControlFlow::Break(glib::ExitCode::SUCCESS);
            }
            if !opts.contains("auto-type") {
                return std::ops::ControlFlow::Continue(());
            }
            let title = autotype::focused_window_title();
            if app.register(gio::Cancellable::NONE).is_ok() && app.is_remote() {
                app.activate_action("auto-type", Some(&title.unwrap_or_default().to_variant()));
                return std::ops::ControlFlow::Break(glib::ExitCode::SUCCESS);
            }
            *started_for.borrow_mut() = Some(title);
            std::ops::ControlFlow::Continue(())
        });
    }
    {
        let at = gio::SimpleAction::new("auto-type", Some(glib::VariantTy::STRING));
        let ui = ui.clone();
        at.connect_activate(move |_, p| {
            let title = p.and_then(|p| p.get::<String>()).filter(|t| !t.is_empty());
            if let Some(ui) = ui.borrow().as_ref() {
                ui.global_autotype(title);
            }
        });
        app.add_action(&at);
    }
    {
        let ui = ui.clone();
        app.connect_activate(move |app| {
            if let Some(ui) = ui.borrow().as_ref() {
                return ui.win.present();
            }
            let new = Ui::new(app);
            *ui.borrow_mut() = Some(new.clone());
            if hidden.get() {
                // Only the first start is hidden: opening KiPass from the menu later must show the window.
                hidden.set(false);
                new.sync_tray();
                // Without a tray the program would be invisible and unreachable: show it minimised instead.
                if !new.tray_alive() {
                    new.win.present();
                    new.win.minimize();
                }
                return;
            }
            new.win.present();
            new.sync_tray();
            if let Some(title) = started_for.borrow_mut().take() {
                return new.global_autotype(title);
            }
            let st = new.settings.borrow().clone();
            if let (true, Some(p)) = (st.open_last, st.last_file.filter(|p| p.exists())) {
                new.open_file(p);
            }
        });
    }
    {
        let ui = ui.clone();
        app.connect_open(move |app, files, _| {
            let ui = ui.borrow_mut().get_or_insert_with(|| Ui::new(app)).clone();
            ui.win.present();
            ui.sync_tray();
            if let Some(p) = files.first().and_then(|f| f.path()) {
                ui.open_file(p);
            }
            #[cfg(debug_assertions)]
            {
                // Test hooks: run a window action or a quick search, then screenshot the active window.
                let (ui, app) = (ui.clone(), app.clone());
                glib::timeout_add_local_once(std::time::Duration::from_secs(3), move || {
                    if let Some(p2) = devtest::env("KIPASS_DEV_OPEN2") {
                        // A second TEST database next to the first; the password hook unlocks it.
                        ui.open_file(p2.into());
                    }
                    if let Some(p1) = devtest::env("KIPASS_DEV_BACK") {
                        let ui = ui.clone();
                        glib::timeout_add_local_once(std::time::Duration::from_secs(4), move || ui.open_file(p1.into()));
                    }
                    if devtest::env("KIPASS_DEV_LOCK").is_some() {
                        let ui = ui.clone();
                        // A dialog still open when the lock comes must be closed by it.
                        let left = gtk::Window::builder().transient_for(&ui.win).modal(true).title("left open").build();
                        left.present();
                        glib::timeout_add_local_once(std::time::Duration::from_secs(3), move || {
                            ui.toggle_lock(true);
                            eprintln!("devtest: dialog open after lock: {}", left.is_visible());
                        });
                    }
                    if let Some(shot) = devtest::env("KIPASS_DEV_SWITCHER") {
                        let (ui, app) = (ui.clone(), app.clone());
                        glib::timeout_add_local_once(std::time::Duration::from_secs(5), move || {
                            ui.switcher.popup();
                            if let Some(pop) = ui.switcher.popover() {
                                glib::timeout_add_local_once(std::time::Duration::from_millis(800), move || {
                                    devtest::shoot(&pop, &shot);
                                    app.quit();
                                });
                            }
                        });
                    }
                    if let Some(g) = devtest::env("KIPASS_DEV_GROUP").and_then(|g| g.parse().ok()) {
                        if let Some(it) = find_group_iter(&ui.group_store, None, g) {
                            ui.group_view.selection().select_iter(&it);
                        }
                    }
                    if let Some(t) = devtest::env("KIPASS_DEV_QUICK") {
                        ui.quick.set_text(&t);
                    }
                    if let Some(title) = devtest::env("KIPASS_DEV_ADD_ENTRY") {
                        // Add an entry to the open TEST database and save it, to check the whole save path.
                        let ui2 = ui.clone();
                        ui.edit(move |db, now| {
                            let root = db.root_group().map(|g| g.uuid).unwrap_or_default();
                            let mut e = db.new_entry();
                            e.fields[0].value = title.clone();
                            e.fields[2].value = "pässword-ключ".into();
                            let u = db.add_entry(&root, &e, now)?;
                            Ok(Some((Some(root), Some(u))))
                        });
                        ui2.save(None);
                    }
                    if devtest::env("KIPASS_DEV_ACTION").is_some() {
                        ui.entry_view.selection().select_path(&gtk::TreePath::from_indices(&[0]));
                    }
                    if let Some(shot) = devtest::env("KIPASS_DEV_CONTEXT") {
                        if let Some(pop) = ui.entry_view.parent().and_then(|h| h.last_child()).and_downcast::<gtk::PopoverMenu>() {
                            pop.set_pointing_to(Some(&gtk::gdk::Rectangle::new(80, 60, 1, 1)));
                            pop.popup();
                            let app = app.clone();
                            glib::timeout_add_local_once(std::time::Duration::from_millis(800), move || {
                                devtest::shoot(&pop, &shot);
                                app.quit();
                            });
                        }
                    }
                    if let Some(p) = devtest::env("KIPASS_DEV_NEW_AGENTS") {
                        ui.create_agents_database(p.into());
                    }
                    if let Some(p) = devtest::env("KIPASS_DEV_NEW_DB") {
                        ui.create_database(p.into(), prompt::KeyInput { password: Some("test-pass".into()), key_file: None });
                    }
                    if devtest::env("KIPASS_DEV_MOVE").is_some() {
                        let (uuid, last) = { let o = ui.open.borrow(); let o = o.as_ref().unwrap(); (o.groups[0].entries[0].uuid.clone(), o.groups.len() as u32 - 1) };
                        ui.move_to(false, uuid, last);
                    }
                    if devtest::env("KIPASS_DEV_ICONPICK").is_some() {
                        iconpick::show(ui.win.upcast_ref(), Some(3), "mail", |_| {});
                    }
                    if devtest::env("KIPASS_DEV_OTPFORM").is_some() {
                        otpform::show(ui.win.upcast_ref(), kdbx::otp::Totp::from_uri("otpauth://totp/x?secret=JBSWY3DPEHPK3PXP"), |_| {});
                    }
                    if let Some(a) = devtest::env("KIPASS_DEV_ACTION") {
                        gtk::prelude::ActionGroupExt::activate_action(&ui.win, &a, None);
                    }
                    if let Some(spec) = devtest::env("KIPASS_DEV_SETTING") {
                        // "label=on|off": toggle that option in the open settings dialog and press OK.
                        if let Some((l, v)) = spec.split_once('=') {
                            let (l, v) = (l.to_string(), v == "on");
                            glib::timeout_add_local_once(std::time::Duration::from_millis(500), move || devtest::settings_set(&l, v));
                        }
                    }
                    if let Some(s) = devtest::env("KIPASS_DEV_CLOSE") {
                        // After s seconds: close the window and report whether it is still there.
                        let ui = ui.clone();
                        glib::timeout_add_local_once(std::time::Duration::from_secs(s.parse().unwrap_or(1)), move || {
                            ui.win.close();
                            eprintln!("DEV after close: visible={} tray={}", ui.win.is_visible(), ui.tray_alive());
                        });
                    }
                    if let Some(path) = devtest::env("KIPASS_DEV_DIALOG_SHOT") {
                        glib::timeout_add_local_once(std::time::Duration::from_millis(800), move || {
                            // Dialogs are plain toplevels, not application windows: take the newest one.
                            let main: &gtk::Window = ui.win.upcast_ref();
                            let tops = gtk::Window::list_toplevels();
                            let w = tops.iter().filter_map(|w| w.clone().downcast::<gtk::Window>().ok()).find(|w| w != main && w.is_visible());
                            devtest::shoot(w.as_ref().unwrap_or(main), &path);
                            app.quit();
                        });
                    }
                });
            }
            #[cfg(debug_assertions)]
            if let Some(path) = devtest::env("KIPASS_DEV_SHOT") {
                let (ui, app) = (ui.clone(), app.clone());
                let delay = devtest::env("KIPASS_DEV_DELAY").and_then(|d| d.parse().ok()).unwrap_or(4);
                glib::timeout_add_local_once(std::time::Duration::from_secs(delay), move || {
                    if ui.entry_view.selection().count_selected_rows() == 0 {
                        ui.entry_view.selection().select_path(&gtk::TreePath::from_indices(&[0]));
                    }
                    glib::timeout_add_local_once(std::time::Duration::from_millis(300), move || {
                        // A dialog opened by simulated keys is shot instead of the main window.
                        let main: &gtk::Window = ui.win.upcast_ref();
                        let tops = gtk::Window::list_toplevels();
                        let dialog = tops.iter().filter_map(|w| w.clone().downcast::<gtk::Window>().ok()).find(|w| w != main && w.is_visible());
                        match dialog {
                            Some(d) => devtest::shoot(&d, &path),
                            None => devtest::shoot(&ui.win, &path),
                        }
                        app.quit();
                    });
                });
            }
        });
    }
    app.run()
}

/// An open database and the flat list of its groups (entries included, subgroups removed).
struct OpenDb {
    path: PathBuf,
    db: Database,
    key: CompositeKey,
    groups: Vec<Group>,
    /// Changed since it was opened or saved.
    dirty: bool,
    /// Size and modification time of the file when we last read or wrote it.
    disk: Option<(std::time::SystemTime, u64)>,
}

/// A database that is open but not on screen, with what was selected in it.
struct Parked {
    db: OpenDb,
    group: Option<String>,
    entry: Option<String>,
    /// Text of the quick search box.
    query: String,
}

struct Ui {
    win: gtk::ApplicationWindow,
    group_store: gtk::TreeStore,
    group_view: gtk::TreeView,
    entry_store: gtk::ListStore,
    entry_view: gtk::TreeView,
    details: gtk::TextBuffer,
    details_box: gtk::ScrolledWindow,
    toolbar: gtk::Box,
    status: gtk::Label,
    selected: gtk::Label,
    quick: gtk::SearchEntry,
    /// The database on screen. Search, auto-type and every command work on this one only.
    open: RefCell<Option<OpenDb>>,
    /// The other open databases; a switch swaps one of them with `open`.
    parked: RefCell<Vec<Parked>>,
    /// Menu button that shows the open databases.
    switcher: gtk::MenuButton,
    me: RefCell<std::rc::Weak<Ui>>,
    /// Path of the database while the workspace is locked.
    locked: RefCell<Option<PathBuf>>,
    /// (group, entry) pairs of the current search; `None` while a group is shown.
    results: RefCell<Option<Vec<(usize, usize)>>>,
    last_query: RefCell<kdbx::search::Query>,
    /// Set during a click or key press in the group tree. Only such a pick ends a search:
    /// GTK also selects a group by itself when the tree gets the focus (window restored).
    group_pick: Cell<bool>,
    /// Locked by the idle timer while the user was elsewhere: ask for the key when they come back.
    ask_on_return: Cell<bool>,
    /// "New version available" notice under the group tree.
    update_bar: gtk::Box,
    update_label: gtk::Label,
    update_button: gtk::Button,
    /// Newest release found by the update check.
    update_version: RefCell<Option<String>>,
    /// Counts clipboard copies so that an old timer never clears a newer copy.
    clip_gen: Cell<u32>,
    /// Set once the user has decided about unsaved changes, so closing the window goes through.
    force_close: Cell<bool>,
    /// The tray icon, when it runs; closing the window hides it only while this is alive.
    tray: RefCell<Option<ksni::blocking::Handle<tray::KiTray>>>,
    /// Set by Quit so that the close request is not turned into "hide to the tray".
    quitting: Cell<bool>,
    /// Show passwords in the list and the details instead of asterisks (Ctrl+H, as in KeePass).
    show_passwords: Cell<bool>,
    settings: RefCell<settings::Settings>,
    /// Monotonic time (seconds) of the last key press, click or pointer move in the main window.
    last_input: Cell<i64>,
    typer: RefCell<Option<Rc<autotype::Typer>>>,
    /// A hotkey auto-type waiting for the database to be unlocked: the window title, if known.
    pending_autotype: RefCell<Option<Option<String>>>,
}

// Group tree columns: icon, name, group index, expanded
const G_ICON: u32 = 0;
const G_NAME: u32 = 1;
const G_ID: u32 = 2;
const G_EXPANDED: u32 = 3;
// Entry list columns: icon, title, user, password, url, notes, entry index, expired, group index
const E_COLS: [(&str, &str); 5] = [("Title", "Title"), ("UserName", "User Name"), ("Password", "Password"), ("URL", "URL"), ("Notes", "Notes")];

impl Ui {
    fn new(app: &gtk::Application) -> Rc<Ui> {
        let saved = settings::Settings::load();
        let win = gtk::ApplicationWindow::builder().application(app).title(APP_NAME).default_width(saved.win_w).default_height(saved.win_h).maximized(saved.win_max).build();
        let vbox = gtk::Box::new(gtk::Orientation::Vertical, 0);
        // The round icons need more room than the old 16 px pictures.
        let css = gtk::CssProvider::new();
        css.load_from_data("treeview image, treeview .icon, treeview .cell { -gtk-icon-size: 20px; }");
        if let Some(d) = gtk::gdk::Display::default() {
            gtk::style_context_add_provider_for_display(&d, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        }

        let menu = build_menu(MENU);
        let menubar = gtk::PopoverMenuBar::from_model(Some(&menu));
        vbox.append(&menubar);

        let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        toolbar.set_margin_start(4);
        toolbar.set_margin_end(4);
        toolbar.set_margin_top(2);
        toolbar.set_margin_bottom(2);
        vbox.append(&toolbar);
        vbox.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

        let group_store = gtk::TreeStore::new(&[gio::Icon::static_type(), String::static_type(), u32::static_type(), bool::static_type()]);
        let group_view = gtk::TreeView::with_model(&group_store);
        group_view.set_headers_visible(false);
        let col = gtk::TreeViewColumn::new();
        let pix = gtk::CellRendererPixbuf::new();
        let txt = gtk::CellRendererText::new();
        col.pack_start(&pix, false);
        col.pack_start(&txt, true);
        col.add_attribute(&pix, "gicon", G_ICON as i32);
        col.add_attribute(&txt, "text", G_NAME as i32);
        group_view.append_column(&col);
        let group_scroll = gtk::ScrolledWindow::builder().child(&group_view).hscrollbar_policy(gtk::PolicyType::Automatic).build();
        group_scroll.set_size_request(160, -1);

        let entry_store = gtk::ListStore::new(&[
            gio::Icon::static_type(),
            String::static_type(),
            String::static_type(),
            String::static_type(),
            String::static_type(),
            String::static_type(),
            u32::static_type(),
            bool::static_type(),
            u32::static_type(),
        ]);
        let entry_view = gtk::TreeView::with_model(&entry_store);
        entry_view.set_enable_search(false);
        for (i, (key, fallback)) in E_COLS.iter().enumerate() {
            let col = gtk::TreeViewColumn::new();
            col.set_title(&strings::plain(&format!("KPRes.{key}"), fallback));
            col.set_resizable(true);
            col.set_sort_column_id(i as i32 + 1);
            col.set_min_width(60);
            col.set_fixed_width(if i == 4 { 220 } else { 140 });
            if i == 0 {
                let pix = gtk::CellRendererPixbuf::new();
                col.pack_start(&pix, false);
                col.add_attribute(&pix, "gicon", 0);
            }
            let txt = gtk::CellRendererText::new();
            txt.set_ellipsize(gtk::pango::EllipsizeMode::End);
            col.pack_start(&txt, true);
            col.add_attribute(&txt, "text", i as i32 + 1);
            col.add_attribute(&txt, "strikethrough", 7); // expired entries are struck through, as in KeePass
            entry_view.append_column(&col);
        }
        let entry_scroll = gtk::ScrolledWindow::builder().child(&entry_view).hexpand(true).vexpand(true).build();

        let details = gtk::TextBuffer::new(None);
        details.create_tag(Some("bold"), &[("weight", &700i32)]);
        let details_view = gtk::TextView::with_buffer(&details);
        details_view.set_editable(false);
        details_view.set_cursor_visible(false);
        details_view.set_wrap_mode(gtk::WrapMode::WordChar);
        details_view.set_left_margin(6);
        details_view.set_top_margin(4);
        let details_box = gtk::ScrolledWindow::builder().child(&details_view).build();
        details_box.set_size_request(-1, 110);

        let right = gtk::Paned::new(gtk::Orientation::Vertical);
        right.set_start_child(Some(&entry_scroll));
        right.set_end_child(Some(&details_box));
        right.set_resize_start_child(true);
        right.set_resize_end_child(false);
        right.set_shrink_end_child(false);
        right.set_position(330);
        let main = gtk::Paned::new(gtk::Orientation::Horizontal);
        group_scroll.set_vexpand(true);
        let (update_bar, update_label, update_button) = update_bar();
        let left = gtk::Box::new(gtk::Orientation::Vertical, 0);
        left.append(&group_scroll);
        left.append(&update_bar);
        main.set_start_child(Some(&left));
        main.set_end_child(Some(&right));
        main.set_resize_start_child(false);
        main.set_shrink_start_child(false);
        main.set_position(200);
        main.set_vexpand(true);
        vbox.append(&main);

        // Status bar: "Ready." on the left, selection count on the right.
        vbox.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        bar.set_margin_start(6);
        bar.set_margin_end(6);
        bar.set_margin_top(2);
        bar.set_margin_bottom(2);
        let status = gtk::Label::builder().xalign(0.0).hexpand(true).label(strings::plain("KPRes.Ready", "Ready.")).build();
        let selected = gtk::Label::new(Some(tr("0 entries")));
        bar.append(&status);
        bar.append(&selected);
        vbox.append(&bar);
        win.set_child(Some(&vbox));

        let ui = Rc::new(Ui {
            win,
            group_store,
            group_view,
            entry_store,
            entry_view,
            details,
            details_box,
            toolbar,
            status,
            selected,
            quick: gtk::SearchEntry::builder().placeholder_text(strings::plain("KPRes.Search", "Search...")).sensitive(false).width_chars(22).build(),
            open: RefCell::new(None),
            parked: RefCell::default(),
            switcher: gtk::MenuButton::builder().visible(false).build(),
            me: RefCell::default(),
            locked: RefCell::new(None),
            results: RefCell::new(None),
            last_query: RefCell::new(kdbx::search::Query::default()),
            group_pick: Cell::new(false),
            ask_on_return: Cell::new(false),
            update_bar,
            update_label,
            update_button,
            update_version: RefCell::default(),
            clip_gen: Cell::new(0),
            force_close: Cell::new(false),
            tray: RefCell::default(),
            quitting: Cell::new(false),
            show_passwords: Cell::new(false),
            settings: RefCell::new(settings::Settings::load()),
            last_input: Cell::new(glib::monotonic_time() / 1_000_000),
            typer: RefCell::default(),
            pending_autotype: RefCell::default(),
        });
        *ui.me.borrow_mut() = Rc::downgrade(&ui);
        ui.build_toolbar();
        ui.add_actions(app);
        ui.connect_selection();
        ui.connect_context_menus();
        ui.connect_list_shortcuts();
        ui.connect_drag_and_drop();
        ui.watch_idle();
        ui.block_under_dialogs();
        {
            let u = Rc::downgrade(&ui);
            ui.update_button.connect_clicked(move |_| {
                if let Some(u) = u.upgrade() {
                    u.install_update();
                }
            });
        }
        ui.update_title();
        if ui.settings.borrow().check_updates {
            ui.check_updates(false);
        }
        ui
    }

    fn build_toolbar(self: &Rc<Self>) {
        // (menu item the button triggers, theme icon) in KeePass order; None = separator
        let buttons: [Option<(&str, &str)>; 15] = [
            Some(("m_menuFileNew", "document-new-symbolic")),
            Some(("m_menuFileOpenLocal", "document-open-symbolic")),
            Some(("m_menuFileSave", "document-save-symbolic")),
            None,
            Some(("m_menuEntryAdd", "list-add-symbolic")),
            None,
            Some(("m_menuEntryCopyUserName", "avatar-default-symbolic")),
            Some(("m_menuEntryCopyPassword", "dialog-password-symbolic")),
            Some(("m_menuEntryOpenUrl", "web-browser-symbolic")),
            Some(("m_menuEntryCopyUrl", "edit-copy-symbolic")),
            Some(("m_menuEntryPerformAutoType", "input-keyboard-symbolic")),
            None,
            Some(("m_menuFindInDatabase", "edit-find-symbolic")),
            None,
            Some(("m_menuFileLock", "changes-prevent-symbolic")),
        ];
        for b in buttons {
            match b {
                None => self.toolbar.append(&gtk::Separator::new(gtk::Orientation::Vertical)),
                Some((cmd, icon)) => {
                    let btn = gtk::Button::from_icon_name(icon);
                    btn.add_css_class("flat");
                    btn.set_action_name(Some(&format!("win.{cmd}")));
                    btn.set_tooltip_text(Some(&menu_text(cmd, false).trim_end_matches('.').to_string()));
                    btn.set_focusable(false);
                    self.toolbar.append(&btn);
                }
            }
        }
        // The open databases and the quick search box on the right.
        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        self.toolbar.append(&spacer);
        self.switcher.add_css_class("flat");
        self.switcher.set_focusable(false);
        self.switcher.set_margin_end(6);
        self.toolbar.append(&self.switcher);
        self.toolbar.append(&self.quick);
        let close = gtk::Button::from_icon_name("window-close-symbolic");
        close.add_css_class("flat");
        close.set_action_name(Some("win.m_menuFileClose"));
        close.set_focusable(false);
        self.toolbar.append(&close);
    }

    fn add_actions(self: &Rc<Self>, app: &gtk::Application) {
        let add = |name: &str, f: Box<dyn Fn(&Rc<Ui>)>| {
            let action = gio::SimpleAction::new(name, None);
            let ui = Rc::downgrade(self);
            action.connect_activate(move |_, _| {
                if let Some(ui) = ui.upgrade() {
                    f(&ui);
                }
            });
            self.win.add_action(&action);
            action
        };
        add("m_menuFileOpenLocal", Box::new(|ui| ui.choose_file()));
        add("m_menuFileNew", Box::new(|ui| ui.new_database()));
        add("m_menuFileNewAgents", Box::new(|ui| ui.new_agents_database()));
        add("m_menuFileChangeMasterKey", Box::new(|ui| ui.change_master_key())).set_enabled(false);
        add("m_menuFileClose", Box::new(|ui| {
            let u = ui.clone();
            ui.confirm_discard(move || u.close_current());
        }))
        .set_enabled(false);
        add("m_menuFileSave", Box::new(|ui| ui.save(None))).set_enabled(false);
        add("m_menuFileSaveAsLocal", Box::new(|ui| ui.save_as())).set_enabled(false);
        add("m_menuEntryAdd", Box::new(|ui| ui.add_entry())).set_enabled(false);
        add("m_menuEntryEdit", Box::new(|ui| ui.edit_entry())).set_enabled(false);
        add("m_menuEntryDuplicate", Box::new(|ui| ui.duplicate_entry())).set_enabled(false);
        add("m_menuEntryDelete", Box::new(|ui| ui.delete_entry())).set_enabled(false);
        add("m_menuEntryMoveToGroup", Box::new(|ui| ui.move_entry_to_group())).set_enabled(false);
        add("m_menuGroupAdd", Box::new(|ui| ui.add_group())).set_enabled(false);
        add("m_menuGroupEdit", Box::new(|ui| ui.edit_group())).set_enabled(false);
        add("m_menuGroupDelete", Box::new(|ui| ui.delete_group())).set_enabled(false);
        add("m_menuFileExit", Box::new(|ui| ui.quit()));
        add("m_menuFileLock", Box::new(|ui| ui.toggle_lock(true))).set_enabled(false);
        add("m_menuEntryCopyUserName", Box::new(|ui| ui.copy_field("UserName", false))).set_enabled(false);
        add("m_menuEntryCopyPassword", Box::new(|ui| ui.copy_field("Password", true))).set_enabled(false);
        add("m_menuEntryCopyUrl", Box::new(|ui| ui.copy_field("URL", false))).set_enabled(false);
        add("copy-otp", Box::new(|ui| ui.copy_otp())).set_enabled(false);
        add("m_menuEntryPerformAutoType", Box::new(|ui| ui.perform_autotype())).set_enabled(false);
        add("m_menuEntryOpenUrl", Box::new(|ui| ui.open_url())).set_enabled(false);
        add("m_menuFindInDatabase", Box::new(|ui| ui.find())).set_enabled(false);
        add("m_menuToolsPwGenerator", Box::new(|ui| genwin::show(ui.win.upcast_ref(), None)));
        add("m_menuHelpAbout", Box::new(|ui| ui.about()));
        add("m_menuHelpCheckForUpdates", Box::new(|ui| ui.check_updates(true)));
        add("m_menuToolsOptions", Box::new(|ui| {
            let u = ui.clone();
            settings::show(ui.win.upcast_ref(), &ui.settings.borrow(), move |s| {
                s.save();
                settings::set_autostart(s.autostart);
                *u.settings.borrow_mut() = s;
                u.sync_tray();
            });
        }));
        add("toggle-passwords", Box::new(|ui| {
            ui.show_passwords.set(!ui.show_passwords.get());
            let keep = ui.current_entry();
            ui.fill_entries();
            if let Some(it) = keep.and_then(|k| ui.row_of(k)) {
                ui.entry_view.selection().select_iter(&it);
            }
        }));
        app.set_accels_for_action("win.toggle-passwords", &["<Control>h"]);

        // KeePass shortcuts for the commands that work in this version.
        for (cmd, accel) in menu_def::SHORTCUTS {
            // Plain keys (Delete, Return) are handled on the lists themselves so that text fields keep working;
            // so are the entry commands that share keys with copy and paste in text fields.
            if self.win.lookup_action(cmd).is_some() && accel.contains('>') && list_accel(cmd).is_none() {
                let accel = lowercase_key(accel);
                app.set_accels_for_action(&format!("win.{cmd}"), &[accel.as_str()]);
            }
        }
    }

    /// Entry shortcuts that only work while the entry list has the focus (Ctrl+C there copies
    /// the password, in the search box it copies text, as in KeePass).
    fn connect_list_shortcuts(&self) {
        let sc = gtk::ShortcutController::new();
        for (cmd, accel) in LIST_ACCELS {
            if let (Some(trigger), Some(_)) = (gtk::ShortcutTrigger::parse_string(accel), self.win.lookup_action(cmd)) {
                sc.add_shortcut(gtk::Shortcut::new(Some(trigger), Some(gtk::NamedAction::new(&format!("win.{cmd}")))));
            }
        }
        self.entry_view.add_controller(sc);
    }

    fn connect_selection(self: &Rc<Self>) {
        let ui = Rc::downgrade(self);
        self.group_view.selection().connect_changed(move |sel| {
            if let Some(ui) = ui.upgrade() {
                if ui.results.borrow().is_some() && !ui.group_pick.get() {
                    sel.unselect_all();
                    return;
                }
                if ui.selected_group().is_some() {
                    // Picking a group ends a search.
                    *ui.results.borrow_mut() = None;
                    ui.fill_entries();
                }
            }
        });
        let mark = {
            let ui = Rc::downgrade(self);
            move || {
                if let Some(ui) = ui.upgrade() {
                    ui.group_pick.set(true);
                    let ui = Rc::downgrade(&ui);
                    glib::idle_add_local_once(move || {
                        if let Some(ui) = ui.upgrade() {
                            ui.group_pick.set(false);
                        }
                    });
                }
            }
        };
        let click = gtk::GestureClick::new();
        click.set_propagation_phase(gtk::PropagationPhase::Capture);
        let m = mark.clone();
        click.connect_pressed(move |_, _, _, _| m());
        let m = mark.clone();
        click.connect_released(move |_, _, _, _| m());
        self.group_view.add_controller(click);
        let key = gtk::EventControllerKey::new();
        key.set_propagation_phase(gtk::PropagationPhase::Capture);
        key.connect_key_pressed(move |_, _, _, _| {
            mark();
            glib::Propagation::Proceed
        });
        self.group_view.add_controller(key);
        let ui = Rc::downgrade(self);
        self.entry_view.connect_row_activated(move |_, _, _| {
            if let Some(ui) = ui.upgrade() {
                ui.edit_entry();
            }
        });
        for (view, is_entry) in [(&self.entry_view, true), (&self.group_view, false)] {
            let key = gtk::EventControllerKey::new();
            let ui = Rc::downgrade(self);
            key.connect_key_pressed(move |_, k, _, _| {
                let Some(ui) = ui.upgrade() else { return glib::Propagation::Proceed };
                if k == gtk::gdk::Key::Delete {
                    if is_entry {
                        ui.delete_entry();
                    } else {
                        ui.delete_group();
                    }
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
            view.add_controller(key);
        }
        let ui = Rc::downgrade(self);
        self.win.connect_close_request(move |_| {
            let Some(ui) = ui.upgrade() else { return glib::Propagation::Proceed };
            ui.save_window_size();
            let quitting = ui.quitting.replace(false);
            if !quitting && !ui.force_close.get() && ui.settings.borrow().tray && ui.tray_alive() {
                // Leaving the app: the idle timer keeps counting and locks as if the window were in the background.
                ui.win.set_visible(false);
                return glib::Propagation::Stop;
            }
            if ui.force_close.get() || !ui.any_dirty() {
                ui.clear_clipboard();
                return glib::Propagation::Proceed;
            }
            let u = ui.clone();
            ui.drop_all(move || {
                u.force_close.set(true);
                u.win.close();
            });
            glib::Propagation::Stop
        });
        let ui = Rc::downgrade(self);
        self.quick.connect_activate(move |q| {
            if let Some(ui) = ui.upgrade() {
                ui.quick_find(q.text().as_str());
            }
        });
        let ui = Rc::downgrade(self);
        self.quick.connect_search_changed(move |q| {
            if let Some(ui) = ui.upgrade() {
                ui.quick_find(q.text().as_str());
            }
        });
        let ui = Rc::downgrade(self);
        self.entry_view.selection().connect_changed(move |_| {
            if let Some(ui) = ui.upgrade() {
                ui.show_details();
            }
        });
    }

    fn update_title(&self) {
        let title = match &*self.open.borrow() {
            Some(o) => format!("{}{} - {APP_NAME}", if o.dirty { "* " } else { "" }, o.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            None => match &*self.locked.borrow() {
                Some(p) => format!("{} [{}] - {APP_NAME}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), strings::plain("KPRes.Locked", "Locked")),
                None => APP_NAME.to_string(),
            },
        };
        self.win.set_title(Some(&title));
        let (open, locked) = (self.open.borrow().is_some(), self.locked.borrow().is_some());
        let set = |name: &str, on: bool| {
            if let Some(a) = self.win.lookup_action(name).and_downcast::<gio::SimpleAction>() {
                a.set_enabled(on);
            }
        };
        set("m_menuFileClose", open);
        set("m_menuFileLock", open || locked);
        set("m_menuFileSave", self.dirty());
        for name in ["m_menuFileSaveAsLocal", "m_menuFileChangeMasterKey", "m_menuEntryAdd", "m_menuEntryEdit", "m_menuEntryDuplicate", "m_menuEntryDelete", "m_menuEntryMoveToGroup", "m_menuGroupAdd", "m_menuGroupEdit", "m_menuGroupDelete"] {
            set(name, open);
        }
        for name in ["copy-otp", "m_menuEntryPerformAutoType", "m_menuEntryCopyUserName", "m_menuEntryCopyPassword", "m_menuEntryCopyUrl", "m_menuEntryOpenUrl", "m_menuFindInDatabase"] {
            set(name, open);
        }
        self.quick.set_sensitive(open);
        self.update_switcher();
    }

    fn choose_file(self: &Rc<Self>) {
        let filter_kdbx = gtk::FileFilter::new();
        filter_kdbx.set_name(Some(tr("KeePass databases (*.kdbx)")));
        filter_kdbx.add_pattern("*.kdbx");
        let filter_all = gtk::FileFilter::new();
        filter_all.set_name(Some(&strings::plain("KPRes.AllFiles", "All files")));
        filter_all.add_pattern("*");
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter_kdbx);
        filters.append(&filter_all);
        let dlg = gtk::FileDialog::builder().title(strings::plain("KPRes.OpenDatabaseFile", "Open Database File")).filters(&filters).build();
        let ui = self.clone();
        dlg.open(Some(&self.win), gio::Cancellable::NONE, move |r| {
            if let Some(p) = r.ok().and_then(|f| f.path()) {
                ui.open_file(p);
            }
        });
    }

    /// Show a database that is already open, or ask for the master key of the file, decrypt it in a
    /// worker thread and show it next to the open ones.
    fn open_file(self: &Rc<Self>, path: PathBuf) {
        if !self.switch_to(&path) {
            self.ask_key(path, None);
        }
    }

    /// Label of a database in the lists: the file name, with "for agents" for an agents' database.
    fn db_label(&self, path: &std::path::Path) -> String {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if self.settings.borrow().is_agents(path) {
            format!("{name} ({})", tr("for agents"))
        } else {
            name
        }
    }

    /// The databases the unlock window offers: the remembered files that still exist, and `path`.
    fn choices(&self, path: &std::path::Path) -> Vec<(PathBuf, String)> {
        let mut paths: Vec<PathBuf> = self.settings.borrow().databases.iter().filter(|p| p.exists() || p.as_path() == path).cloned().collect();
        if !paths.iter().any(|p| p == path) {
            paths.insert(0, path.to_path_buf());
        }
        paths.into_iter().map(|p| { let l = self.db_label(&p); (p, l) }).collect()
    }

    fn ask_key(self: &Rc<Self>, path: PathBuf, error: Option<String>) {
        self.ask_on_return.set(false);
        let ui = self.clone();
        let p = path.clone();
        let choices = self.choices(&path);
        let u = self.clone();
        let pick = move |p: Option<PathBuf>| match p {
            Some(p) => u.open_file(p),
            None => u.choose_file(),
        };
        prompt::show(self.win.upcast_ref(), &path, error.as_deref(), &choices, pick, move |input| {
            let Some(input) = input else { return };
            ui.status.set_text(&strings::plain("KPRes.OpeningDatabase2", "Opening database..."));
            let ui2 = ui.clone();
            glib::spawn_future_local(async move {
                let path = p.clone();
                let result = gio::spawn_blocking(move || -> Result<(Database, CompositeKey), kdbx::Error> {
                    let key = make_key(&input)?;
                    let db = Database::open(&std::fs::read(&path)?, &key)?;
                    Ok((db, key))
                })
                .await;
                ui2.status.set_text(&strings::plain("KPRes.Ready", "Ready."));
                match result {
                    Ok(Ok((db, key))) => ui2.show_db(p, db, key),
                    Ok(Err(kdbx::Error::WrongKey)) => ui2.ask_key(p, Some(tr("Wrong master password or key file.").into())),
                    Ok(Err(e)) => ui2.error(&tr("Could not open the database.\n\n{error}").replace("{error}", &error_text(&e))),
                    Err(_) => ui2.error(tr("Internal error while opening the database.")),
                }
            });
        });
    }

    fn new_database(self: &Rc<Self>) {
        let dlg = gtk::FileDialog::builder().title(strings::plain("KPRes.CreateNewDatabase", tr("Create New Database"))).initial_name(tr("Database.kdbx")).build();
        let ui = self.clone();
        dlg.save(Some(&self.win), gio::Cancellable::NONE, move |r| {
            let Some(path) = r.ok().and_then(|f| f.path()) else { return };
            let u = ui.clone();
            keyform::show(ui.win.upcast_ref(), &strings::plain("KPRes.CreateMasterKey", "Create Master Key"), move |input| u.create_database(path.clone(), input));
        });
    }

    /// Asks where to save, then makes the agents' database there.
    fn new_agents_database(self: &Rc<Self>) {
        let dlg = gtk::FileDialog::builder().title(tr("Create agents' database")).initial_name(tr("agents.kdbx")).build();
        let ui = self.clone();
        dlg.save(Some(&self.win), gio::Cancellable::NONE, move |r| {
            if let Some(path) = r.ok().and_then(|f| f.path()) {
                ui.create_agents_database(path);
            }
        });
    }

    /// Writes an empty database for AI agents, opens it and shows its code. Light key derivation: the code is long, so it is quick to open.
    fn create_agents_database(self: &Rc<Self>, path: PathBuf) {
        let made = kdbx::agents::create_agents_database().and_then(|(bytes, code)| {
            kdbx::write_file_safely(&path, &bytes)?;
            let key = CompositeKey::new(Some(&code), None)?;
            Ok((Database::open(&bytes, &key)?, key, code))
        });
        match made {
            Ok((db, key, code)) => {
                self.settings.borrow_mut().remember(&path, true);
                self.show_db(path.clone(), db, key);
                let detail = tr("Code:\n{code}\n\nGive it to the agents' program once:\nkipass-agent setup {file}\n\nThe code is not stored anywhere else: it is also the password of this database.").replace("{code}", &code).replace("{file}", &path.display().to_string());
                let ui = self.clone();
                self.ask(tr("Agents' database created"), &detail, &[tr("Copy code"), tr("Close")], move |i| {
                    if i == 0 {
                        ui.copy_value(code, true);
                    }
                });
            }
            Err(e) => self.error(&tr("Could not create the database.\n\n{error}").replace("{error}", &error_text(&e))),
        }
    }

    /// Write a new empty KDBX 4 database protected by `input`, then show it.
    fn create_database(self: &Rc<Self>, path: PathBuf, input: prompt::KeyInput) {
        let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| tr("Database").into());
        self.status.set_text(tr("Creating database..."));
        let ui = self.clone();
        glib::spawn_future_local(async move {
            let p = path.clone();
            let result = gio::spawn_blocking(move || -> Result<(Database, CompositeKey), kdbx::Error> {
                let key = make_key(&input)?;
                let mut db = Database::new(4, &name);
                // About one second to open on a normal PC; makes guessing the password slow.
                db.set_argon2_cost(64 << 20, 10);
                db.save_to(&key, &p)?;
                Ok((db, key))
            })
            .await;
            ui.status.set_text(&strings::plain("KPRes.Ready", "Ready."));
            match result {
                Ok(Ok((db, key))) => ui.show_db(path, db, key),
                Ok(Err(e)) => ui.error(&tr("Could not create the database.\n\n{error}").replace("{error}", &error_text(&e))),
                Err(_) => ui.error(tr("Internal error while creating the database.")),
            }
        });
    }

    fn change_master_key(self: &Rc<Self>) {
        let ui = self.clone();
        keyform::show(self.win.upcast_ref(), &strings::plain("MainForm.m_menuMain.m_menuFileChangeMasterKey", "Change Master Key").trim_end_matches('.'), move |input| {
            let key = match make_key(&input) {
                Ok(k) => k,
                Err(e) => return ui.error(&error_text(&e)),
            };
            if let Some(o) = ui.open.borrow_mut().as_mut() {
                o.key = key;
                o.db.touch_master_key(glib::real_time() / 1_000_000);
                o.dirty = true;
            }
            ui.update_title();
            ui.status.set_text(tr("The master key has been changed. Save the database to apply the change."));
        });
    }

    fn show_db(self: &Rc<Self>, path: PathBuf, db: Database, key: CompositeKey) {
        if db.root_group().is_none() {
            return self.error(tr("The database has no root group."));
        }
        *self.locked.borrow_mut() = None;
        // The database on screen steps aside; a copy of the same file is replaced.
        if let Some(cur) = self.take_current() {
            if cur.db.path != path {
                self.parked.borrow_mut().push(cur);
            }
        }
        self.parked.borrow_mut().retain(|p| p.db.path != path);
        let disk = disk_state(&path);
        {
            let mut st = self.settings.borrow_mut();
            st.remember(&path, false);
            st.save();
        }
        self.last_input.set(glib::monotonic_time() / 1_000_000);
        *self.open.borrow_mut() = Some(OpenDb { path, db, key, groups: Vec::new(), dirty: false, disk });
        self.refresh(None, None);
        self.update_title();
        // In an idle callback: the main window is insensitive until the one queued by the closed key prompt has run.
        let quick = self.quick.clone();
        glib::idle_add_local_once(move || {
            quick.grab_focus();
        });
        if let Some(title) = self.pending_autotype.borrow_mut().take() {
            // Unlocked for a hotkey auto-type: step aside so the target window gets the focus back.
            self.win.minimize();
            let ui = self.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(500), move || ui.global_autotype(title));
        }
    }

    /// Rebuild the group tree from the database and select a group (and entry) again.
    fn refresh(&self, group: Option<String>, entry: Option<String>) {
        let previous = group.or_else(|| self.selected_group().and_then(|gi| self.open.borrow().as_ref().and_then(|o| o.groups.get(gi)).map(|g| g.uuid.clone())));
        *self.results.borrow_mut() = None;
        self.group_view.selection().unselect_all();
        self.group_store.clear();
        self.entry_store.clear();
        {
            let mut open = self.open.borrow_mut();
            let Some(o) = open.as_mut() else { return };
            let Some(root) = o.db.root_group() else { return };
            o.groups.clear();
            add_group(&self.group_store, None, &root, &o.db, &mut o.groups);
        }
        expand_groups(&self.group_view, &self.group_store, None);
        let gi = self.open.borrow().as_ref().and_then(|o| previous.as_ref().and_then(|u| o.groups.iter().position(|g| &g.uuid == u))).unwrap_or(0) as u32;
        if let Some(it) = find_group_iter(&self.group_store, None, gi) {
            self.group_view.expand_to_path(&self.group_store.path(&it));
            self.group_view.selection().select_iter(&it);
        }
        if let Some(uuid) = entry {
            let open = self.open.borrow();
            if let (Some(o), Some(gi)) = (open.as_ref(), self.selected_group()) {
                if let Some(ei) = o.groups[gi].entries.iter().position(|e| e.uuid == uuid) {
                    if let Some(it) = self.entry_store.iter_nth_child(None, ei as i32) {
                        self.entry_view.selection().select_iter(&it);
                    }
                }
            }
        }
    }

    fn dirty(&self) -> bool {
        self.open.borrow().as_ref().is_some_and(|o| o.dirty)
    }

    /// Unsaved changes in any open database.
    fn any_dirty(&self) -> bool {
        self.dirty() || self.parked.borrow().iter().any(|p| p.db.dirty)
    }

    /// Record an edit made through `change`, then redraw.
    fn edit(self: &Rc<Self>, change: impl FnOnce(&mut Database, i64) -> Result<Option<(Option<String>, Option<String>)>, kdbx::Error>) {
        let now = glib::real_time() / 1_000_000;
        let result = {
            let mut open = self.open.borrow_mut();
            let Some(o) = open.as_mut() else { return };
            change(&mut o.db, now).inspect(|r| o.dirty |= r.is_some())
        };
        match result {
            Ok(Some((group, entry))) => {
                self.refresh(group, entry);
                self.update_title();
            }
            Ok(None) => {} // nothing was changed
            Err(e) => self.error(&error_text(&e)),
        }
    }

    fn selected_group_uuid(&self) -> Option<String> {
        let gi = self.selected_group().or_else(|| self.current_entry().map(|(g, _)| g))?;
        self.open.borrow().as_ref().map(|o| o.groups[gi].uuid.clone())
    }

    fn selected_entry_uuid(&self) -> Option<String> {
        let (gi, ei) = self.current_entry()?;
        self.open.borrow().as_ref().map(|o| o.groups[gi].entries[ei].uuid.clone())
    }

    fn add_entry(self: &Rc<Self>) {
        let Some(group) = self.selected_group_uuid().or_else(|| self.open.borrow().as_ref().and_then(|o| o.groups.first().map(|g| g.uuid.clone()))) else { return };
        let (entry, group_name) = {
            let open = self.open.borrow();
            let Some(o) = open.as_ref() else { return };
            (o.db.new_entry(), o.groups.iter().find(|g| g.uuid == group).map(|g| g.name.clone()).unwrap_or_default())
        };
        let ui = self.clone();
        entryform::show(self.win.upcast_ref(), entryform::Args { title: strings::plain("KPRes.AddEntry", "Add Entry"), entry, group_name, custom_icon: None, history: vec![], files: vec![], inherited_sequence: kdbx::autotype::DEFAULT_SEQUENCE.into(), follow_title: true }, move |mut e, files| {
            let g = group.clone();
            ui.edit(move |db, now| {
                resolve_own_icon(db, &mut e.custom_icon)?;
                let uuid = db.add_entry(&g, &e, now)?;
                if !files.is_empty() {
                    db.set_attachments(&uuid, &files, false, now)?;
                }
                Ok(Some((Some(g), Some(uuid))))
            });
        });
    }

    fn edit_entry(self: &Rc<Self>) {
        let Some((gi, ei)) = self.current_entry() else { return };
        let (entry, group_name, group, custom_icon, history, files, inherited_sequence) = {
            let open = self.open.borrow();
            let Some(o) = open.as_ref() else { return };
            let e = o.groups[gi].entries[ei].clone();
            let ci = e.custom_icon.as_deref().and_then(|u| o.db.custom_icon_png(u)).and_then(icons::from_png);
            let h = o.db.entry_history(&e.uuid);
            let mut probe = e.clone();
            probe.autotype_enabled = true;
            probe.autotype_sequence.clear();
            let inherited = o.db.autotype_sequence(&probe).unwrap_or_else(|_| kdbx::autotype::DEFAULT_SEQUENCE.into());
            let files = e.attachments.iter().map(|n| (n.clone(), o.db.attachment(&e.uuid, n).unwrap_or_default())).collect();
            (e, o.groups[gi].name.clone(), o.groups[gi].uuid.clone(), ci, h, files, inherited)
        };
        let ui = self.clone();
        entryform::show(self.win.upcast_ref(), entryform::Args { title: strings::plain("KPRes.EditEntry", tr("Edit Entry")), entry, group_name, custom_icon, history, files, inherited_sequence, follow_title: false }, move |mut e, files| {
            let g = group.clone();
            ui.edit(move |db, now| {
                resolve_own_icon(db, &mut e.custom_icon)?;
                let changed = db.update_entry(&e, now)?;
                // One history version per edit: only snapshot here when the fields did not change.
                let files_changed = db.set_attachments(&e.uuid, &files, !changed, now)?;
                if !changed && !files_changed {
                    return Ok(None);
                }
                Ok(Some((Some(g), Some(e.uuid.clone()))))
            });
        });
    }

    fn duplicate_entry(self: &Rc<Self>) {
        let (Some(uuid), Some(group)) = (self.selected_entry_uuid(), self.selected_group_uuid()) else { return };
        let suffix = format!(" - {}", strings::plain("KPRes.CopyOfItem", "Copy"));
        self.edit(move |db, now| {
            let new = db.duplicate_entry(&uuid, now, &suffix)?;
            Ok(Some((Some(group), Some(new))))
        });
    }

    fn delete_entry(self: &Rc<Self>) {
        let Some(uuid) = self.selected_entry_uuid() else { return };
        let Some(group) = self.selected_group_uuid() else { return };
        let ui = self.clone();
        self.ask(tr("Delete the selected entry?"), tr("If the recycle bin is enabled in the database, the entry moves there. Entries in the recycle bin are deleted permanently."), &[tr("Delete"), tr("Cancel")], move |i| {
            if i == 0 {
                ui.edit(move |db, now| {
                    db.delete_entry(&uuid, now, &strings::plain("KPRes.RecycleBin", "Recycle Bin"))?;
                    Ok(Some((Some(group), None)))
                });
            }
        });
    }

    fn move_entry_to_group(self: &Rc<Self>) {
        let Some(uuid) = self.selected_entry_uuid() else { return };
        let ui = self.clone();
        grouppick::show(self.win.upcast_ref(), &self.group_store, move |gi| ui.move_to(false, uuid.clone(), gi));
    }

    /// Move an entry (or a group) into the group with list index `gi`.
    fn move_to(self: &Rc<Self>, is_group: bool, uuid: String, gi: u32) {
        let Some(target) = self.open.borrow().as_ref().and_then(|o| o.groups.get(gi as usize)).map(|g| g.uuid.clone()) else { return };
        self.edit(move |db, now| {
            if is_group {
                db.move_group(&uuid, &target, now)?;
                Ok(Some((Some(uuid), None)))
            } else {
                db.move_entry(&uuid, &target, now)?;
                Ok(Some((Some(target), Some(uuid))))
            }
        });
    }

    /// Drag entries or groups with the mouse onto a group, as in KeePass.
    fn connect_drag_and_drop(self: &Rc<Self>) {
        for (view, is_group) in [(self.entry_view.clone(), false), (self.group_view.clone(), true)] {
            let src = gtk::DragSource::new();
            src.set_actions(gtk::gdk::DragAction::MOVE);
            let ui = Rc::downgrade(self);
            let v = view.clone();
            src.connect_prepare(move |_, x, y| {
                let ui = ui.upgrade()?;
                let (bx, by) = v.convert_widget_to_bin_window_coords(x as i32, y as i32);
                let (Some(path), ..) = v.path_at_pos(bx, by)? else { return None };
                let open = ui.open.borrow();
                let o = open.as_ref()?;
                let uuid = if is_group {
                    let it = ui.group_store.iter(&path)?;
                    o.groups.get(ui.group_store.get::<u32>(&it, G_ID as i32) as usize)?.uuid.clone()
                } else {
                    let it = ui.entry_store.iter(&path)?;
                    let (gi, ei) = (ui.entry_store.get::<u32>(&it, 8) as usize, ui.entry_store.get::<u32>(&it, 6) as usize);
                    o.groups.get(gi)?.entries.get(ei)?.uuid.clone()
                };
                let kind = if is_group { "group" } else { "entry" };
                Some(gtk::gdk::ContentProvider::for_value(&format!("kipass:{kind}:{uuid}").to_value()))
            });
            view.add_controller(src);
        }
        let drop = gtk::DropTarget::new(String::static_type(), gtk::gdk::DragAction::MOVE);
        let ui = Rc::downgrade(self);
        drop.connect_drop(move |_, value, x, y| {
            let Some(ui) = ui.upgrade() else { return false };
            let Ok(text) = value.get::<String>() else { return false };
            // Only our own drags; text dropped from other programs is ignored.
            let Some((kind, uuid)) = text.strip_prefix("kipass:").and_then(|t| t.split_once(':')) else { return false };
            let (bx, by) = ui.group_view.convert_widget_to_bin_window_coords(x as i32, y as i32);
            let Some((Some(path), ..)) = ui.group_view.path_at_pos(bx, by) else { return false };
            let Some(it) = ui.group_store.iter(&path) else { return false };
            let gi = ui.group_store.get::<u32>(&it, G_ID as i32);
            ui.move_to(kind == "group", uuid.to_string(), gi);
            true
        });
        self.group_view.add_controller(drop);
    }

    fn add_group(self: &Rc<Self>) {
        let Some(parent) = self.selected_group_uuid() else { return };
        let ui = self.clone();
        let data = groupform::GroupData { name: String::new(), notes: String::new(), icon_id: 48, own: None };
        groupform::show(self.win.upcast_ref(), &strings::plain("KPRes.AddGroup", "Add Group"), data, true, move |g| {
            let parent = parent.clone();
            ui.edit(move |db, now| {
                let u = db.add_group(&parent, &g.name, g.icon_id, &g.notes, now)?;
                if let Some(n) = g.own {
                    let mut c = Some(format!("kipass:{n}"));
                    resolve_own_icon(db, &mut c)?;
                    db.update_group(&u, &g.name, g.icon_id, c.as_deref(), &g.notes, now)?;
                }
                Ok(Some((Some(u), None)))
            });
        });
    }

    fn edit_group(self: &Rc<Self>) {
        let Some(gi) = self.selected_group() else { return };
        let g = match self.open.borrow().as_ref() {
            Some(o) => o.groups[gi].clone(),
            None => return,
        };
        let ui = self.clone();
        let uuid = g.uuid.clone();
        let custom = g.custom_icon.clone();
        let data = groupform::GroupData { name: g.name, notes: g.notes, icon_id: g.icon_id, own: None };
        groupform::show(self.win.upcast_ref(), &strings::plain("KPRes.EditGroup", "Edit Group"), data, false, move |d| {
            let (uuid, custom) = (uuid.clone(), custom.clone());
            ui.edit(move |db, now| {
                // keep a custom icon unless a standard one was picked
                let mut keep = if d.icon_id == g.icon_id { custom.clone() } else { None };
                if let Some(n) = d.own {
                    keep = Some(format!("kipass:{n}"));
                    resolve_own_icon(db, &mut keep)?;
                }
                db.update_group(&uuid, &d.name, d.icon_id, keep.as_deref(), &d.notes, now)?;
                Ok(Some((Some(uuid.clone()), None)))
            });
        });
    }

    fn delete_group(self: &Rc<Self>) {
        let Some(uuid) = self.selected_group_uuid() else { return };
        let ui = self.clone();
        self.ask(tr("Delete the selected group with everything in it?"), tr("If the recycle bin is enabled in the database, the group moves there."), &[tr("Delete"), tr("Cancel")], move |i| {
            if i == 0 {
                ui.edit(move |db, now| {
                    db.delete_group(&uuid, now, &strings::plain("KPRes.RecycleBin", "Recycle Bin"))?;
                    Ok(Some((None, None)))
                });
            }
        });
    }

    /// A question with buttons; `answer` gets the index of the pressed button (the last one counts as Cancel).
    fn ask(&self, message: &str, detail: &str, buttons: &[&str], answer: impl FnOnce(usize) + 'static) {
        let dlg = gtk::AlertDialog::builder().message(message).detail(detail).buttons(buttons).cancel_button(buttons.len() as i32 - 1).default_button(0).modal(true).build();
        dlg.choose(Some(&self.win), gio::Cancellable::NONE, move |r| answer(r.map_or(usize::MAX, |i| i as usize)));
    }

    /// Run `then` once unsaved changes are saved or given up; do nothing if the user cancels.
    fn confirm_discard(self: &Rc<Self>, then: impl FnOnce() + 'static) {
        if !self.dirty() {
            return then();
        }
        let ui = self.clone();
        self.ask(&strings::plain("KPRes.FileSaveQ", "Save the database?"), &strings::plain("KPRes.FileSaveQClosing", "The database has unsaved changes."), &[tr("Save"), tr("Don't Save"), tr("Cancel")], move |i| match i {
            0 => ui.save(Some(Box::new(then))),
            1 => then(),
            _ => {}
        });
    }

    fn save(self: &Rc<Self>, then: Option<Box<dyn FnOnce()>>) {
        let (path, disk) = match self.open.borrow().as_ref() {
            Some(o) => (o.path.clone(), o.disk),
            None => return,
        };
        // The file may sit in a synchronised folder: do not overwrite changes made elsewhere unnoticed.
        if disk.is_some() && disk_state(&path) != disk {
            let ui = self.clone();
            self.ask(tr("The file on disk was changed after it was opened."), tr("It may have been updated by synchronization or another program. If you save now, those changes will be lost (the old version stays next to it in a .bak file)."), &[tr("Overwrite"), tr("Cancel")], move |i| {
                if i == 0 {
                    ui.save_now(path, then);
                }
            });
        } else {
            self.save_now(path, then);
        }
    }

    fn save_now(self: &Rc<Self>, path: PathBuf, then: Option<Box<dyn FnOnce()>>) {
        let (db, key) = match self.open.borrow().as_ref() {
            Some(o) => (o.db.clone(), o.key.clone()),
            None => return,
        };
        self.status.set_text(tr("Saving..."));
        let ui = self.clone();
        glib::spawn_future_local(async move {
            let p = path.clone();
            let result = gio::spawn_blocking(move || db.save_to(&key, &p)).await;
            ui.status.set_text(&strings::plain("KPRes.Ready", "Ready."));
            match result {
                Ok(Ok(())) => {
                    if let Some(o) = ui.open.borrow_mut().as_mut() {
                        o.dirty = false;
                        o.path = path.clone();
                        o.disk = disk_state(&path);
                    }
                    ui.update_title();
                    if let Some(f) = then {
                        f();
                    }
                }
                Ok(Err(e)) => ui.error(&tr("Could not save the database. The file was not changed.\n\n{error}").replace("{error}", &error_text(&e))),
                Err(_) => ui.error(tr("Internal error while saving.")),
            }
        });
    }

    fn save_as(self: &Rc<Self>) {
        let dlg = gtk::FileDialog::builder().title(strings::plain("MainForm.m_menuMain.m_menuFileSaveAsLocal", "Save As").trim_end_matches('.')).initial_name("database.kdbx").build();
        let ui = self.clone();
        dlg.save(Some(&self.win), gio::Cancellable::NONE, move |r| {
            if let Some(p) = r.ok().and_then(|f| f.path()) {
                ui.save_now(p, None);
            }
        });
    }

    /// Empty the lists and the details.
    fn clear_view(&self) {
        self.group_view.selection().unselect_all();
        self.group_store.clear();
        self.entry_store.clear();
        self.details.set_text("");
        *self.results.borrow_mut() = None;
        self.quick.set_text("");
        self.selected.set_text(tr("0 entries"));
    }

    /// Drop the database on screen.
    fn close_db(&self) {
        *self.open.borrow_mut() = None;
        self.clear_view();
        self.clear_clipboard();
        self.update_title();
    }

    /// Close the database on screen and show another open one, if there is one.
    fn close_current(self: &Rc<Self>) {
        self.close_db();
        let next = self.parked.borrow_mut().pop();
        if let Some(p) = next {
            self.install(p);
        }
    }

    /// Take the database off the screen, keeping what was selected.
    fn take_current(&self) -> Option<Parked> {
        let (group, entry, query) = (self.selected_group_uuid(), self.selected_entry_uuid(), self.quick.text().to_string());
        let db = self.open.borrow_mut().take()?;
        self.clear_view();
        Some(Parked { db, group, entry, query })
    }

    /// Put a parked database on screen as it was left.
    fn install(&self, p: Parked) {
        *self.open.borrow_mut() = Some(p.db);
        self.refresh(p.group, p.entry);
        if !p.query.is_empty() {
            self.quick.set_text(&p.query);
        }
        self.update_title();
    }

    /// Show the open database `path`; false if it is not open. Changes are kept in each database, so nothing is saved here.
    fn switch_to(self: &Rc<Self>, path: &std::path::Path) -> bool {
        if self.open.borrow().as_ref().is_some_and(|o| o.path == path) {
            return true;
        }
        let Some(pos) = self.parked.borrow().iter().position(|p| p.db.path == path) else { return false };
        let target = self.parked.borrow_mut().remove(pos);
        if let Some(cur) = self.take_current() {
            self.parked.borrow_mut().push(cur);
        }
        self.install(target);
        true
    }

    /// Close every open database, asking about unsaved changes of each one; then run `then`.
    fn drop_all(self: &Rc<Self>, then: impl FnOnce() + 'static) {
        let ui = self.clone();
        self.confirm_discard(move || {
            ui.close_db();
            let next = ui.parked.borrow_mut().pop();
            match next {
                Some(p) => {
                    ui.install(p);
                    ui.drop_all(then);
                }
                None => then(),
            }
        });
    }

    /// The button in the tool bar that lists the open databases and offers another one.
    fn update_switcher(&self) {
        let Some(ui) = self.me.borrow().upgrade() else { return };
        let mut dbs: Vec<(PathBuf, bool, bool)> = self.parked.borrow().iter().map(|p| (p.db.path.clone(), p.db.dirty, false)).collect();
        if let Some(o) = self.open.borrow().as_ref() {
            dbs.push((o.path.clone(), o.dirty, true));
        }
        self.switcher.set_visible(!dbs.is_empty());
        dbs.sort_by(|a, b| a.0.file_name().cmp(&b.0.file_name()).then(a.0.cmp(&b.0)));
        let chip = |path: &std::path::Path, dirty: bool| {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            row.append(&gtk::Label::new(Some(&format!("{}{name}", if dirty { "* " } else { "" }))));
            if self.settings.borrow().is_agents(path) {
                let tag = gtk::Label::new(Some(tr("for agents")));
                tag.add_css_class("dim-label");
                tag.add_css_class("caption");
                row.append(&tag);
            }
            row
        };
        if let Some((path, dirty, _)) = dbs.iter().find(|d| d.2) {
            let row = chip(path, *dirty);
            row.append(&gtk::Image::from_icon_name("pan-down-symbolic"));
            self.switcher.set_child(Some(&row));
        }
        let pop = gtk::Popover::new();
        let list = gtk::Box::new(gtk::Orientation::Vertical, 2);
        for (path, dirty, current) in dbs {
            let b = gtk::Button::new();
            b.add_css_class("flat");
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let mark = gtk::Image::from_icon_name("object-select-symbolic");
            mark.set_opacity(if current { 1.0 } else { 0.0 });
            row.append(&mark);
            row.append(&chip(&path, dirty));
            b.set_child(Some(&row));
            let (ui, pop) = (Rc::downgrade(&ui), pop.clone());
            b.connect_clicked(move |_| {
                pop.popdown();
                let (ui, path) = (ui.clone(), path.clone());
                // After the popup is gone: switching rebuilds it.
                glib::idle_add_local_once(move || {
                    if let Some(ui) = ui.upgrade() {
                        ui.switch_to(&path);
                    }
                });
            });
            list.append(&b);
        }
        list.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let other = gtk::Button::with_label(tr("Open another database..."));
        other.add_css_class("flat");
        {
            let (ui, pop) = (Rc::downgrade(&ui), pop.clone());
            other.connect_clicked(move |_| {
                pop.popdown();
                let ui = ui.clone();
                glib::idle_add_local_once(move || {
                    let Some(ui) = ui.upgrade() else { return };
                    // The unlock window offers the remembered databases; a file is chosen when all of them are open.
                    let open: Vec<PathBuf> = ui.parked.borrow().iter().map(|p| p.db.path.clone()).chain(ui.open.borrow().as_ref().map(|o| o.path.clone())).collect();
                    let next = ui.settings.borrow().databases.iter().find(|p| p.exists() && !open.contains(p)).cloned();
                    match next {
                        Some(p) => ui.ask_key(p, None),
                        None => ui.choose_file(),
                    }
                });
            });
        }
        list.append(&other);
        pop.set_child(Some(&list));
        self.switcher.set_popover(Some(&pop));
    }

    fn selected_group(&self) -> Option<usize> {
        let (model, iter) = self.group_view.selection().selected()?;
        Some(model.get::<u32>(&iter, G_ID as i32) as usize)
    }

    /// (group, entry) pairs for the list: search results, or the entries of the selected group.
    fn visible(&self) -> Vec<(usize, usize)> {
        if let Some(r) = &*self.results.borrow() {
            return r.clone();
        }
        match (&*self.open.borrow(), self.selected_group()) {
            (Some(o), Some(gi)) => (0..o.groups[gi].entries.len()).map(|ei| (gi, ei)).collect(),
            _ => vec![],
        }
    }

    fn current_entry(&self) -> Option<(usize, usize)> {
        let (rows, _) = self.entry_view.selection().selected_rows();
        let [path] = rows.as_slice() else { return None };
        let it = self.entry_store.iter(path)?;
        Some((self.entry_store.get::<u32>(&it, 8) as usize, self.entry_store.get::<u32>(&it, 6) as usize))
    }

    /// List row that shows entry (group, entry).
    fn row_of(&self, (gi, ei): (usize, usize)) -> Option<gtk::TreeIter> {
        let mut it = self.entry_store.iter_first()?;
        loop {
            if self.entry_store.get::<u32>(&it, 8) as usize == gi && self.entry_store.get::<u32>(&it, 6) as usize == ei {
                return Some(it);
            }
            if !self.entry_store.iter_next(&mut it) {
                return None;
            }
        }
    }

    /// Right-click menus of the entry list and the group tree, as in KeePass.
    fn connect_context_menus(self: &Rc<Self>) {
        let item = |m: &gio::Menu, name: &str| m.append_item(&menu_item(&menu_text(name, true), name));
        let entry_menu = gio::Menu::new();
        let s1 = gio::Menu::new();
        item(&s1, "m_menuEntryCopyUserName");
        item(&s1, "m_menuEntryCopyPassword");
        // The menu bar shows these two inside a "URL" submenu; here they need the word in the label.
        s1.append_item(&menu_item(tr("Copy One-Time Password"), "copy-otp"));
        s1.append_item(&menu_item(tr("Open _URL"), "m_menuEntryOpenUrl"));
        s1.append_item(&menu_item(tr("Copy URL"), "m_menuEntryCopyUrl"));
        s1.append_item(&menu_item(&menu_text("m_menuEntryPerformAutoType", true), "m_menuEntryPerformAutoType"));
        s1.append(Some(tr("Show or hide passwords")), Some("win.toggle-passwords"));
        let s2 = gio::Menu::new();
        for n in ["m_menuEntryAdd", "m_menuEntryEdit", "m_menuEntryDuplicate", "m_menuEntryDelete", "m_menuEntryMoveToGroup"] {
            item(&s2, n);
        }
        entry_menu.append_section(None, &s1);
        entry_menu.append_section(None, &s2);
        let group_menu = gio::Menu::new();
        for n in ["m_menuGroupAdd", "m_menuGroupEdit", "m_menuGroupDelete"] {
            item(&group_menu, n);
        }
        for (view, model) in [(self.entry_view.clone(), entry_menu), (self.group_view.clone(), group_menu)] {
            let pop = gtk::PopoverMenu::from_model(Some(&model));
            // A TreeView keeps its own child list, so the menu hangs on the scrolled window around it.
            let host = view.parent().expect("list sits in a scrolled window");
            pop.set_parent(&host);
            pop.set_has_arrow(false);
            pop.set_halign(gtk::Align::Start);
            let click = gtk::GestureClick::builder().button(3).build();
            let v = view.clone();
            click.connect_pressed(move |_, _, x, y| {
                // Select the row under the pointer first, like KeePass does.
                let (bx, by) = v.convert_widget_to_bin_window_coords(x as i32, y as i32);
                if let Some((Some(path), ..)) = v.path_at_pos(bx, by) {
                    if !v.selection().path_is_selected(&path) {
                        v.selection().unselect_all();
                        v.selection().select_path(&path);
                    }
                }
                let p = v.compute_point(&host, &gtk::graphene::Point::new(x as f32, y as f32)).unwrap_or_else(|| gtk::graphene::Point::new(x as f32, y as f32));
                pop.set_pointing_to(Some(&gtk::gdk::Rectangle::new(p.x() as i32, p.y() as i32, 1, 1)));
                pop.popup();
            });
            view.add_controller(click);
        }
    }

    fn fill_entries(&self) {
        self.entry_store.clear();
        let rows = self.visible();
        let open = self.open.borrow();
        let Some(o) = open.as_ref() else { return };
        let now = glib::real_time() / 1_000_000;
        for &(gi, ei) in &rows {
            let e = &o.groups[gi].entries[ei];
            let icon = entry_icon(&o.db, e);
            let expired = e.expires && e.expiry.is_some_and(|t| t < now);
            let notes = e.field("Notes").lines().next().unwrap_or("").to_string();
            self.entry_store.insert_with_values(
                None,
                &[
                    (0, &icon),
                    (1, &e.field("Title")),
                    (2, &e.field("UserName")),
                    (3, &if self.show_passwords.get() { e.field("Password").to_string() } else { "********".into() }),
                    (4, &e.field("URL")),
                    (5, &notes),
                    (6, &(ei as u32)),
                    (7, &expired),
                    (8, &(gi as u32)),
                ],
            );
        }
        self.selected.set_text(&count_text(0, rows.len()));
        self.details.set_text("");
    }

    fn show_details(&self) {
        self.selected.set_text(&count_text(self.entry_view.selection().count_selected_rows() as usize, self.entry_store.iter_n_children(None) as usize));
        self.details.set_text("");
        let open = self.open.borrow();
        let (Some(o), Some((gi, ei))) = (open.as_ref(), self.current_entry()) else { return };
        let e = &o.groups[gi].entries[ei];

        let mut lines: Vec<(String, String)> = vec![(strings::plain("KPRes.Group", "Group"), o.groups[gi].name.clone())];
        for (key, fallback) in E_COLS.iter().take(4) {
            let v = if *key == "Password" && !self.show_passwords.get() { "********".to_string() } else { e.field(key).to_string() };
            lines.push((strings::plain(&format!("KPRes.{key}"), fallback), v));
        }
        for f in e.fields.iter().filter(|f| !["Title", "UserName", "Password", "URL", "Notes"].contains(&f.key.as_str())) {
            lines.push((f.key.clone(), if f.protected && !self.show_passwords.get() { "********".into() } else { f.value.clone() }));
        }
        if !e.tags.is_empty() {
            lines.push((strings::plain("KPRes.Tags", "Tags"), e.tags.join(", ")));
        }
        if !e.attachments.is_empty() {
            lines.push((strings::plain("KPRes.Attachments", "Attachments"), e.attachments.join(", ")));
        }
        lines.push((strings::plain("KPRes.CreationTime", "Created"), fmt_time(e.created)));
        lines.push((strings::plain("KPRes.LastModificationTime", "Modified"), fmt_time(e.modified)));
        lines.push((strings::plain("KPRes.ExpiryTime", "Expires"), if e.expires { fmt_time(e.expiry) } else { tr("Never").into() }));
        lines.push((strings::plain("KPRes.Notes", "Notes"), e.field("Notes").to_string()));
        for (k, v) in lines {
            let mut end = self.details.end_iter();
            self.details.insert_with_tags_by_name(&mut end, &format!("{k}: "), &["bold"]);
            let mut end = self.details.end_iter();
            self.details.insert(&mut end, &format!("{v}\n"));
        }
        let _ = &self.details_box;
    }

    fn entry_field(&self, key: &str) -> Option<String> {
        let open = self.open.borrow();
        let (gi, ei) = self.current_entry()?;
        Some(open.as_ref()?.groups[gi].entries[ei].field(key).to_string())
    }

    /// Type the selected entry into the window that was active before KiPass (KeePass Ctrl+V).
    fn perform_autotype(self: &Rc<Self>) {
        let Some((gi, ei)) = self.current_entry() else { return };
        let entry = match self.open.borrow().as_ref() {
            Some(o) => o.groups[gi].entries[ei].clone(),
            None => return,
        };
        let seq = self.open.borrow().as_ref().map(|o| o.db.autotype_sequence(&entry));
        match seq {
            Some(Ok(seq)) => self.type_entry(&entry, &seq, true),
            Some(Err(m)) => autotype::report(self.win.upcast_ref(), &strings::tr_msg(&m)),
            None => {}
        }
    }

    /// The global hotkey: type the entry that fits the active window. While the database is
    /// locked or closed, ask for the master key first and type afterwards.
    fn global_autotype(self: &Rc<Self>, title: Option<String>) {
        if self.open.borrow().is_none() {
            *self.pending_autotype.borrow_mut() = Some(title);
            self.win.present();
            let main: &gtk::Window = self.win.upcast_ref();
            let prompt = gtk::Window::list_toplevels().into_iter().filter_map(|w| w.downcast::<gtk::Window>().ok()).find(|w| w != main && w.is_visible());
            if let Some(p) = prompt {
                return p.present(); // the master key window is already open
            }
            let locked = self.locked.borrow().clone();
            let last = self.settings.borrow().last_file.clone().filter(|p| p.exists());
            match locked.or(last) {
                Some(path) => self.ask_key(path, None),
                None => self.status.set_text(tr("Open a database: auto-type will run after that.")),
            }
            return;
        }
        let (matches, all) = {
            let open = self.open.borrow();
            let db = &open.as_ref().expect("checked above").db;
            let m = db.autotype_matches(title.as_deref());
            let all = if title.is_some() && m.len() != 1 { db.autotype_matches(None) } else { vec![] };
            (m, all)
        };
        if title.is_some() && matches.len() == 1 {
            return self.type_entry(&matches[0].0, &matches[0].1, false);
        }
        // Several or no matches, or the window title is unknown: let the user choose.
        let items = if matches.len() > 1 { matches } else if title.is_some() { all } else { matches };
        let entries: Vec<_> = items.iter().map(|(e, _)| e.clone()).collect();
        let ui = self.clone();
        autopick::show(title.as_deref(), &entries, move |i| {
            let ui = ui.clone();
            let (e, seq) = items[i].clone();
            // Let GNOME give the focus back to the target window first.
            glib::timeout_add_local_once(std::time::Duration::from_millis(300), move || ui.type_entry(&e, &seq, false));
        });
    }

    /// Type `entry` with `seq` into the focused window. With `minimize`, KiPass first gets
    /// out of the way (Ctrl+V in KiPass); otherwise the target window already has the focus.
    fn type_entry(self: &Rc<Self>, entry: &kdbx::Entry, seq: &str, minimize: bool) {
        let now = glib::real_time() / 1_000_000;
        let actions = match kdbx::autotype::compile(seq, entry, now) {
            Ok(a) => a,
            Err(m) => return autotype::report(self.win.upcast_ref(), &strings::tr_msg(&m)),
        };
        let bad = autotype::untypeable(&WidgetExt::display(&self.win), &actions);
        if !bad.is_empty() {
            let list: String = bad.iter().map(|c| format!("«{c}» ")).collect();
            return autotype::report(
                self.win.upcast_ref(),
                &tr("The current keyboard layout has no keys for: {list}\nGNOME can only press keys of the active layout. Switch the layout (for example, to English) and try again.").replace("{list}", &list),
            );
        }
        let ui = self.clone();
        glib::spawn_future_local(async move {
            let win: gtk::Window = ui.win.clone().upcast();
            let typer = match ui.typer.borrow().clone() {
                Some(t) => Ok(t),
                None => autotype::Typer::connect().await,
            };
            let typer = match typer {
                Ok(t) => t,
                Err(e) => return autotype::report(&win, &tr("No connection to the system portal: {e}").replace("{e}", &e.to_string())),
            };
            *ui.typer.borrow_mut() = Some(typer.clone());
            let token = ui.settings.borrow().autotype_token.clone();
            match typer.ensure_session(token).await {
                Ok(Some(t)) => {
                    let mut st = ui.settings.borrow_mut();
                    st.autotype_token = Some(t);
                    st.save();
                }
                Ok(None) => {}
                Err(e) => return autotype::report(&win, &e),
            }
            if minimize {
                // Give the focus back to the previous window, then type there.
                win.minimize();
            }
            // Also time to let go of the hotkey: held Ctrl or Alt would turn letters into shortcuts.
            glib::timeout_future(std::time::Duration::from_millis(if minimize { 500 } else { 700 })).await;
            if let Err(e) = typer.type_actions(&actions).await {
                typer.reset();
                autotype::report(&win, &tr("Typing was interrupted: {e}").replace("{e}", &e.to_string()));
            }
        });
    }

    /// Copy the current one-time password of the selected entry.
    fn copy_otp(self: &Rc<Self>) {
        let totp = {
            let open = self.open.borrow();
            let Some((gi, ei)) = self.current_entry() else { return };
            open.as_ref().and_then(|o| kdbx::otp::Totp::from_entry(&o.groups[gi].entries[ei]))
        };
        let Some(t) = totp else {
            return self.status.set_text(tr("This entry has no one-time password (Edit Entry → Advanced)."));
        };
        let now = glib::real_time() / 1_000_000;
        if self.copy_value(t.code(now), true) {
            self.status.set_text(&tr("One-time password copied. It is valid for {seconds} more s.").replace("{seconds}", &t.seconds_left(now).to_string()));
        }
    }

    /// Copy a field of the selected entry; the clipboard is cleared again after a while.
    fn copy_field(self: &Rc<Self>, key: &str, secret: bool) {
        if let Some(value) = self.entry_field(key) {
            self.copy_value(value, secret);
        }
    }

    fn copy_value(self: &Rc<Self>, value: String, secret: bool) -> bool {
        let clipboard = self.win.clipboard();
        let text = gtk::glib::Value::from(&value);
        let provider = if secret {
            // Tell clipboard managers not to keep a copy of a password.
            gtk::gdk::ContentProvider::new_union(&[gtk::gdk::ContentProvider::for_value(&text), gtk::gdk::ContentProvider::for_bytes("x-kde-passwordManagerHint", &glib::Bytes::from_static(b"secret"))])
        } else {
            gtk::gdk::ContentProvider::for_value(&text)
        };
        if clipboard.set_content(Some(&provider)).is_err() {
            return false;
        }
        let n = self.clip_gen.get() + 1;
        self.clip_gen.set(n);
        let clear_after = self.settings.borrow().clip_secs;
        self.status.set_text(&tr("{message} The clipboard will be cleared in {seconds} s.").replace("{message}", &strings::plain("KPRes.ClipboardDataCopied", "Data copied to the clipboard.")).replace("{seconds}", &clear_after.to_string()));
        let ui = Rc::downgrade(self);
        glib::timeout_add_seconds_local_once(clear_after, move || {
            if let Some(ui) = ui.upgrade() {
                if ui.clip_gen.get() == n {
                    ui.clear_clipboard();
                    ui.status.set_text(&strings::plain("KPRes.Ready", "Ready."));
                }
            }
        });
        true
    }

    /// Empty the clipboard if it still holds something we put there.
    fn clear_clipboard(&self) {
        self.clip_gen.set(self.clip_gen.get() + 1);
        let clipboard = self.win.clipboard();
        if clipboard.is_local() {
            let _ = clipboard.set_content(None::<&gtk::gdk::ContentProvider>);
        }
    }

    fn open_url(&self) {
        let Some(url) = self.entry_field("URL").filter(|u| !u.trim().is_empty()) else { return };
        let url = url.trim();
        let url = if url.contains("://") || url.starts_with("mailto:") { url.to_string() } else { format!("http://{url}") };
        gtk::UriLauncher::new(&url).launch(Some(&self.win), gio::Cancellable::NONE, |_| {});
    }

    /// Lock or unlock. Without `ask_now` (the idle timer) the key prompt waits until the
    /// user returns to the window, so it never pops up over other programs.
    fn toggle_lock(self: &Rc<Self>, ask_now: bool) {
        let locked = self.locked.borrow().clone();
        if let Some(path) = locked {
            self.ask_key(path, None);
            return;
        }
        // Bound first: an `if let` would hold the borrow while close_db() needs it mutably.
        let open_path = self.open.borrow().as_ref().map(|o| o.path.clone());
        if let Some(path) = open_path {
            // Every open database is locked: unsaved changes are saved or given up first, then the decrypted data is dropped.
            self.close_dialogs();
            let ui = self.clone();
            self.drop_all(move || {
                *ui.locked.borrow_mut() = Some(path.clone());
                ui.status.set_text(&strings::plain("KPRes.Locked", "Locked"));
                ui.update_title();
                if ask_now || ui.win.is_active() {
                    ui.ask_key(path, None);
                } else {
                    ui.ask_on_return.set(true);
                }
            });
        }
    }

    /// Close every window that belongs to the main one, as if cancelled, so none stays over the lock.
    fn close_dialogs(&self) {
        let main: gtk::Window = self.win.clone().upcast();
        let owned = |w: &gtk::Window| std::iter::successors(w.transient_for(), |p| p.transient_for()).any(|p| p == main);
        let tops = gtk::Window::toplevels();
        let dialogs: Vec<gtk::Window> = (0..tops.n_items()).filter_map(|i| tops.item(i).and_downcast::<gtk::Window>()).filter(|w| owned(w)).collect();
        for w in dialogs.into_iter().rev() {
            w.close();
        }
    }

    /// On Wayland a click can still reach the main window under one of its modal dialogs. A menu
    /// opened there is refused by the compositor but keeps the input grab, and KiPass freezes.
    /// So the main window is insensitive while such a dialog exists.
    fn block_under_dialogs(&self) {
        let main = self.win.downgrade();
        gtk::Window::toplevels().connect_items_changed(move |_, _, _, _| {
            let main = main.clone();
            // A new window gets its modal and parent properties after it is added to the list.
            glib::idle_add_local_once(move || {
                let Some(main) = main.upgrade() else { return };
                let main_win: gtk::Window = main.clone().upcast();
                let tops = gtk::Window::toplevels();
                let blocked = (0..tops.n_items()).filter_map(|i| tops.item(i).and_downcast::<gtk::Window>()).any(|w| w != main_win && w.is_modal() && w.transient_for().as_ref() == Some(&main_win));
                if let Some(c) = main.child() {
                    c.set_sensitive(!blocked);
                }
            });
        });
    }

    /// Lock the workspace after the configured time without input, as KeePass does.
    fn watch_idle(self: &Rc<Self>) {
        let ui = Rc::downgrade(self);
        self.win.connect_is_active_notify(move |w| {
            let Some(ui) = ui.upgrade() else { return };
            let locked = ui.locked.borrow().clone();
            if let (true, Some(path)) = (w.is_active() && ui.ask_on_return.get(), locked) {
                ui.ask_key(path, None);
            }
        });
        let touch = {
            let ui = Rc::downgrade(self);
            move || {
                if let Some(ui) = ui.upgrade() {
                    ui.last_input.set(glib::monotonic_time() / 1_000_000);
                }
            }
        };
        let key = gtk::EventControllerKey::new();
        key.set_propagation_phase(gtk::PropagationPhase::Capture);
        let t = touch.clone();
        key.connect_key_pressed(move |_, _, _, _| {
            t();
            glib::Propagation::Proceed
        });
        self.win.add_controller(key);
        let click = gtk::GestureClick::new();
        click.set_button(0);
        click.set_propagation_phase(gtk::PropagationPhase::Capture);
        let t = touch.clone();
        click.connect_pressed(move |_, _, _, _| t());
        self.win.add_controller(click);
        let motion = gtk::EventControllerMotion::new();
        motion.connect_motion(move |_, _, _| touch());
        self.win.add_controller(motion);

        let ui = Rc::downgrade(self);
        glib::timeout_add_seconds_local(5, move || {
            let Some(ui) = ui.upgrade() else { return glib::ControlFlow::Break };
            let limit = ui.settings.borrow().lock_secs as i64;
            let idle = glib::monotonic_time() / 1_000_000 - ui.last_input.get();
            if limit == 0 || idle < limit || ui.open.borrow().is_none() {
                return glib::ControlFlow::Continue;
            }
            // Not while a dialog is open (an entry being edited), as in KeePass.
            let main: &gtk::Window = ui.win.upcast_ref();
            if gtk::Window::list_toplevels().iter().filter_map(|w| w.downcast_ref::<gtk::Window>()).any(|w| w != main && w.is_visible()) {
                return glib::ControlFlow::Continue;
            }
            if ui.any_dirty() {
                // Locking would need a "save?" question nobody is there to answer; never drop or overwrite data silently.
                ui.status.set_text(tr("Auto-lock postponed: there are unsaved changes."));
                return glib::ControlFlow::Continue;
            }
            ui.toggle_lock(false);
            glib::ControlFlow::Continue
        });
    }

    fn find(self: &Rc<Self>) {
        let ui = self.clone();
        let initial = self.last_query.borrow().clone();
        find::show(self.win.upcast_ref(), &initial, move |q| {
            ui.run_search(q);
        });
    }

    fn quick_find(&self, text: &str) {
        if text.trim().is_empty() {
            // Back to the selected group.
            *self.results.borrow_mut() = None;
            if self.selected_group().is_none() {
                if let Some(first) = self.group_store.iter_first() {
                    self.group_view.selection().select_iter(&first);
                }
            } else {
                self.fill_entries();
            }
            return;
        }
        self.run_search(kdbx::search::Query { text: text.to_string(), ..Default::default() });
    }

    fn run_search(&self, q: kdbx::search::Query) {
        let Ok(matcher) = kdbx::search::Matcher::new(&q) else { return };
        let now = glib::real_time() / 1_000_000;
        let found: Vec<(usize, usize)> = match &*self.open.borrow() {
            Some(o) => o.groups.iter().enumerate().flat_map(|(gi, g)| g.entries.iter().enumerate().filter(|(_, e)| matcher.matches(e, &g.name, now)).map(move |(ei, _)| (gi, ei))).collect(),
            None => return,
        };
        let n = found.len();
        *self.last_query.borrow_mut() = q;
        self.group_view.selection().unselect_all();
        *self.results.borrow_mut() = Some(found);
        self.fill_entries();
        self.status.set_text(&tr("Entries found: {n}").replace("{n}", &n.to_string()));
    }

    fn error(&self, text: &str) {
        gtk::AlertDialog::builder().message(strings::plain("KPRes.Error", "Error")).detail(text).build().show(Some(&self.win));
    }

    /// Look for a newer release. A found one shows the notice under the group tree;
    /// `manual` (the Help menu) also reports "up to date" and errors.
    fn check_updates(self: &Rc<Self>, manual: bool) {
        let ui = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let result = update::latest().await;
            let Some(ui) = ui.upgrade() else { return };
            let current = env!("CARGO_PKG_VERSION");
            let title = strings::plain("KPRes.UpdateCheck", "Update Check");
            match result {
                Ok(v) if update::is_newer(&v, current) => {
                    ui.update_label.set_text(&format!("{APP_NAME} {v}"));
                    ui.update_bar.set_visible(true);
                    *ui.update_version.borrow_mut() = Some(v.clone());
                    if manual {
                        let new = strings::plain("KPRes.NewVersionAvailable", "New version available");
                        let u = ui.clone();
                        ui.ask(&new, &format!("{APP_NAME} {v}"), &[tr("Update"), &strings::plain("KPRes.Close", "Close")], move |i| {
                            if i == 0 {
                                u.install_update();
                            }
                        });
                    }
                }
                Ok(_) if manual => ui.ask(&title, &format!("{}: {APP_NAME} {current}", strings::plain("KPRes.UpToDate", "Up to date")), &[&strings::plain("KPRes.Close", "Close")], |_| {}),
                Err(e) if manual => ui.ask(&title, &format!("{}\n\n{e}", strings::plain("KPRes.UpdateCheckFailedNoDl", "Update check failed.")), &[&strings::plain("KPRes.Close", "Close")], |_| {}),
                _ => {} // the check at startup stays silent unless there is something new
            }
        });
    }

    /// Download, check and install the release found by the update check, then restart KiPass.
    fn install_update(self: &Rc<Self>) {
        let Some(v) = self.update_version.borrow().clone() else { return };
        let ui = self.clone();
        // KiPass restarts at the end, so unsaved changes are settled first.
        self.confirm_discard(move || {
            ui.update_button.set_sensitive(false);
            ui.update_button.set_label(tr("Updating…"));
            ui.update_bar.set_visible(true);
            glib::spawn_future_local(async move {
                match update::install(&v).await {
                    Ok(()) => ui.restart(),
                    Err(e) => {
                        ui.update_button.set_sensitive(true);
                        ui.update_button.set_label(tr("Update"));
                        let w = ui.win.clone();
                        ui.ask(tr("Could not update KiPass."), &e, &[tr("Open the download page"), &strings::plain("KPRes.Close", "Close")], move |i| {
                            if i == 0 {
                                gtk::UriLauncher::new(update::RELEASES_URL).launch(Some(&w), gio::Cancellable::NONE, |_| {});
                            }
                        });
                    }
                }
            });
        });
    }

    fn tray_alive(&self) -> bool {
        self.tray.borrow().as_ref().is_some_and(|h| !h.is_closed())
    }

    /// GTK keeps the default size in step with the user's resizing, so it is the size to restore.
    fn save_window_size(&self) {
        let (w, h) = self.win.default_size();
        let mut st = self.settings.borrow_mut();
        st.win_max = self.win.is_maximized();
        if w >= 400 && h >= 300 {
            (st.win_w, st.win_h) = (w, h);
        }
        st.save();
    }

    /// Quit for real, asking about unsaved changes (the window is shown first so the question can be seen).
    fn quit(&self) {
        self.quitting.set(true);
        self.win.present();
        self.win.close();
    }

    /// Start or stop the tray icon to match the setting. No tray host: nothing runs and closing quits.
    fn sync_tray(self: &Rc<Self>) {
        let want = self.settings.borrow().tray;
        if !want {
            if let Some(h) = self.tray.borrow_mut().take() {
                h.shutdown();
            }
            return;
        }
        if self.tray_alive() {
            return;
        }
        let labels = [tr("Show KiPass"), tr("Lock"), tr("Quit")];
        let Ok((handle, rx)) = tray::spawn(labels) else { return };
        *self.tray.borrow_mut() = Some(handle);
        // shortcut: polling, the tray thread cannot wake the GTK loop without extra plumbing; fine at this rate.
        let ui = Rc::downgrade(self);
        glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
            let Some(ui) = ui.upgrade() else { return glib::ControlFlow::Break };
            loop {
                let cmd = match rx.try_recv() {
                    Ok(c) => c,
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    // The tray was stopped and replaced: this loop belongs to the old one.
                    Err(_) => return glib::ControlFlow::Break,
                };
                match cmd {
                    tray::Cmd::Toggle if ui.win.is_visible() => ui.win.set_visible(false),
                    tray::Cmd::Toggle | tray::Cmd::Show => ui.win.present(),
                    // Not asking for the key now: the prompt would pop up from nowhere.
                    tray::Cmd::Lock if ui.open.borrow().is_some() => ui.toggle_lock(false),
                    tray::Cmd::Lock => {}
                    tray::Cmd::Quit => ui.quit(),
                }
            }
            if ui.tray.borrow().is_some() { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
        });
    }

    /// Quit and start the installed KiPass again.
    fn restart(&self) {
        let bin = glib::home_dir().join(".local").join("bin").join("kipass");
        // A second instance would hand over to this one while it runs, so it starts once this one has quit.
        if let Err(e) = gio::Subprocess::newv(&["sh".as_ref(), "-c".as_ref(), "sleep 1; exec \"$0\"".as_ref(), bin.as_os_str()], gio::SubprocessFlags::NONE) {
            self.error(&e.to_string());
            return;
        }
        self.force_close.set(true);
        self.win.close();
        if let Some(app) = self.win.application() {
            app.quit();
        }
    }

    fn about(&self) {
        let d = gtk::AboutDialog::builder()
            .transient_for(&self.win)
            .modal(true)
            .program_name(APP_NAME)
            .version(env!("CARGO_PKG_VERSION"))
            .comments(tr("A KeePass 2 style password manager for Linux. Opens .kdbx databases (KDBX 3.1 and 4.x)."))
            .license_type(gtk::License::Gpl20)
            .copyright(format!("{}\n{}", tr("The interface and file format are based on KeePass 2 by Dominik Reichl."), tr("Icons: Material Symbols by Google (Apache License 2.0).")))
            .build();
        d.present();
    }
}

/// Hidden notice for the bottom of the group tree: title, version label, Update and close buttons.
fn update_bar() -> (gtk::Box, gtk::Label, gtk::Button) {
    let css = gtk::CssProvider::new();
    css.load_from_data(".kipass-update { background: alpha(@accent_bg_color, 0.15); border-top: 1px solid alpha(@accent_bg_color, 0.5); padding: 8px; }");
    if let Some(d) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(&d, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
    let bar = gtk::Box::new(gtk::Orientation::Vertical, 6);
    bar.add_css_class("kipass-update");
    bar.set_visible(false);
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    let title = gtk::Label::builder().label(strings::plain("KPRes.NewVersionAvailable", "New version available")).xalign(0.0).wrap(true).hexpand(true).build();
    title.add_css_class("heading");
    let close = gtk::Button::from_icon_name("window-close-symbolic");
    close.add_css_class("flat");
    close.set_valign(gtk::Align::Start);
    close.set_tooltip_text(Some(&strings::plain("KPRes.Close", "Close")));
    head.append(&title);
    head.append(&close);
    let version = gtk::Label::builder().xalign(0.0).build();
    let button = gtk::Button::with_label(tr("Update"));
    button.add_css_class("suggested-action");
    button.set_halign(gtk::Align::Start);
    bar.append(&head);
    bar.append(&version);
    bar.append(&button);
    let b = bar.clone();
    close.connect_clicked(move |_| b.set_visible(false));
    (bar, version, button)
}

fn count_text(selected: usize, total: usize) -> String {
    tr("{selected} of {total} selected").replace("{selected}", &selected.to_string()).replace("{total}", &total.to_string())
}

fn fmt_time(t: Option<i64>) -> String {
    t.and_then(|t| glib::DateTime::from_unix_local(t).ok())
        .and_then(|d| d.format("%Y-%m-%d %H:%M:%S").ok())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

fn error_text(e: &kdbx::Error) -> String {
    match e {
        kdbx::Error::Io(e) => tr("File error: {e}").replace("{e}", &e.to_string()),
        kdbx::Error::Format(s) => tr("The file is damaged or has an unknown format ({s}).").replace("{s}", s),
        kdbx::Error::WrongKey => tr("Wrong master password or key file.").into(),
        kdbx::Error::Unsupported(s) => tr("Not supported yet: {s}.").replace("{s}", s),
    }
}

fn lowercase_key(accel: &str) -> String {
    // GTK 4 wants single letter keys in lower case: "<Control>N" -> "<Control>n"
    match accel.rsplit_once('>') {
        Some((mods, key)) if key.len() == 1 => format!("{mods}>{}", key.to_lowercase()),
        _ => accel.to_string(),
    }
}

/// Turns the custom icon `kipass:<name>` chosen in a form into the UUID of that icon in the database, adding it with its PNG.
fn resolve_own_icon(db: &mut Database, custom: &mut Option<String>) -> Result<(), kdbx::Error> {
    if let Some(name) = custom.as_deref().filter(|c| c.starts_with("kipass:")) {
        let png = icons::own_name(name).and_then(icons::own_png).ok_or_else(|| kdbx::Error::Format("unknown icon".into()))?;
        *custom = Some(db.custom_icon_named(name, || png)?);
    }
    Ok(())
}

/// The picture of an entry or group: a symbol of the KiPass set or the user's own picture of a custom icon,
/// else the standard icon number as a symbol. The colour comes from `name`, as in the Android app.
fn item_icon(db: &Database, custom: Option<&str>, id: u32, name: &str) -> gio::Icon {
    let own = custom.and_then(|u| db.custom_icon_name(u));
    if own.is_none() {
        if let Some(i) = custom.and_then(|u| db.custom_icon_png(u)).and_then(icons::from_png) {
            return i;
        }
    }
    icons::badge(id, own.as_deref().and_then(icons::own_name), icons::Tint::Name(name))
}

fn entry_icon(db: &Database, e: &Entry) -> gio::Icon {
    item_icon(db, e.custom_icon.as_deref(), e.icon_id, e.field("Title"))
}

fn group_icon(db: &Database, g: &Group) -> gio::Icon {
    item_icon(db, g.custom_icon.as_deref(), g.icon_id, &g.name)
}

fn add_group(store: &gtk::TreeStore, parent: Option<&gtk::TreeIter>, g: &Group, db: &Database, flat: &mut Vec<Group>) {
    let id = flat.len() as u32;
    let mut copy = g.clone();
    copy.groups.clear();
    flat.push(copy);
    let icon = group_icon(db, g);
    let it = store.insert_with_values(parent, None, &[(G_ICON, &icon), (G_NAME, &g.name), (G_ID, &id), (G_EXPANDED, &g.expanded)]);
    for s in &g.groups {
        add_group(store, Some(&it), s, db, flat);
    }
}

/// Open the groups that the database remembers as expanded; the root is always open.
fn expand_groups(view: &gtk::TreeView, store: &gtk::TreeStore, parent: Option<&gtk::TreeIter>) {
    let Some(mut it) = store.iter_children(parent) else { return };
    loop {
        if parent.is_none() || store.get::<bool>(&it, G_EXPANDED as i32) {
            view.expand_row(&store.path(&it), false);
        }
        expand_groups(view, store, Some(&it));
        if !store.iter_next(&mut it) {
            break;
        }
    }
}

/// Label of a menu item, from the Russian KeePass translation.
fn menu_text(name: &str, mnemonic: bool) -> String {
    let key = format!("MainForm.m_menuMain.{name}");
    let fallback = strings::menu_fallback(name);
    let fallback = if fallback.is_empty() { name } else { fallback };
    if mnemonic {
        strings::mnemonic(&key, fallback)
    } else {
        strings::plain(&key, fallback)
    }
}

/// Shortcuts of the entry list (see `connect_list_shortcuts`).
const LIST_ACCELS: [(&str, &str); 6] = [
    ("m_menuEntryCopyUserName", "<Control>b"),
    ("m_menuEntryCopyPassword", "<Control>c"),
    ("m_menuEntryOpenUrl", "<Control>u"),
    ("m_menuEntryCopyUrl", "<Control><Shift>u"),
    ("m_menuEntryPerformAutoType", "<Control>v"),
    ("copy-otp", "<Control>t"),
];

fn list_accel(cmd: &str) -> Option<&'static str> {
    LIST_ACCELS.iter().find(|(c, _)| *c == cmd).map(|(_, a)| *a)
}

/// A menu item for window action `cmd`; list shortcuts are shown next to it.
fn menu_item(label: &str, cmd: &str) -> gio::MenuItem {
    let item = gio::MenuItem::new(Some(label), Some(&format!("win.{cmd}")));
    if let Some(a) = list_accel(cmd) {
        item.set_attribute_value("accel", Some(&a.to_variant()));
    }
    item
}

fn build_menu(items: &[Item]) -> gio::Menu {
    let menu = gio::Menu::new();
    let mut section = gio::Menu::new();
    for item in items {
        match item {
            Item::Sep => {
                if section.n_items() > 0 {
                    menu.append_section(None, &section);
                    section = gio::Menu::new();
                }
            }
            Item::Cmd(name) => section.append_item(&menu_item(&menu_text(name, true), name)),
            Item::Sub(name, children) => {
                // Top-level menus go directly into the bar; nested ones become submenus.
                section.append_submenu(Some(&menu_text(name, true)), &build_menu(children));
            }
        }
    }
    if section.n_items() > 0 {
        menu.append_section(None, &section);
    }
    menu
}

fn make_key(input: &prompt::KeyInput) -> Result<CompositeKey, kdbx::Error> {
    let key_file = match &input.key_file {
        Some(f) => Some(std::fs::read(f)?),
        None => None,
    };
    CompositeKey::new(input.password.as_deref(), key_file.as_deref())
}

fn disk_state(path: &std::path::Path) -> Option<(std::time::SystemTime, u64)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

fn find_group_iter(store: &gtk::TreeStore, parent: Option<&gtk::TreeIter>, id: u32) -> Option<gtk::TreeIter> {
    let mut it = store.iter_children(parent)?;
    loop {
        if store.get::<u32>(&it, G_ID as i32) == id {
            return Some(it);
        }
        if let Some(f) = find_group_iter(store, Some(&it), id) {
            return Some(f);
        }
        if !store.iter_next(&mut it) {
            return None;
        }
    }
}
