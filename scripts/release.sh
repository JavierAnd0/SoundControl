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
# Signed with the local "SoundControl Dev" certificate, not notarized: on another Mac, macOS asks
# to confirm the first launch (Control-click › Open).
gh release create "v$V" "$ZIP" -R JavierAnd0/SoundControl --title "SoundControl $V" --notes "${NOTES:-SoundControl $V}"
