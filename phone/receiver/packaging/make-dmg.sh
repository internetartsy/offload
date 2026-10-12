#!/bin/sh
# Wrap dist/<App>.app in a drag-to-install disk image: dist/<App>.dmg.
# macOS only (hdiutil). Called by build.sh; safe to run on its own.
#
#   sh packaging/make-dmg.sh "Offload"
set -eu
cd "$(dirname "$0")/.."
APP="${1:?app name, e.g. Offload}"
[ -d "dist/$APP.app" ] || { echo "dist/$APP.app not found; build first"; exit 1; }

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
cp -R "dist/$APP.app" "$STAGE/"
ln -s /Applications "$STAGE/Applications"   # the drag target people expect

OUT="dist/$(echo "$APP" | tr ' ' '-').dmg"   # no spaces: download links stay stable
rm -f "$OUT"
hdiutil create -volname "$APP" -srcfolder "$STAGE" -ov -format UDZO "$OUT" >/dev/null
echo "$OUT"
