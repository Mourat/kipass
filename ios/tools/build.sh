#!/bin/sh
# Builds KiPass for the iPhone simulator and for a device. Run on the Mac, after ios/tools/core.sh.
# Usage: ios/tools/build.sh [simulator|device|unsigned]   For a device, DEVELOPMENT_TEAM must be set (your Apple developer team id).
set -eu
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT/ios"
GEN="${XCODEGEN:-$HOME/dev/tools/xcodegen/bin/xcodegen}"
mkdir -p build Resources/Assets.xcassets/AppIcon.appiconset
sips -z 1024 1024 ../macos/Resources/AppIcon.png --out Resources/Assets.xcassets/AppIcon.appiconset/AppIcon.png >/dev/null
"$GEN" generate --quiet
case "${1:-simulator}" in
simulator)
    xcodebuild -project KiPass.xcodeproj -scheme KiPass -configuration Debug -sdk iphonesimulator \
        -destination 'generic/platform=iOS Simulator' -derivedDataPath build/dd ARCHS=arm64 CODE_SIGNING_ALLOWED=NO build
    ;;
device)
    xcodebuild -project KiPass.xcodeproj -scheme KiPass -configuration Release -sdk iphoneos \
        -destination 'generic/platform=iOS' -derivedDataPath build/dd -allowProvisioningUpdates \
        DEVELOPMENT_TEAM="${DEVELOPMENT_TEAM:?set DEVELOPMENT_TEAM}" build
    ;;
unsigned)
    # Compiles and links for a device without a profile; Xcode signs it later (see README.md).
    xcodebuild -project KiPass.xcodeproj -scheme KiPass -configuration Release -sdk iphoneos \
        -destination 'generic/platform=iOS' -derivedDataPath build/dd CODE_SIGNING_ALLOWED=NO build
    ;;
esac
