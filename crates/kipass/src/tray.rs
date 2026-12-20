//! Tray icon (StatusNotifierItem). Its callbacks run on the tray's own thread, so they only send a command;
//! the main loop reads them and touches the window.

use std::sync::mpsc;

#[derive(Clone, Copy)]
pub enum Cmd {
    Toggle,
    Show,
    Lock,
    Quit,
}

pub struct KiTray {
    tx: mpsc::Sender<Cmd>,
    /// Menu texts, translated on the main thread.
    labels: [&'static str; 3],
}

impl ksni::Tray for KiTray {
    fn id(&self) -> String {
        "org.kipass.KiPass".into()
    }
    fn title(&self) -> String {
        "KiPass".into()
    }
    fn icon_name(&self) -> String {
        "dialog-password".into()
    }
    // Menu-only items would hide the click; GNOME's AppIndicator always opens the menu, KDE calls this.
    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.tx.send(Cmd::Toggle);
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        let item = |label: &str, icon: &str, cmd: Cmd| {
            StandardItem { label: label.into(), icon_name: icon.into(), activate: Box::new(move |t: &mut KiTray| { let _ = t.tx.send(cmd); }), ..Default::default() }.into()
        };
        vec![item(self.labels[0], "window-new", Cmd::Show), item(self.labels[1], "system-lock-screen", Cmd::Lock), item(self.labels[2], "application-exit", Cmd::Quit)]
    }
}

/// Starts the tray; `Err` when no tray host (a StatusNotifierWatcher) is on the session bus.
pub fn spawn(labels: [&'static str; 3]) -> Result<(ksni::blocking::Handle<KiTray>, mpsc::Receiver<Cmd>), ksni::Error> {
    use ksni::blocking::TrayMethods;
    let (tx, rx) = mpsc::channel();
    KiTray { tx, labels }.spawn().map(|h| (h, rx))
}
