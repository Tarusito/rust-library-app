#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --release --locked
app="target/release/Mi biblioteca.app"
mkdir -p "$app/Contents/MacOS"
cp packaging/Info.plist "$app/Contents/Info.plist"
install -m 755 target/release/rust-library-app "$app/Contents/MacOS/rust-library-app"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
