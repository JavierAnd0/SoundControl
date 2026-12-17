#!/bin/sh
# Publishes the current build as GitHub release v<version in Cargo.toml>, which Settings › General ›
# Software Update finds. Needs `gh` logged in and the code pushed (a release tags a commit).
# NOTES="what changed" ./scripts/release.sh
set -e
cd "$(dirname "$0")/.."
V=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
./scripts/bundle.sh
ZIP="target/SoundControl-$V.zip"
rm -f "$ZIP"
ditto -c -k --keepParent target/SoundControl.app "$ZIP"
# Signed with the local "SoundControl Dev" certificate, not notarized: on another Mac the first
# launch needs Privacy & Security › Open Anyway (README › Install).
INSTALL="Install: download the zip, move SoundControl.app to Applications and open it. It isn't notarized, so the first time use System Settings › Privacy & Security › Open Anyway (macOS 14: Control-click › Open). Details: https://github.com/JavierAnd0/SoundControl#install"
gh release create "v$V" "$ZIP" -R JavierAnd0/SoundControl --title "SoundControl $V" --notes "${NOTES:-SoundControl $V}

$INSTALL"
