#!/bin/sh
# Wrap the built Offload.app in a drag-to-install disk image with hdiutil.
# Tauri's own DMG step arranges the window through Finder (AppleScript),
# which macOS blocks without automation permission; this needs nothing extra.
# Same approach as desktop/packaging/make-dmg.sh.
#
#   npm run package        (tauri build, then this)
set -eu
cd "$(dirname "$0")/.."
BUNDLE="src-tauri/target/release/bundle"
APP="$BUNDLE/macos/Offload.app"
[ -d "$APP" ] || { echo "$APP not found; run npm run tauri build first"; exit 1; }
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' src-tauri/Cargo.toml | head -1)"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"   # the drag target people expect

mkdir -p "$BUNDLE/dmg"
OUT="$BUNDLE/dmg/Offload-$VERSION.dmg"
rm -f "$OUT"
hdiutil create -volname "Offload" -srcfolder "$STAGE" -ov -format UDZO "$OUT" >/dev/null
echo "$OUT"
