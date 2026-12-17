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
- Copied passwords are hidden in the system preview and removed from the clipboard.
- Material 3 design with the colours of your phone (Android 12 and newer), light and dark theme.
- English, Russian and French.

## Planned

- Unlock with a KiPass PIN or a fingerprint, automatic lock.
- Autofill in apps and browsers.
- Adding and editing entries.

## Build

You need JDK 17 or newer, the Android SDK (platform 37.1) with the NDK version named in `app/build.gradle.kts`,
and Rust with three targets:

```
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
./gradlew :app:assembleDebug
```

Tests of the database part: `cd core && cargo test`.

- `core` is the Rust library. It uses the database reader of KiPass for Linux and keeps the open database in native memory.
- `app` is the Android app in Kotlin with Jetpack Compose.

## License

GPL-2.0-or-later, see [LICENSE](LICENSE). The icons are [Material Symbols](https://fonts.google.com/icons) by Google, Apache License 2.0.
