# KiPass for iPhone

SwiftUI app (iPhone first, iPad works), iOS 17 and later. It opens KeePass databases (`.kdbx`) in place from the Files app
(iCloud Drive, any cloud provider, this iPhone), edits them and saves them back. The logic is in `apple/KiPassKit`, shared with
the Mac app; the Rust core is linked as a static library.

Features: several open databases with a switcher (side menu), master password and key file, Face ID / Touch ID and a 4-digit
PIN (one for all databases), auto-lock, search, categories, entries with copy (the clipboard item expires after 30 seconds),
editing, password generator, one-time codes (QR scan with the camera, Google Authenticator export import), attachments,
history, recycle bin, backups to a folder, new database, agents' database.

Not included: an AutoFill extension and an in-app updater (updates come from the App Store later).

## Build (on a Mac with Xcode)
1. `rustup target add aarch64-apple-ios aarch64-apple-ios-sim`
2. Download the XcodeGen release binary (https://github.com/yonaskolb/XcodeGen/releases) and unpack it to `~/dev/tools/xcodegen`
   (or set `XCODEGEN` to its path).
3. `ios/tools/core.sh` builds the core for the device and the simulator, writes the Swift bindings (not committed) and packs
   `ios/build/KiPassCore.xcframework`.
4. `ios/tools/build.sh simulator` generates `KiPass.xcodeproj` (not committed; the project is described in `project.yml`) and
   builds for the simulator. `ios/tools/build.sh unsigned` builds for a device without signing. `DEVELOPMENT_TEAM=<team id> ios/tools/build.sh device`
   builds a signed app (automatic signing; needs the Apple ID signed in to Xcode in a normal desktop session, not over SSH).

`apple/tools/sync.sh` copies the sources to the Mac (`~/dev/kipass`).

## Checks
- `KiPass --selftest <file>`: the shared self-test (create, edit, history, bin, backups, several databases, one PIN for
  both, agents' database). In the simulator: `xcrun simctl launch --console-pty <device> org.kipass.ios --selftest /tmp/result.txt`.
- `KiPass --demo unlock|list|entry|edit|codes|switcher|settings|agents|bin`: opens a generated demo database with made-up data
  in that state, for screenshots (`xcrun simctl io <device> screenshot file.png`). Give it about 15 seconds.

## Put the app on your iPhone
1. Xcode, Settings, Accounts: sign in with your Apple ID (once).
2. On the iPhone: Settings, Privacy and Security, Developer Mode, on (the phone restarts). Connect the phone with a cable, unlock it and tap Trust.
3. Open `ios/KiPass.xcodeproj` (run `ios/tools/build.sh simulator` once to generate it), select the KiPass target, Signing & Capabilities,
   choose your team, pick your iPhone as the destination and press Run.
   Or from the command line: `DEVELOPMENT_TEAM=<team id> ios/tools/build.sh device`, then
   `xcrun devicectl device install app --device <device id> ios/build/dd/Build/Products/Release-iphoneos/KiPass.app`
   (`xcrun devicectl list devices` shows the id).
4. First start of a developer-signed app: Settings, General, VPN and Device Management, trust your developer certificate.
