# KiPass

English · [Русский](README.ru.md) · [Français](README.fr.md)

![KiPass main window](docs/screenshots/main.png)

KiPass is a password manager that works with KeePass databases. It is open source. It opens and saves
the same `.kdbx` files as KeePass 2 (KDBX 3.1 and 4.x), so you can keep one database and use it in KeePass
and in KiPass.

All KiPass programs share one core written in Rust. A database behaves the same way on every system.
The interface is in English, Russian and French and follows the system language.

## Programs

| Program | Systems | Page |
|---|---|---|
| KiPass | Linux, Windows, macOS | [Desktop](docs/desktop.md) |
| KiPass | Android, iPhone | [Mobile](docs/mobile.md) |
| `kipass-agent` | Linux, macOS, Windows | [Access for AI agents](docs/agents.md) |

## Download

All downloads are on the [Releases](https://github.com/Mourat/kipass/releases) page. Each program has its own tag:

| Program | Tag |
|---|---|
| Linux | `vX.Y.Z` |
| Android | `android-vX.Y.Z` |
| Windows | `windows-vX.Y.Z` |
| macOS | `macos-vX.Y.Z` |

- iPhone: build the app from source for now. The App Store comes later. See [Mobile](docs/mobile.md).
- Android on Google Play: coming.

## Privacy

See [docs/PRIVACY.md](docs/PRIVACY.md).

## License

GNU General Public License, version 2 or (at your option) any later version. See `LICENSE`.
The design and file format follow KeePass 2 by Dominik Reichl, which uses the same license.
KiPass is not affiliated with or endorsed by the KeePass project.

## Credits

The icons are Material Symbols by Google (Apache License 2.0). The icon numbers in the database stay the same,
so KeePass still shows its own icons.
