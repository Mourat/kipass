# KiPass for Android and iPhone

English · [Русский](mobile.ru.md) · [Français](mobile.fr.md) · [Main page](../README.md)

KiPass opens and saves KeePass databases (`.kdbx`, KDBX 3.1 and 4.x) on your phone. It reads the same files as KeePass and KiPass on the computer.

## What it does

- Opens a database with a master password, a key file, or both.
- Several databases open at the same time, with a switcher.
- Quick unlock with one PIN for all databases (4 digits). Android also has a fingerprint, iPhone has Face ID or Touch ID.
  After three wrong PINs the app asks for the master password.
- Entries and groups: search, password generator, copy (the copied password leaves the clipboard after 30 seconds), icons, your own fields.
- One-time codes (TOTP). Add a code by QR scan, or import all accounts from Google Authenticator with its export QR code.
- Attachments, history of an entry, recycle bin.
- Backup copies in a folder you choose.
- Agents' database: create it in the app. See [Access for AI agents](agents.md).
- Autofill in apps and browsers: Android only. KiPass gives a password only after your tap.
  The iPhone app has no autofill yet.
- Updates: the Android build from GitHub checks the releases of this repository, downloads the new version and installs it.
  The Google Play build has no updater and does not use the Internet. iPhone has no updater: updates will come from the App Store.

## Where the database lives

The file can be in any folder that the system file picker can open: the phone storage, iCloud Drive, Google Drive, Teledisk or another cloud app.
KiPass writes changes into the file in place, so the cloud app syncs it as usual.
On the iPhone the app gets access to the one file you picked, not to its folder, so it writes in place and makes no `.bak` next to it.
Set a backup folder in the settings: it is your safety net.

## Install

### Android

Android 8.0 or newer.

1. On the [Releases](https://github.com/Mourat/kipass/releases) page (tag `android-vX.Y.Z`), download `KiPass-X.Y.Z.apk`.
2. Open the file. Android asks you to allow installing from this source: allow it.
3. Chrome needs one more step for autofill. In KiPass open Settings, Autofill, "Turn on in Chrome", and choose "Autofill using another service".

Google Play: coming.

### iPhone

iOS 17 or newer. For now you build the app from source on a Mac with Xcode and put it on your phone. The App Store comes later.
The steps are in [ios/README.md](../ios/README.md).

## Build from source

- Android: see [android/README.md](../android/README.md). The build for GitHub is `cd android && ./gradlew :app:assembleGithubRelease`. It needs JDK 21.
- iPhone: see [ios/README.md](../ios/README.md).
