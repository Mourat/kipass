# KiPass for macOS

A native Mac app for KeePass databases (`.kdbx`, KDBX 3.1 and 4.x): SwiftUI with a sidebar, an entry list and a detail
pane, the system accent colour, light or dark as in the system. Every database operation runs in the shared Rust core,
`crates/kipass-core`, through its UniFFI Swift bindings. The parts that are not Mac-specific (core wrapper, models, saving,
icons, texts, update check, quick unlock) live in the Swift package `apple/KiPassKit`, so the iPhone app can share them;
this folder holds only the Mac interface.

What it does: opens a database with a master password and/or a key file (recent files, security-scoped bookmarks); unlocks
again with Touch ID or a 4-digit PIN (3 attempts); locks by button, when the app is in the background or its window is
hidden after a delay, when idle, and on sleep or screen lock; lists entries by group, one-time codes, expired entries and the
recycle bin; shows and edits entries (generator, icons, custom fields, attachments, one-time codes, categories, history);
copies to the clipboard and clears it after 30 seconds; keeps backup copies; checks the GitHub releases of this repository
for `macos-vX.Y.Z` updates. Texts are in English, Russian and French and follow the macOS language.

Saving writes a temporary file, keeps the old file as `<name>.kdbx.bak`, then replaces the database. Every change is made
again to the newest bytes of the file, so edits made elsewhere (KeePass, a sync client) are not lost.

## Build

On an Apple Silicon Mac with macOS 13 or newer you need Xcode (or the command line tools) and Rust with the
`aarch64-apple-darwin` target (`rustup`).

```sh
git clone https://github.com/Mourat/kipass ~/dev/kipass
cd ~/dev/kipass
macos/tools/build.sh
```

The script builds the core (`libkipass_core.a`), writes the Swift bindings into `apple/KiPassKit` (they are not committed),
builds the app and writes `macos/build/KiPass.app` and `macos/build/KiPass-<version>.dmg` (the version is in
`macos/VERSION`). The app is signed with the hardened runtime. If a keychain `signing.keychain-db` with a certificate named
"KiPass Self-Signed" and a file `pass` with its password are in `~/dev/kipass-signing` (or `$KIPASS_SIGNING`), that
certificate signs the app, so the Keychain and window settings survive updates; without it the signature is ad-hoc. Make
the certificate once with `openssl` and `security import`; it never goes into the repository. A self-signed app opens
the first time through System Settings > Privacy & Security > Open Anyway.

From another machine, `apple/tools/sync.sh [ssh-host]` copies the sources to `~/dev/kipass` on the Mac.

## Checks

```sh
macos/build/KiPass.app/Contents/MacOS/KiPass --selftest result.txt   # no window
macos/build/KiPass.app/Contents/MacOS/KiPass --shots shots           # every page, light and dark, as PNG
```

`--selftest` creates a test database in a temp folder and runs create, edit, save, reopen, history, recycle bin, backups,
a new master password, the PIN, the release list parser and the generator; it writes `ok ...` or `fail ...`. `--shots`
draws each page in an offscreen window with a made-up demo database, so it works over SSH. Neither touches your own
databases or settings.

## Updates

The app reads the release list of `Mourat/kipass` and takes the newest `macos-vX.Y.Z` release with the asset
`KiPass-X.Y.Z.dmg`. It checks the SHA-256 that GitHub lists for the asset, then a small script swaps the app after it quits.
The Linux "latest" release is never used.

## Texts and icons

`apple/tools/gen.py` writes `Strings.g.swift` and `Icons.g.swift` of KiPassKit from the Android strings and drawables
(and `apple/tools/extra-strings.json`); run it after those change and commit the output.
