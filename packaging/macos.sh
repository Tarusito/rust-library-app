#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --release --locked
app="target/release/Mi biblioteca.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp packaging/Info.plist "$app/Contents/Info.plist"
cp packaging/icon.icns "$app/Contents/Resources/icon.icns"
install -m 755 target/release/rust-library-app "$app/Contents/MacOS/rust-library-app"
codesign --force --sign - "$app"
codesign --verify --strict "$app"

# Disk image with a shortcut to Applications, so installing is a drag.
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cp -R "$app" "$stage/"
ln -s /Applications "$stage/Applications"
hdiutil create -quiet -ov -format UDZO -volname "Mi biblioteca" -srcfolder "$stage" "target/release/Mi-biblioteca.dmg"
