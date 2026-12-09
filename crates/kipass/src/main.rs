// KiPass: a KeePass 2 style password manager for Linux.
// GtkTreeView and friends are "deprecated" in GTK 4 but give the classic KeePass look.
#![allow(deprecated)]

#[cfg(debug_assertions)]
mod devtest;
mod icons;
mod menu_def;
mod prompt;
mod strings;

use gtk4::{self as gtk, gio, glib, prelude::*};
use kdbx::{CompositeKey, Database, Entry, Group};
use menu_def::{Item, MENU};
use std::{cell::RefCell, path::PathBuf, rc::Rc};

const APP_NAME: &str = "KiPass";

fn main() -> glib::ExitCode {
    let app = gtk::Application::builder().application_id("org.kipass.KiPass").flags(gio::ApplicationFlags::HANDLES_OPEN).build();
    let ui: Rc<RefCell<Option<Rc<Ui>>>> = Rc::default();
    {
        let ui = ui.clone();
        app.connect_activate(move |app| {
            ui.borrow_mut().get_or_insert_with(|| Ui::new(app)).win.present();
        });
    }
    {
        let ui = ui.clone();
        app.connect_open(move |app, files, _| {
            let ui = ui.borrow_mut().get_or_insert_with(|| Ui::new(app)).clone();
            ui.win.present();
            if let Some(p) = files.first().and_then(|f| f.path()) {
                ui.open_file(p);
            }
            #[cfg(debug_assertions)]
            if let Some(path) = devtest::env("KIPASS_DEV_SHOT") {
                let (ui, app) = (ui.clone(), app.clone());
                glib::timeout_add_local_once(std::time::Duration::from_secs(4), move || {
                    ui.entry_view.selection().select_path(&gtk::TreePath::from_indices(&[0]));
                    glib::timeout_add_local_once(std::time::Duration::from_millis(300), move || {
                        devtest::shoot(&ui.win, &path);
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
    groups: Vec<Group>,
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
    open: RefCell<Option<OpenDb>>,
}

// Group tree columns: icon, name, group index, expanded
const G_ICON: u32 = 0;
const G_NAME: u32 = 1;
const G_ID: u32 = 2;
const G_EXPANDED: u32 = 3;
// Entry list columns: icon, title, user, password, url, notes, entry index, expired
const E_COLS: [(&str, &str); 5] = [("Title", "Название"), ("UserName", "Логин"), ("Password", "Пароль"), ("URL", "URL"), ("Notes", "Заметки")];

impl Ui {
    fn new(app: &gtk::Application) -> Rc<Ui> {
        let win = gtk::ApplicationWindow::builder().application(app).title(APP_NAME).default_width(860).default_height(560).build();
        let vbox = gtk::Box::new(gtk::Orientation::Vertical, 0);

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
        main.set_start_child(Some(&group_scroll));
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
        let status = gtk::Label::builder().xalign(0.0).hexpand(true).label(strings::plain("KPRes.Ready", "Готов.")).build();
        let selected = gtk::Label::new(Some("0 записей"));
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
            open: RefCell::new(None),
        });
        ui.build_toolbar();
        ui.add_actions(app);
        ui.connect_selection();
        ui.update_title();
        ui
    }

    fn build_toolbar(self: &Rc<Self>) {
        // (menu item the button triggers, KeePass icon) in KeePass order; None = separator
        let buttons: [Option<(&str, &str)>; 15] = [
            Some(("m_menuFileNew", "B16x16_FileNew")),
            Some(("m_menuFileOpenLocal", "B16x16_Folder_Yellow_Open")),
            Some(("m_menuFileSave", "B16x16_FileSave")),
            None,
            Some(("m_menuEntryAdd", "B16x16_KGPG_Import")),
            None,
            Some(("m_menuEntryCopyUserName", "B16x16_Personal")),
            Some(("m_menuEntryCopyPassword", "B16x16_KGPG_Info")),
            Some(("m_menuEntryOpenUrl", "B16x16_FTP")),
            Some(("m_menuEntryCopyUrl", "B16x16_EditCopyUrl")),
            Some(("m_menuEntryPerformAutoType", "B16x16_KTouch")),
            None,
            Some(("m_menuFindInDatabase", "B16x16_XMag")),
            None,
            Some(("m_menuFileLock", "B16x16_LockWorkspace")),
        ];
        for b in buttons {
            match b {
                None => self.toolbar.append(&gtk::Separator::new(gtk::Orientation::Vertical)),
                Some((cmd, icon)) => {
                    let btn = gtk::Button::new();
                    btn.add_css_class("flat");
                    if let Some(t) = icons::toolbar(icon) {
                        let img = gtk::Image::from_paintable(Some(&t));
                        img.set_pixel_size(16);
                        btn.set_child(Some(&img));
                    }
                    btn.set_action_name(Some(&format!("win.{cmd}")));
                    btn.set_tooltip_text(Some(&menu_text(cmd, false).trim_end_matches('.').to_string()));
                    btn.set_focusable(false);
                    self.toolbar.append(&btn);
                }
            }
        }
        // Quick search box on the right (search comes in stage 3).
        let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        self.toolbar.append(&spacer);
        let quick = gtk::SearchEntry::builder().placeholder_text(strings::plain("KPRes.Search", "Поиск...")).sensitive(false).width_chars(22).build();
        self.toolbar.append(&quick);
        let close = gtk::Button::new();
        close.add_css_class("flat");
        if let Some(t) = icons::toolbar("B16x16_File_Close") {
            let img = gtk::Image::from_paintable(Some(&t));
            img.set_pixel_size(16);
            close.set_child(Some(&img));
        }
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
        add("m_menuFileClose", Box::new(|ui| ui.close_db())).set_enabled(false);
        add("m_menuFileExit", Box::new(|ui| ui.win.close()));
        add("m_menuHelpAbout", Box::new(|ui| ui.about()));

        // KeePass shortcuts for the commands that work in this version.
        for (cmd, accel) in menu_def::SHORTCUTS {
            if self.win.lookup_action(cmd).is_some() {
                let accel = lowercase_key(accel);
                app.set_accels_for_action(&format!("win.{cmd}"), &[accel.as_str()]);
            }
        }
    }

    fn connect_selection(self: &Rc<Self>) {
        let ui = Rc::downgrade(self);
        self.group_view.selection().connect_changed(move |_| {
            if let Some(ui) = ui.upgrade() {
                ui.fill_entries();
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
            Some(o) => format!("{} - {APP_NAME}", o.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            None => APP_NAME.to_string(),
        };
        self.win.set_title(Some(&title));
        if let Some(a) = self.win.lookup_action("m_menuFileClose").and_downcast::<gio::SimpleAction>() {
            a.set_enabled(self.open.borrow().is_some());
        }
    }

    fn choose_file(self: &Rc<Self>) {
        let filter_kdbx = gtk::FileFilter::new();
        filter_kdbx.set_name(Some("Базы данных KeePass (*.kdbx)"));
        filter_kdbx.add_pattern("*.kdbx");
        let filter_all = gtk::FileFilter::new();
        filter_all.set_name(Some(&strings::plain("KPRes.AllFiles", "Все файлы")));
        filter_all.add_pattern("*");
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter_kdbx);
        filters.append(&filter_all);
        let dlg = gtk::FileDialog::builder().title(strings::plain("KPRes.OpenDatabaseFile", "Открыть файл с базой данных")).filters(&filters).build();
        let ui = self.clone();
        dlg.open(Some(&self.win), gio::Cancellable::NONE, move |r| {
            if let Some(p) = r.ok().and_then(|f| f.path()) {
                ui.open_file(p);
            }
        });
    }

    /// Ask for the master key, decrypt in a worker thread, then show the database.
    fn open_file(self: &Rc<Self>, path: PathBuf) {
        self.ask_key(path, None);
    }

    fn ask_key(self: &Rc<Self>, path: PathBuf, error: Option<String>) {
        let ui = self.clone();
        let p = path.clone();
        prompt::show(self.win.upcast_ref(), &path, error.as_deref(), move |input| {
            let Some(input) = input else { return };
            ui.status.set_text(&strings::plain("KPRes.OpeningDatabase2", "Открывается база данных..."));
            let ui2 = ui.clone();
            glib::spawn_future_local(async move {
                let path = p.clone();
                let result = gio::spawn_blocking(move || -> Result<Database, kdbx::Error> {
                    let key_file = match &input.key_file {
                        Some(f) => Some(std::fs::read(f)?),
                        None => None,
                    };
                    let key = CompositeKey::new(input.password.as_deref(), key_file.as_deref())?;
                    Database::open(&std::fs::read(&path)?, &key)
                })
                .await;
                ui2.status.set_text(&strings::plain("KPRes.Ready", "Готов."));
                match result {
                    Ok(Ok(db)) => ui2.show_db(p, db),
                    Ok(Err(kdbx::Error::WrongKey)) => ui2.ask_key(p, Some("Неверный мастер-пароль или ключевой файл.".into())),
                    Ok(Err(e)) => ui2.error(&format!("Не удалось открыть базу данных.\n\n{}", russian_error(&e))),
                    Err(_) => ui2.error("Внутренняя ошибка при открытии базы данных."),
                }
            });
        });
    }

    fn show_db(self: &Rc<Self>, path: PathBuf, db: Database) {
        self.close_db();
        let Some(root) = db.root_group() else {
            return self.error("В базе данных нет корневой группы.");
        };
        let mut groups = Vec::new();
        add_group(&self.group_store, None, &root, &db, &mut groups);
        *self.open.borrow_mut() = Some(OpenDb { path, db, groups });
        self.update_title();
        expand_groups(&self.group_view, &self.group_store, None);
        if let Some(first) = self.group_store.iter_first() {
            self.group_view.selection().select_iter(&first);
        }
    }

    fn close_db(&self) {
        self.group_view.selection().unselect_all();
        self.group_store.clear();
        self.entry_store.clear();
        self.details.set_text("");
        *self.open.borrow_mut() = None;
        self.selected.set_text("0 записей");
        self.update_title();
    }

    fn selected_group(&self) -> Option<usize> {
        let (model, iter) = self.group_view.selection().selected()?;
        Some(model.get::<u32>(&iter, G_ID as i32) as usize)
    }

    fn fill_entries(&self) {
        self.entry_store.clear();
        let open = self.open.borrow();
        let (Some(o), Some(gi)) = (open.as_ref(), self.selected_group()) else { return };
        let now = glib::real_time() / 1_000_000;
        for (i, e) in o.groups[gi].entries.iter().enumerate() {
            let icon = entry_icon(&o.db, e);
            let expired = e.expires && e.expiry.is_some_and(|t| t < now);
            let notes = e.field("Notes").lines().next().unwrap_or("").to_string();
            self.entry_store.insert_with_values(
                None,
                &[
                    (0, &icon),
                    (1, &e.field("Title")),
                    (2, &e.field("UserName")),
                    (3, &"********"),
                    (4, &e.field("URL")),
                    (5, &notes),
                    (6, &(i as u32)),
                    (7, &expired),
                ],
            );
        }
        self.selected.set_text(&count_text(0, o.groups[gi].entries.len()));
        self.details.set_text("");
    }

    fn show_details(&self) {
        let open = self.open.borrow();
        let (Some(o), Some(gi)) = (open.as_ref(), self.selected_group()) else { return };
        let (rows, _) = self.entry_view.selection().selected_rows();
        self.selected.set_text(&count_text(rows.len(), o.groups[gi].entries.len()));
        self.details.set_text("");
        let [path] = rows.as_slice() else { return };
        let Some(iter) = self.entry_store.iter(path) else { return };
        let idx = self.entry_store.get::<u32>(&iter, 6) as usize;
        let e = &o.groups[gi].entries[idx];

        let mut lines: Vec<(String, String)> = vec![(strings::plain("KPRes.Group", "Группа"), o.groups[gi].name.clone())];
        for (key, fallback) in E_COLS.iter().take(4) {
            let v = if *key == "Password" { "********".to_string() } else { e.field(key).to_string() };
            lines.push((strings::plain(&format!("KPRes.{key}"), fallback), v));
        }
        for f in e.fields.iter().filter(|f| !["Title", "UserName", "Password", "URL", "Notes"].contains(&f.key.as_str())) {
            lines.push((f.key.clone(), if f.protected { "********".into() } else { f.value.clone() }));
        }
        if !e.tags.is_empty() {
            lines.push((strings::plain("KPRes.Tags", "Теги"), e.tags.join(", ")));
        }
        if !e.attachments.is_empty() {
            lines.push((strings::plain("KPRes.Attachments", "Прикреплённые файлы"), e.attachments.join(", ")));
        }
        lines.push((strings::plain("KPRes.CreationTime", "Создано"), fmt_time(e.created)));
        lines.push((strings::plain("KPRes.LastModificationTime", "Изменено"), fmt_time(e.modified)));
        lines.push((strings::plain("KPRes.ExpiryTime", "Окончание"), if e.expires { fmt_time(e.expiry) } else { "Никогда".into() }));
        lines.push((strings::plain("KPRes.Notes", "Заметки"), e.field("Notes").to_string()));
        for (k, v) in lines {
            let mut end = self.details.end_iter();
            self.details.insert_with_tags_by_name(&mut end, &format!("{k}: "), &["bold"]);
            let mut end = self.details.end_iter();
            self.details.insert(&mut end, &format!("{v}\n"));
        }
        let _ = &self.details_box;
    }

    fn error(&self, text: &str) {
        gtk::AlertDialog::builder().message(strings::plain("KPRes.Error", "Ошибка")).detail(text).build().show(Some(&self.win));
    }

    fn about(&self) {
        let d = gtk::AboutDialog::builder()
            .transient_for(&self.win)
            .modal(true)
            .program_name(APP_NAME)
            .version(env!("CARGO_PKG_VERSION"))
            .comments("Менеджер паролей для Linux в стиле KeePass 2. Открывает базы .kdbx (KDBX 3.1 и 4.x).")
            .license_type(gtk::License::Gpl20)
            .copyright("Интерфейс и формат файла основаны на KeePass 2, автор Dominik Reichl.")
            .build();
        d.present();
    }
}

fn count_text(selected: usize, total: usize) -> String {
    format!("{selected} из {total} выбрано")
}

fn fmt_time(t: Option<i64>) -> String {
    t.and_then(|t| glib::DateTime::from_unix_local(t).ok())
        .and_then(|d| d.format("%Y-%m-%d %H:%M:%S").ok())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

fn russian_error(e: &kdbx::Error) -> String {
    match e {
        kdbx::Error::Io(e) => format!("Ошибка файла: {e}"),
        kdbx::Error::Format(s) => format!("Файл повреждён или имеет неизвестный формат ({s})."),
        kdbx::Error::WrongKey => "Неверный мастер-пароль или ключевой файл.".into(),
        kdbx::Error::Unsupported(s) => format!("Пока не поддерживается: {s}."),
    }
}

fn lowercase_key(accel: &str) -> String {
    // GTK 4 wants single letter keys in lower case: "<Control>N" -> "<Control>n"
    match accel.rsplit_once('>') {
        Some((mods, key)) if key.len() == 1 => format!("{mods}>{}", key.to_lowercase()),
        _ => accel.to_string(),
    }
}

fn entry_icon(db: &Database, e: &Entry) -> gio::Icon {
    e.custom_icon.as_deref().and_then(|u| db.custom_icon_png(u)).and_then(icons::from_png).or_else(|| icons::client(e.icon_id)).or_else(|| icons::client(0)).expect("built-in icon")
}

fn group_icon(db: &Database, g: &Group) -> gio::Icon {
    g.custom_icon.as_deref().and_then(|u| db.custom_icon_png(u)).and_then(icons::from_png).or_else(|| icons::client(g.icon_id)).or_else(|| icons::client(48)).expect("built-in icon")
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
            Item::Cmd(name) => section.append(Some(&menu_text(name, true)), Some(&format!("win.{name}"))),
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
