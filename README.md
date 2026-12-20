# KiPass

[Русская версия](README.ru.md)

![KiPass main window](docs/screenshots/main.png)

KiPass is a copy of the Windows password manager [KeePass 2](https://keepass.info) for Linux.
It has the same windows, menus and keyboard shortcuts as KeePass 2, with modern round icons, and it opens and saves
the same `.kdbx` files (KDBX 3.1 and 4.x). You can use one database with KeePass on Windows and
with KiPass on Linux.

It is a native Linux program written in Rust with GTK4. It does not need Mono or .NET.
It works on Wayland. The interface is in English, Russian or French: KiPass follows the system
language and uses English for all other languages.

Download: [Releases](https://github.com/Mourat/kipass/releases).

## Screenshots

| Entry editor | Password generator |
|---|---|
| ![Entry editor](docs/screenshots/entry.png) | ![Password generator](docs/screenshots/generator.png) |
| **Auto-type: choose an entry** | **Master key** |
| ![Auto-type entry list](docs/screenshots/autotype.png) | ![Master key prompt](docs/screenshots/master-key.png) |

The screenshots use a demo database with made-up data.

## Status

| Stage | What | State |
|-------|------|-------|
| 1 | `.kdbx` read/write, main window, master key prompt | done |
| 2 | Entry and group editor, password generator, search, clipboard auto-clear, lock, save | done, see limits below |
| 3 | Auto-type through the desktop portal: selected entry (Ctrl+V) and global hotkey (Ctrl+Alt+A) | done |

Also done: right-click menus, Ctrl+H to show passwords, drag and drop of entries and groups,
new databases and key files, changing the master key, attachments, one-time passwords (TOTP, Ctrl+T),
lock after idle time, reopening the last database, an Options window (Tools > Options).

Auto-type: select an entry and press Ctrl+V. KiPass minimizes itself and types into the window
that was active before. On GNOME (Wayland) the desktop asks once for permission to control the
keyboard. Only characters of the active keyboard layout can be typed.

Global auto-type: press Ctrl+Alt+A in any window. KiPass finds the entry whose title is part of the
window title (or a KeePass window association matches). With one match it types at once; otherwise
it shows a list to choose from. If the database is locked, KiPass asks for the master key first and
types afterwards; if KiPass is not running, the hotkey starts it. The installer sets up the hotkey
and a small GNOME Shell extension that tells KiPass the active window title (log out and in once
after installing). Without the extension KiPass always shows the list.

Not done yet: several databases at once.

## Install a ready build

From the [Releases](https://github.com/Mourat/kipass/releases) page, download `kipass-linux-x86_64`
and `install-kipass.sh` into one folder, open a terminal there and run
`sh install-kipass.sh`. KiPass then appears in the applications menu. `sh install-kipass.sh --remove`
removes it again (databases and settings stay).

## Build and run (Ubuntu / Debian)

```bash
sudo apt install build-essential pkg-config libgtk-4-dev   # once
cargo build --release
./target/release/kipass [database.kdbx]
```

Needs Rust (https://rustup.rs) and GTK 4.10 or newer. The program asks for the master password
and/or key file in the same way KeePass does.

## Access for AI agents

AI agents get their secrets from a separate database, never from your main one. In KiPass choose
File, "Create agents' database...". KiPass makes a small database with a long generated password,
the agents' code, shows the code once, and opens the database. You fill it like any other
database: copy in only the entries an agent may use. Agents never get your master password or
your other entries. The code is the only password of this database, so it opens in a few
milliseconds. Keep it as safe as any password, and make a new database to change it.

On the machine where an agent works (a server without a screen is fine), `kipass-agent` reads that
database, read only, and writes every request to a journal. Choose how it reads, in `setup`
or with `--mode`:

- `file` (default): the file is opened for every request. Nothing stays in memory, and a synced
  folder always gives the newest version. A request takes about 3 ms.
- `memory`: `kipass-agent serve` keeps the database open and answers through a socket that only
  your user can use (Linux and macOS). It checks the file before each answer and reopens it if it
  changed. A request takes about 1 ms. If the server is not running, the commands read the file.
  `kipass-agent stop` stops it.

```bash
cargo build --release -p kipass-agent
# Windows and macOS builds from Linux: cargo install cargo-zigbuild, then
# cargo zigbuild --release -p kipass-agent --target x86_64-pc-windows-gnu (or aarch64-apple-darwin)
kipass-agent setup /path/to/agents.kdbx        # asks for the agents' code (and the mode) once
kipass-agent serve &                           # memory mode only
kipass-agent list                              # what agents may read
kipass-agent get "GitHub token"                # the password; or: get NAME FIELD
kipass-agent env "OpenAI"                      # the entry's own fields as shell variables
kipass-agent ssh "Servers/prod" -- uptime      # connect with the entry's key; the key is not shown
kipass-agent log                               # who took what, and when
kipass-agent mcp                               # MCP server for agent programs
kipass-agent stop                              # memory mode only
```

An SSH entry has a private key in a field named `SSH Key` or as an attached file, the server in
`Host` or the URL (`ssh://host:port`), optionally `Port`, and the login as the user name.

## Crates

- `crates/kipass` - the GTK4 application. Menu structure and texts come from KeePass 2 and its official Russian and French translations. The icons are Material Symbols by Google (Apache License 2.0); the icon numbers in the database stay the same, so KeePass still shows its own icons.
- `windows/` - KiPass for Windows 10 and 11: a native WinUI 3 app (C#) on the shared core. See [windows/README.md](windows/README.md).
- `macos/` - KiPass for macOS 13 and newer: a native SwiftUI app on the shared core, sharing `apple/KiPassKit` (Swift package) with the iOS app. See [macos/README.md](macos/README.md).
- `ios/` - KiPass for iPhone (iOS 17 and newer): SwiftUI on the same core and `apple/KiPassKit`. See [ios/README.md](ios/README.md).
- `crates/kipass-agent` - read-only command line client and MCP server for AI agents.
- `crates/kdbx` - KDBX 3.1 / 4.x reader and writer (AES-256, ChaCha20, Argon2d/Argon2id, AES-KDF,
  HMAC blocks, protected fields). Unknown XML elements survive a load/save cycle unchanged.
- `crates/kipass-core` - the session API shared by the Android, macOS, iOS and Windows apps: open a database from bytes,
  read groups and entries as JSON, save changes, TOTP, password generator. With the `ffi` feature it exposes the same API
  through UniFFI. Generate the Swift bindings with `cargo run -p kipass-core --features bindgen --bin uniffi-bindgen -- generate --library target/debug/libkipass_core.so --language swift --out-dir <dir>`
  and the C# bindings with `uniffi-bindgen-cs --library target/debug/libkipass_core.so --out-dir <dir>`, after `cargo build -p kipass-core --features bindgen`.

## Safety

Saving writes a temporary file, flushes it, keeps the previous version as `<name>.kdbx.bak`,
and only then replaces the database. Always test with a copy of your real database first.

## License

GNU General Public License, version 2 or (at your option) any later version. See `LICENSE`.
The design and file format follow KeePass 2 by Dominik Reichl, which uses the same license.
KiPass is not affiliated with or endorsed by the KeePass project.
