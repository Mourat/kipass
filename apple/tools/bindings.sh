#!/bin/sh
# Builds the Rust core for the Mac and writes its Swift bindings into the KiPassKit package.
# Run on the Mac. Usage: apple/tools/bindings.sh   (the repository root is found from this script)
set -eu
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
export PATH="$HOME/.cargo/bin:$PATH"
# The core must not use macOS APIs newer than the app supports.
export MACOSX_DEPLOYMENT_TARGET=13.0

# The debug build keeps the metadata UniFFI reads; the release one is what the app links.
cargo build -p kipass-core --features bindgen --lib
cargo build --release -p kipass-core --features ffi --lib
GEN="$(mktemp -d)"
cargo run --quiet -p kipass-core --features bindgen --bin uniffi-bindgen -- \
    generate --library target/debug/libkipass_core.dylib --language swift --out-dir "$GEN"
KIT=apple/KiPassKit/Sources
cp "$GEN/kipass_coreFFI.h" "$KIT/kipass_coreFFI/"
cp "$GEN/kipass_coreFFI.modulemap" "$KIT/kipass_coreFFI/module.modulemap"
mkdir -p "$KIT/KiPassKit/Generated"
cp "$GEN/kipass_core.swift" "$KIT/KiPassKit/Generated/"
rm -rf "$GEN"
