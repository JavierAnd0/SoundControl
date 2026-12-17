#!/bin/sh
# Builds target/SoundControl.app. macOS grants "System Audio Recording" to the app bundle,
# so test Mac audio processing with the bundle, not `cargo run`.
set -e
cd "$(dirname "$0")/.."
cargo build --release
APP=target/SoundControl.app
mkdir -p "$APP/Contents/MacOS"
cp bundle/Info.plist "$APP/Contents/Info.plist"
cp target/release/soundcontrol "$APP/Contents/MacOS/soundcontrol"
# Documents is synced, so Finder/File Provider attributes get attached; codesign refuses them.
xattr -cr "$APP" 2>/dev/null || true
# The local "SoundControl Dev" certificate (login keychain) keeps the same identity across
# rebuilds, so macOS remembers its permissions. Without it, ad hoc: every rebuild is new to
# macOS and it asks for System Audio Recording again.
if security find-identity -p codesigning | grep -q '"SoundControl Dev"'; then
  codesign --force --sign "SoundControl Dev" "$APP"
else
  echo "note: no 'SoundControl Dev' certificate; signing ad hoc (macOS will ask for permissions again)" >&2
  codesign --force --sign - "$APP"
fi
echo "$APP"
