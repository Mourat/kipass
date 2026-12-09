# KiPass

A native Linux password manager that looks and works like [KeePass 2](https://keepass.info),
written in Rust with GTK4. It opens and saves the same `.kdbx` files (KDBX 3.1 and 4.x),
so a database can be shared with KeePass on Windows.

No Mono, no .NET. Works on Wayland.

## Status

Work in progress, stage 1: reading and writing `.kdbx` files, and the main window.

| Stage | What | State |
|-------|------|-------|
| 1 | `.kdbx` read/write, main window, master key prompt | in progress |
| 2 | Entry editor, password generator, search, clipboard auto-clear, lock | planned |
| 3 | Auto-type (Wayland needs its own solution) | planned |

## Crates

- `crates/kdbx` - KDBX 3.1 / 4.x reader and writer (AES-256, ChaCha20, Argon2d/Argon2id, AES-KDF,
  HMAC blocks, protected fields). Unknown XML elements survive a load/save cycle unchanged.

## Safety

Saving writes a temporary file, flushes it, keeps the previous version as `<name>.kdbx.bak`,
and only then replaces the database. Always test with a copy of your real database first.

## License

GNU General Public License, version 2 or (at your option) any later version. See `LICENSE`.
The design and file format follow KeePass 2 by Dominik Reichl, which uses the same license.
KiPass is not affiliated with or endorsed by the KeePass project.
