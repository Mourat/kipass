# KiPass for Android

KiPass opens KeePass 2 password databases (`.kdbx`) on Android 8.0 and newer.
It is the phone companion of [KiPass for Linux](https://github.com/Mourat/kipass) and reads the same files as KeePass 2 for Windows.

[Описание на русском](README.ru.md)

**Work in progress.** There is no release yet.

## What works now

- Opens KDBX 3.1 and 4.x databases with a master password, a key file or both.
- The file can be anywhere: phone storage, Google Drive, TeleDisk or any other app that offers files to Android.
  KiPass keeps the last good copy, still encrypted, so your passwords are there without a connection.
- Groups, quick search, all fields of an entry.
- One-time codes (TOTP), as in Google Authenticator: a list of all codes, a QR code or a key adds them to an entry, and the export QR codes of Google Authenticator move all accounts in at once.
- Adds, edits and deletes entries: title, user name, password with a generator, website, notes, icon, expiry date, attachments and fields of your own. Deleted entries go to the recycle bin of the database.
- Adds, renames and deletes groups.
- Icons by meaning for groups and entries: banks, shopping, mail, work, travel, health and more. The database keeps the picture of the icon, so KeePass on the computer shows it too.
- Password generator: length, character sets, no look-alike characters, no repeats. The strength of every password is shown in bits.
- History of an entry: every save keeps the old version, and an old version can be put back.
- Recycle bin and expired entries in the side menu. Entries come back out of the bin into any group, or the bin is emptied.
- Copies of entries, a new master password, new databases.
- Backup copies: before each change, a copy of the database goes into a folder you choose. The last 10 stay.
- Puts an entry into one or several groups. KeePass on the computer shows the first one as the group and the others as tags. The change goes into the newest version of the file, so changes made on the computer stay.
- A 4-digit PIN of its own, checked as soon as it is typed, instead of the master password, or a fingerprint (Android 11 and newer). After three wrong PINs the master password is needed again.
- Locks one minute after you leave it, after one minute without a touch, and when the screen goes off. All three can be changed.
- Autofill in apps and browsers. KiPass gives a password only after your tap, and asks first if the address in the entry does not fit the app or site.
- Copied passwords are hidden in the system preview and removed from the clipboard after 30 seconds.
- Tells you about a new version, downloads it from GitHub and installs it.
- Material 3 design, light and dark theme.
- English, Russian and French.

## Autofill in Chrome

Chrome has a switch of its own. In KiPass open Settings, Autofill, "Turn on in Chrome", and choose "Autofill using another service".

## Permissions

KiPass uses the Internet only for updates from GitHub; you can turn the daily check off. It sends nothing about you or your database.

## Build

You need JDK 17 or newer, the Android SDK (platform 37.1) with the NDK version named in `app/build.gradle.kts`,
and Rust with three targets:

```
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
./gradlew :app:assembleDebug
```

Tests: `cd core && cargo test` and `./gradlew :app:testDebugUnitTest`.

- `core` is the Rust library. It uses the database reader of KiPass for Linux and keeps the open database in native memory.
- `app` is the Android app in Kotlin with Jetpack Compose.

## License

GPL-2.0-or-later, see [LICENSE](LICENSE). The icons are [Material Symbols](https://fonts.google.com/icons) by Google, Apache License 2.0.
