#!/bin/sh
# Copies the sources the Mac build needs to the build machine (default: ssh host "macbook", folder ~/dev/kipass).
set -eu
cd "$(dirname "$0")/../.."
HOST="${1:-macbook}"
tar --exclude=target --exclude=.build --exclude=build --exclude=Generated --exclude="*.xcodeproj" -czf - Cargo.toml Cargo.lock crates apple macos ios \
    | ssh "$HOST" 'mkdir -p ~/dev/kipass && cd ~/dev/kipass && tar xzf -'
