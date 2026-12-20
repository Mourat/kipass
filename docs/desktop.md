# KiPass for Linux, Windows and macOS

English · [Русский](desktop.ru.md) · [Français](desktop.fr.md) · [Main page](../README.md)

![KiPass main window](screenshots/main.png)

KiPass opens and saves KeePass databases (`.kdbx`, KDBX 3.1 and 4.x). You can use one database with KeePass and with KiPass.
On Linux it has the windows, menus and shortcuts of KeePass 2, with round icons. On Windows and macOS it looks like a native app of the system.

## What it does

- Opens a database with a master password, a key file, or both. Creates new databases. Changes the master key.
- Several databases open at the same time. A switcher shows the open ones.
- Quick unlock (Windows and macOS): Windows Hello, Touch ID or a 4-digit PIN. One PIN works for all your databases.
  After three wrong PINs the app forgets the quick unlock and asks for the master password.
- Entries and groups: search, password generator, copy with automatic clearing of the clipboard, icons, your own fields.
- One-time codes (TOTP).
- Attachments.
- History of an entry. Old versions can be put back.
- Recycle bin. Deleted entries can come back.
- Backup copies in a folder you choose.
- Locks by a button, after some idle time, and when you leave the app. Windows and macOS also lock in other cases (minimize, sleep, screen lock).
- Agents' database: File, "Create agents' database". See [Access for AI agents](agents.md).
- Auto-type: Linux only. Press Ctrl+V on a selected entry, or Ctrl+Alt+A in any window.
- Updates: the app checks the GitHub releases of this repository.

Saving writes a temporary file, keeps the old version as `<name>.kdbx.bak`, and only then replaces the database.
Try the program on a copy of your database first.

## Install

### Linux

Needs a 64-bit Linux with GTK 4.10 or newer, for example Ubuntu 24.04 or newer. Auto-type needs GNOME on Wayland.

1. On the [Releases](https://github.com/Mourat/kipass/releases) page (the tag looks like `vX.Y.Z`), download `kipass-linux-x86_64`
   and `install-kipass.sh` into one folder.
2. Open a terminal in that folder and run `sh install-kipass.sh`.
3. Log out and log in once. Then GNOME turns on the extension for auto-type.

KiPass appears in the applications menu. To remove it, run `sh install-kipass.sh --remove`. Your databases and settings stay.

### Windows

Windows 10 or 11, 64-bit.

1. On the [Releases](https://github.com/Mourat/kipass/releases) page (tag `windows-vX.Y.Z`), download `KiPass-X.Y.Z.msi`.
2. Run it. It installs for your user only and does not ask for administrator rights.
3. The installer is not signed, so Windows SmartScreen may show a warning. Click "More info", then "Run anyway".

### macOS

macOS 13 or newer, Apple Silicon.

1. On the [Releases](https://github.com/Mourat/kipass/releases) page (tag `macos-vX.Y.Z`), download `KiPass-X.Y.Z.dmg`.
2. Open it and drag KiPass to Applications.
3. The app is signed with a self-made certificate, so macOS blocks the first start. Open System Settings, Privacy & Security, and click "Open Anyway" next to KiPass.

## Screenshots (Linux)

| Entry editor | Password generator |
|---|---|
| ![Entry editor](screenshots/entry.png) | ![Password generator](screenshots/generator.png) |
| **Auto-type: choose an entry** | **Master key** |
| ![Auto-type entry list](screenshots/autotype.png) | ![Master key prompt](screenshots/master-key.png) |

The screenshots use a demo database with made-up data.

## Auto-type (Linux)

Select an entry and press Ctrl+V. KiPass minimizes itself and types into the window that was active before.
On GNOME (Wayland) the desktop asks once for permission to control the keyboard. Only characters of the active keyboard layout can be typed.

Global auto-type: press Ctrl+Alt+A in any window. KiPass looks for the entry whose title is part of the window title
(or a KeePass window association matches). With one match it types at once. Otherwise it shows a list.
If the database is locked, KiPass asks for the master key first and types afterwards. If KiPass is not running, the hotkey starts it.
The installer sets up the hotkey and a small GNOME Shell extension that tells KiPass the title of the active window.
Without the extension KiPass always shows the list.

## Build from source

- Linux: needs Rust ([rustup.rs](https://rustup.rs)) and GTK 4.10 or newer.

  ```bash
  sudo apt install build-essential pkg-config libgtk-4-dev   # once
  cargo build --release
  ./target/release/kipass [database.kdbx]
  ```

- Windows: see [windows/README.md](../windows/README.md).
- macOS: see [macos/README.md](../macos/README.md).

The code is split in this way: `crates/kipass` is the Linux app. `windows/` and `macos/` hold the interfaces of the other two.
`crates/kdbx` reads and writes the KDBX files, and `crates/kipass-core` is the session API shared by all apps except Linux.
With the `ffi` feature, `kipass-core` offers its API through UniFFI. To make the Swift bindings, run
`cargo build -p kipass-core --features bindgen`, then
`cargo run -p kipass-core --features bindgen --bin uniffi-bindgen -- generate --library target/debug/libkipass_core.so --language swift --out-dir <dir>`.
For C#: `uniffi-bindgen-cs --library target/debug/libkipass_core.so --out-dir <dir>`.
