//! Auto-type on Wayland through the desktop's RemoteDesktop portal: the desktop asks the user
//! once whether KiPass may control the keyboard, then KiPass sends key presses.

use crate::strings::tr;
use gtk4::{self as gtk, gdk, gio, glib, glib::translate::FromGlib, prelude::*};
use kdbx::autotype::Action;
use std::{cell::{Cell, RefCell}, collections::HashMap, rc::Rc, time::Duration};

const BUS: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const RD: &str = "org.freedesktop.portal.RemoteDesktop";
const KEYBOARD: u32 = 1;
/// Keep the permission until the user revokes it.
const PERSIST: u32 = 2;

type Dict = HashMap<String, glib::Variant>;

pub struct Typer {
    conn: gio::DBusConnection,
    session: Rc<RefCell<Option<String>>>,
    counter: Cell<u32>,
    _closed: RefCell<Option<gio::SignalSubscription>>,
}

fn opath(s: &str) -> Result<glib::Variant, String> {
    glib::variant::ObjectPath::try_from(s.to_string()).map(|p| p.to_variant()).map_err(|_| format!("bad object path {s}"))
}

impl Typer {
    /// A private bus connection, so KiPass can register its application ID with the portal
    /// (needed for the desktop to remember the permission) before any other portal call on it.
    pub async fn connect() -> Result<Rc<Typer>, String> {
        let addr = gio::dbus_address_get_for_bus_sync(gio::BusType::Session, gio::Cancellable::NONE).map_err(|e| e.to_string())?;
        let conn = gio::DBusConnection::for_address_future(&addr, gio::DBusConnectionFlags::AUTHENTICATION_CLIENT | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION, None::<&gio::DBusAuthObserver>)
            .await
            .map_err(|e| e.to_string())?;
        // Not every portal version has the registry; without it the permission may be asked more often.
        let _ = conn
            .call_future(Some(BUS), PATH, "org.freedesktop.host.portal.Registry", "Register", Some(&("org.kipass.KiPass", Dict::new()).to_variant()), None, gio::DBusCallFlags::NONE, 5000)
            .await;
        Ok(Rc::new(Typer { conn, session: Rc::default(), counter: Cell::new(0), _closed: RefCell::default() }))
    }

    /// Call a portal method that answers through a Request object's Response signal.
    async fn request(&self, method: &str, mut args: Vec<glib::Variant>, mut options: Dict) -> Result<Dict, String> {
        self.counter.set(self.counter.get() + 1);
        let token = format!("kipass{}", self.counter.get());
        let sender = self.conn.unique_name().ok_or("no D-Bus name")?.trim_start_matches(':').replace('.', "_");
        let path = format!("{PATH}/request/{sender}/{token}");
        // Listen before calling, so a fast answer is not missed.
        let (tx, rx) = futures_channel::oneshot::channel::<(u32, Dict)>();
        let tx = RefCell::new(Some(tx));
        let _sub = self.conn.subscribe_to_signal(Some(BUS), Some("org.freedesktop.portal.Request"), Some("Response"), Some(&path), None, gio::DBusSignalFlags::NONE, move |s| {
            if let (Some(tx), Some(r)) = (tx.borrow_mut().take(), s.parameters.get::<(u32, Dict)>()) {
                let _ = tx.send(r);
            }
        });
        options.insert("handle_token".into(), token.to_variant());
        args.push(options.to_variant());
        self.conn
            .call_future(Some(BUS), PATH, RD, method, Some(&glib::Variant::tuple_from_iter(args)), None, gio::DBusCallFlags::NONE, -1)
            .await
            .map_err(|e| tr("The system portal service (xdg-desktop-portal) did not answer. Auto-type works in a normal GNOME session.\n\nDetails: {details}").replace("{details}", e.message()))?;
        match rx.await {
            Ok((0, results)) => Ok(results),
            Ok((1, _)) => Err(tr("You refused KiPass control of the keyboard.").into()),
            _ => Err(tr("The system rejected the request ({method}).").replace("{method}", &method.to_string())),
        }
    }

    /// Open a keyboard session unless one is open. The desktop may ask the user first.
    /// Returns the new permission token to keep for next time.
    pub async fn ensure_session(&self, restore_token: Option<String>) -> Result<Option<String>, String> {
        if self.session.borrow().is_some() {
            return Ok(None);
        }
        let mut o = Dict::new();
        o.insert("session_handle_token".into(), "kipass".to_variant());
        let r = self.request("CreateSession", vec![], o).await?;
        let session = r.get("session_handle").and_then(|v| v.get::<String>()).ok_or("no session")?;
        let mut o = Dict::new();
        o.insert("types".into(), KEYBOARD.to_variant());
        o.insert("persist_mode".into(), PERSIST.to_variant());
        if let Some(t) = restore_token {
            o.insert("restore_token".into(), t.to_variant());
        }
        self.request("SelectDevices", vec![opath(&session)?], o).await?;
        let r = self.request("Start", vec![opath(&session)?, "".to_variant()], Dict::new()).await?;
        if r.get("devices").and_then(|v| v.get::<u32>()).unwrap_or(0) & KEYBOARD == 0 {
            return Err(tr("Keyboard access was not allowed.").into());
        }
        // The desktop may end the session (for example from its "remote control" indicator).
        let slot = self.session.clone();
        *self._closed.borrow_mut() = Some(self.conn.subscribe_to_signal(Some(BUS), Some("org.freedesktop.portal.Session"), Some("Closed"), Some(&session), None, gio::DBusSignalFlags::NONE, move |_| {
            slot.borrow_mut().take();
        }));
        *self.session.borrow_mut() = Some(session.clone());
        Ok(r.get("restore_token").and_then(|v| v.get::<String>()))
    }

    /// Forget the session, for example after the desktop closed it.
    pub fn reset(&self) {
        if let Some(s) = self.session.borrow_mut().take() {
            self.conn.call(Some(BUS), &s, "org.freedesktop.portal.Session", "Close", None, None, gio::DBusCallFlags::NONE, -1, gio::Cancellable::NONE, |_| {});
        }
    }

    async fn key(&self, keysym: u32, down: bool) -> Result<(), String> {
        let session = self.session.borrow().clone().ok_or("no session")?;
        let args = glib::Variant::tuple_from_iter([opath(&session)?, Dict::new().to_variant(), (keysym as i32).to_variant(), (down as u32).to_variant()]);
        self.conn.call_future(Some(BUS), PATH, RD, "NotifyKeyboardKeysym", Some(&args), None, gio::DBusCallFlags::NONE, 5000).await.map(|_| ()).map_err(|e| e.message().to_string())
    }

    pub async fn type_actions(&self, actions: &[Action]) -> Result<(), String> {
        let mut delay = 10u64; // KeePass default pause between keys
        for a in actions {
            match a {
                Action::Key { keysym, mods } => {
                    for m in mods {
                        self.key(*m, true).await?;
                    }
                    self.key(*keysym, true).await?;
                    self.key(*keysym, false).await?;
                    for m in mods.iter().rev() {
                        self.key(*m, false).await?;
                    }
                    glib::timeout_future(Duration::from_millis(delay)).await;
                }
                Action::Delay(ms) => glib::timeout_future(Duration::from_millis(*ms as u64)).await,
                Action::KeyDelay(ms) => delay = *ms as u64,
            }
        }
        Ok(())
    }
}

/// Characters the current keyboard layout cannot type. GNOME can only press keys that exist
/// in the active layout, so typing them would silently drop them.
pub fn untypeable(display: &gdk::Display, actions: &[Action]) -> Vec<char> {
    // GTK 4.18+ tells which layout is active; older versions: accept a key in any layout.
    let active = display.default_seat().and_then(|s| s.keyboard()).filter(|k| k.find_property("active-layout-index").is_some()).map(|k| k.property::<i32>("active-layout-index"));
    let mut bad = Vec::new();
    for a in actions {
        let Action::Key { keysym, .. } = a else { continue };
        let key = unsafe { gdk::Key::from_glib(*keysym) };
        let ok = display.map_keyval(key).is_some_and(|keys| keys.iter().any(|k| active.is_none_or(|g| k.group() == g)));
        if !ok {
            if let Some(c) = key.to_unicode().filter(|c| !bad.contains(c)) {
                bad.push(c);
            }
        }
    }
    bad
}

/// Title of the focused window, from the KiPass GNOME Shell extension (installed by
/// install-kipass.sh). Wayland gives programs no other way to learn it. `None` without the extension.
pub fn focused_window_title() -> Option<String> {
    let conn = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
    let r = conn
        .call_sync(Some("org.gnome.Shell"), "/org/kipass/WindowInfo", "org.kipass.WindowInfo", "FocusedTitle", None, Some(glib::VariantTy::new("(s)").ok()?), gio::DBusCallFlags::NONE, 1000, gio::Cancellable::NONE)
        .ok()?;
    r.get::<(String,)>().map(|t| t.0).filter(|t| !t.trim().is_empty())
}

/// Show the window again after typing failed, with the reason.
pub fn report(win: &gtk::Window, text: &str) {
    win.present();
    gtk::AlertDialog::builder().message(tr("Auto-type failed")).detail(text).build().show(Some(win));
}
