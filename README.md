# KiPass

[Русская версия](README.ru.md)

![KiPass main window](docs/screenshots/main.png)

KiPass is a copy of the Windows password manager [KeePass 2](https://keepass.info) for Linux.
It has the same windows, menus, icons and keyboard shortcuts as KeePass 2, and it opens and saves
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

Mark a group as "Open to AI agents" in its settings. KiPass then makes an agents' code and, on
every save, writes `<name>.agents.kdbx` next to the database: a copy of only the marked groups,
without history, locked with that code. Agents never get the master password or the other groups.

On the machine where an agent works (a server without a screen is fine), `kipass-agent` reads that
copy, read only. It opens the file again for every request, so a synced folder can hand over the
newest version, and it writes every request to a journal.

```bash
cargo build --release -p kipass-agent
# Windows and macOS builds from Linux: cargo install cargo-zigbuild, then
# cargo zigbuild --release -p kipass-agent --target x86_64-pc-windows-gnu (or aarch64-apple-darwin)
kipass-agent setup /path/to/name.agents.kdbx   # asks for the agents' code once
kipass-agent list                              # what agents may read
kipass-agent get "GitHub token"                # the password; or: get NAME FIELD
kipass-agent env "OpenAI"                      # the entry's own fields as shell variables
kipass-agent ssh "Servers/prod" -- uptime      # connect with the entry's key; the key is not shown
kipass-agent log                               # who took what, and when
kipass-agent mcp                               # MCP server for Claude Code, Codex and others
```

An SSH entry has a private key in a field named `SSH Key` or as an attached file, the server in
`Host` or the URL (`ssh://host:port`), optionally `Port`, and the login as the user name.

## Crates

- `crates/kipass` - the GTK4 application. Menu structure, icons and texts come from KeePass 2 and its official Russian and French translations.
- `windows/` - KiPass for Windows 10 and 11: a native WinUI 3 app (C#) on the shared core. See [windows/README.md](windows/README.md).
- `macos/` - KiPass for macOS 13 and newer: a native SwiftUI app on the shared core, sharing `apple/KiPassKit` (Swift package) with the coming iOS app. See [macos/README.md](macos/README.md).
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
