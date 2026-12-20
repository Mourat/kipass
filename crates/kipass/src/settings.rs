//! Program options, kept in ~/.config/kipass/kipass.ini, and the Options window.

use crate::strings::{self, tr};
use gtk4::{self as gtk, glib, prelude::*};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Seconds until a copied value is removed from the clipboard.
    pub clip_secs: u32,
    /// Lock after this many seconds without input in KiPass; 0 = never.
    pub lock_secs: u32,
    /// Open the last database again when KiPass starts.
    pub open_last: bool,
    pub last_file: Option<PathBuf>,
    /// Databases that were opened, newest first.
    pub databases: Vec<PathBuf>,
    /// Those of them made with "Create agents' database": they get a label. Kept here, not in the file.
    pub agents: Vec<PathBuf>,
    /// The desktop's token for the keyboard permission given to auto-type (not a password).
    pub autotype_token: Option<String>,
    /// Look for a newer release on GitHub when KiPass starts.
    pub check_updates: bool,
    /// Closing the window hides it to the tray icon instead of quitting.
    pub tray: bool,
    /// Start at login (XDG autostart), without a window.
    pub autostart: bool,
    /// Main window size (not maximised) and whether it was maximised. GTK 4 cannot place windows, so no position.
    pub win_w: i32,
    pub win_h: i32,
    pub win_max: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { clip_secs: 12, lock_secs: 300, open_last: true, last_file: None, databases: vec![], agents: vec![], autotype_token: None, check_updates: true, tray: true, autostart: false, win_w: 860, win_h: 560, win_max: false }
    }
}

const GROUP: &str = "General";

fn file() -> PathBuf {
    glib::user_config_dir().join("kipass").join("kipass.ini")
}

impl Settings {
    pub fn load() -> Settings {
        let d = Settings::default();
        let kf = glib::KeyFile::new();
        if kf.load_from_file(file(), glib::KeyFileFlags::NONE).is_err() {
            return d;
        }
        let int = |k: &str, def: u32| kf.integer(GROUP, k).ok().and_then(|v| u32::try_from(v).ok()).unwrap_or(def);
        let paths = |k: &str| kf.string(GROUP, k).map(|l| l.lines().filter(|s| !s.is_empty()).map(PathBuf::from).collect::<Vec<_>>()).unwrap_or_default();
        let last_file = kf.string(GROUP, "LastFile").ok().filter(|s| !s.is_empty()).map(|s| PathBuf::from(s.as_str()));
        let mut databases = paths("Databases");
        // Settings of an older version know only the last file.
        if let Some(l) = last_file.as_ref().filter(|l| !databases.contains(l)) {
            databases.push(l.clone());
        }
        Settings {
            databases,
            agents: paths("AgentsDatabases"),
            clip_secs: int("ClipboardClearSeconds", d.clip_secs).max(1),
            lock_secs: int("LockAfterSeconds", d.lock_secs),
            open_last: kf.boolean(GROUP, "OpenLastFile").unwrap_or(d.open_last),
            last_file,
            autotype_token: kf.string(GROUP, "AutoTypeToken").ok().filter(|s| !s.is_empty()).map(String::from),
            check_updates: kf.boolean(GROUP, "CheckForUpdates").unwrap_or(d.check_updates),
            tray: kf.boolean(GROUP, "MinimiseToTray").unwrap_or(d.tray),
            autostart: kf.boolean(GROUP, "StartAtLogin").unwrap_or(d.autostart),
            win_w: kf.integer(GROUP, "WindowWidth").ok().filter(|v| *v >= 400).unwrap_or(d.win_w),
            win_h: kf.integer(GROUP, "WindowHeight").ok().filter(|v| *v >= 300).unwrap_or(d.win_h),
            win_max: kf.boolean(GROUP, "WindowMaximized").unwrap_or(d.win_max),
        }
    }

    /// Remember a database that was opened, at the front of the list. `agents` marks it with the label; a known one keeps its label.
    pub fn remember(&mut self, path: &std::path::Path, agents: bool) {
        self.databases.retain(|p| p != path);
        self.databases.insert(0, path.to_path_buf());
        self.databases.truncate(20);
        if agents && !self.agents.iter().any(|p| p == path) {
            self.agents.push(path.to_path_buf());
        }
        self.last_file = Some(path.to_path_buf());
    }

    pub fn is_agents(&self, path: &std::path::Path) -> bool {
        self.agents.iter().any(|p| p == path)
    }

    pub fn save(&self) {
        let kf = glib::KeyFile::new();
        kf.set_integer(GROUP, "ClipboardClearSeconds", self.clip_secs as i32);
        kf.set_integer(GROUP, "LockAfterSeconds", self.lock_secs as i32);
        kf.set_boolean(GROUP, "OpenLastFile", self.open_last);
        kf.set_string(GROUP, "LastFile", &self.last_file.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default());
        // One path per line: GLib's key file has no setter for string lists.
        let list = |l: &[PathBuf]| l.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n");
        kf.set_string(GROUP, "Databases", &list(&self.databases));
        kf.set_string(GROUP, "AgentsDatabases", &list(&self.agents));
        kf.set_string(GROUP, "AutoTypeToken", self.autotype_token.as_deref().unwrap_or(""));
        kf.set_boolean(GROUP, "CheckForUpdates", self.check_updates);
        kf.set_boolean(GROUP, "MinimiseToTray", self.tray);
        kf.set_boolean(GROUP, "StartAtLogin", self.autostart);
        kf.set_integer(GROUP, "WindowWidth", self.win_w);
        kf.set_integer(GROUP, "WindowHeight", self.win_h);
        kf.set_boolean(GROUP, "WindowMaximized", self.win_max);
        let f = file();
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        // Losing the options is not worth bothering the user with an error dialog.
        let _ = kf.save_to_file(&f);
    }
}

fn autostart_file() -> PathBuf {
    glib::user_config_dir().join("autostart").join("kipass.desktop")
}

fn autostart_entry(exe: &str) -> String {
    // The Exec value is quoted so that a path with spaces survives; `"` and `\` are escaped as the spec asks.
    let q = exe.replace('\\', "\\\\").replace('"', "\\\"");
    format!("[Desktop Entry]\nType=Application\nName=KiPass\nIcon=dialog-password\nExec=\"{q}\" --hidden\nX-GNOME-Autostart-enabled=true\n")
}

/// Write or remove the XDG autostart entry that starts this program without a window.
pub fn set_autostart(on: bool) {
    let f = autostart_file();
    if !on {
        let _ = std::fs::remove_file(f);
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    if let Some(dir) = f.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(f, autostart_entry(&exe.to_string_lossy()));
}

pub fn show(parent: &gtk::Window, cur: &Settings, on_ok: impl Fn(Settings) + 'static) {
    let win = gtk::Window::builder().transient_for(parent).modal(true).resizable(false).title(strings::plain("OptionsForm.#title", "Settings")).build();
    let grid = gtk::Grid::builder().row_spacing(10).column_spacing(10).margin_top(14).margin_bottom(14).margin_start(14).margin_end(14).build();

    let clip = gtk::SpinButton::with_range(1.0, 3600.0, 1.0);
    clip.set_value(cur.clip_secs as f64);
    let lock_on = gtk::CheckButton::with_label(&strings::plain("KPRes.LockAfterTime", "Lock after inactivity (s)").replace("KeePass", "KiPass"));
    lock_on.set_active(cur.lock_secs > 0);
    let lock = gtk::SpinButton::with_range(10.0, 86_400.0, 10.0);
    lock.set_value(if cur.lock_secs > 0 { cur.lock_secs } else { 300 } as f64);
    lock_on.bind_property("active", &lock, "sensitive").sync_create().build();
    let open_last = gtk::CheckButton::with_label(&strings::plain("KPRes.AutoRememberOpenLastFile", "Open the last database at startup"));
    open_last.set_active(cur.open_last);
    let updates = gtk::CheckButton::with_label(&strings::plain("KPRes.CheckForUpdAtStart", "Check for updates at startup").replace("KeePass", "KiPass"));
    updates.set_active(cur.check_updates);

    let tray = gtk::CheckButton::with_label(tr("Minimise to the tray when closed"));
    tray.set_active(cur.tray);
    let autostart = gtk::CheckButton::with_label(tr("Start KiPass when I log in"));
    autostart.set_active(cur.autostart);

    let l = gtk::Label::builder().label(strings::plain("KPRes.ClipboardClearTime", "Clear the clipboard after (s)")).xalign(0.0).build();
    grid.attach(&l, 0, 0, 1, 1);
    grid.attach(&clip, 1, 0, 1, 1);
    grid.attach(&lock_on, 0, 1, 1, 1);
    grid.attach(&lock, 1, 1, 1, 1);
    grid.attach(&open_last, 0, 2, 2, 1);
    grid.attach(&updates, 0, 3, 2, 1);
    grid.attach(&tray, 0, 4, 2, 1);
    grid.attach(&autostart, 0, 5, 2, 1);

    let ok = gtk::Button::with_label(&strings::plain("OptionsForm.m_btnOK", "OK"));
    ok.add_css_class("suggested-action");
    let cancel = gtk::Button::with_label(&strings::plain("OptionsForm.m_btnCancel", "Cancel"));
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    buttons.set_margin_top(6);
    buttons.append(&ok);
    buttons.append(&cancel);
    grid.attach(&buttons, 0, 6, 2, 1);
    win.set_child(Some(&grid));
    win.set_default_widget(Some(&ok));
    {
        let win = win.clone();
        cancel.connect_clicked(move |_| win.close());
    }
    {
        let (win, cur) = (win.clone(), cur.clone());
        ok.connect_clicked(move |_| {
            on_ok(Settings {
                databases: cur.databases.clone(),
                agents: cur.agents.clone(),
                clip_secs: clip.value() as u32,
                lock_secs: if lock_on.is_active() { lock.value() as u32 } else { 0 },
                open_last: open_last.is_active(),
                last_file: cur.last_file.clone(),
                autotype_token: cur.autotype_token.clone(),
                check_updates: updates.is_active(),
                tray: tray.is_active(),
                autostart: autostart.is_active(),
                win_w: cur.win_w,
                win_h: cur.win_h,
                win_max: cur.win_max,
            });
            win.close();
        });
    }
    win.present();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autostart_entry_quotes_the_path() {
        let e = autostart_entry("/home/a b/kipass");
        assert!(e.contains("Exec=\"/home/a b/kipass\" --hidden\n"));
    }

    #[test]
    fn remembered_databases_come_first_and_keep_their_label() {
        let mut s = Settings::default();
        let (a, b) = (PathBuf::from("/x/a.kdbx"), PathBuf::from("/x/b.kdbx"));
        s.remember(&a, true);
        s.remember(&b, false);
        s.remember(&a, false);
        assert_eq!(s.databases, vec![a.clone(), b.clone()]);
        assert!(s.is_agents(&a) && !s.is_agents(&b));
        assert_eq!(s.last_file, Some(a));
    }
}
