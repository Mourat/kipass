#!/bin/sh
# Builds KiPass.app and the .dmg on the Mac: the Rust core, its Swift bindings, the Swift app, the bundle, the signature.
# Usage: macos/tools/build.sh   (from anywhere inside the repository)
set -eu
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
export PATH="$HOME/.cargo/bin:$PATH"
export MACOSX_DEPLOYMENT_TARGET=13.0

VERSION=$(cat macos/VERSION)

apple/tools/bindings.sh

cd macos
swift build -c release --arch arm64
BIN="$(swift build -c release --arch arm64 --show-bin-path)/KiPass"

APP=build/KiPass.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/KiPass"
sed "s/@VERSION@/$VERSION/g" Resources/Info.plist > "$APP/Contents/Info.plist"
swift tools/icon.swift Resources/AppIcon.png "$APP/Contents/Resources/AppIcon.icns"

# A self-made certificate keeps the keychain access and window settings across updates; without it, an ad-hoc signature.
# The certificate lives in its own keychain next to the build folder, never in the repository (see README.md).
SIGN="${KIPASS_SIGNING:-$HOME/dev/kipass-signing}"
if [ -f "$SIGN/signing.keychain-db" ]; then
    security unlock-keychain -p "$(cat "$SIGN/pass")" "$SIGN/signing.keychain-db"
    ID=$(security find-identity -p codesigning "$SIGN/signing.keychain-db" | awk '/KiPass Self-Signed/ {print $2; exit}')
    codesign --force --options runtime --entitlements Resources/KiPass.entitlements --keychain "$SIGN/signing.keychain-db" -s "$ID" "$APP"
else
    codesign --force --entitlements Resources/KiPass.entitlements -s - "$APP"
fi
echo "$APP $VERSION"

# The .dmg for releases and the updater: the app and a link to /Applications.
DMG="build/KiPass-$VERSION.dmg"
STAGE=$(mktemp -d)
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
rm -f "$DMG"
hdiutil create -quiet -volname KiPass -srcfolder "$STAGE" -format UDZO "$DMG"
rm -rf "$STAGE"
echo "$DMG"
