# KiPass for Android

KiPass opens KeePass 2 password databases (`.kdbx`) on Android 8.0 and newer.
It is the phone companion of [KiPass for Linux](https://github.com/Mourat/kipass) and reads the same files as KeePass 2 for Windows.

[Описание на русском](README.ru.md)

**Work in progress.** There is no release yet.

## What works now

- Opens KDBX 3.1 and 4.x databases with a master password, a key file or both.
- The file can be anywhere: phone storage, Google Drive, TeleDisk or any other app that offers files to Android.
  KiPass keeps the last good copy, still encrypted, so your passwords are there without a connection.
- Groups, quick search, all fields of an entry, one-time codes (TOTP).
- Adds and edits entries: title, user name, password with a generator, website, notes and fields of your own, hidden or not.
- Puts an entry into one or several groups. KeePass on the computer shows the first one as the group and the others as tags. The change goes into the newest version of the file, so changes made on the computer stay.
- A 4-digit PIN of its own, checked as soon as it is typed, instead of the master password, or a fingerprint (Android 11 and newer). After three wrong PINs the master password is needed again.
- Locks one minute after you leave it, after one minute without a touch, and when the screen goes off. All three can be changed.
- Autofill in apps and browsers. KiPass gives a password only after your tap, and asks first if the address in the entry does not fit the app or site.
- Copied passwords are hidden in the system preview and removed from the clipboard after 30 seconds.
- Tells you about a new version, downloads it from GitHub and installs it.
- Material 3 design, light and dark theme.
- English, Russian and French.

## Planned

- Expiry dates, attachments and deleting entries in the app.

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
