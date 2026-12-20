#!/bin/sh
# Builds the Rust core for the iPhone and the simulator and packs the static libraries into an XCFramework.
# Also writes the Swift bindings (apple/tools/bindings.sh). Run on the Mac. Usage: ios/tools/core.sh
set -eu
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
export PATH="$HOME/.cargo/bin:$PATH"
export IPHONEOS_DEPLOYMENT_TARGET=17.0

apple/tools/bindings.sh
for t in aarch64-apple-ios aarch64-apple-ios-sim; do
    cargo build --release -p kipass-core --features ffi --lib --target "$t"
done
rm -rf ios/build/KiPassCore.xcframework
mkdir -p ios/build
xcodebuild -create-xcframework \
    -library target/aarch64-apple-ios/release/libkipass_core.a \
    -library target/aarch64-apple-ios-sim/release/libkipass_core.a \
    -output ios/build/KiPassCore.xcframework
