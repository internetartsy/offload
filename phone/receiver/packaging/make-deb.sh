#!/bin/sh
# Package dist/<App>/ (the PyInstaller folder) as an Ubuntu/Debian .deb:
#   /opt/<id>/...                      the app
#   /usr/bin/<id>                      a launcher on PATH
#   /usr/share/applications/<id>.desktop   the Applications-menu entry
#
#   sh packaging/make-deb.sh "Offload" offload "Copy footage straight from your DJI Osmo camera" "bluez"
#
# Linux only (dpkg-deb). Called by build.sh; safe to run on its own.
set -eu
cd "$(dirname "$0")/.."
APP="${1:?app name, e.g. Offload}"
ID="${2:?package id, e.g. offload}"
SUMMARY="${3:?one-line summary}"
RECOMMENDS="${4:-}"
VERSION="$(cat VERSION)"
case "$(uname -m)" in
    x86_64) ARCH=amd64 ;;
    aarch64|arm64) ARCH=arm64 ;;
    *) ARCH="$(uname -m)" ;;
esac
[ -x "dist/$APP/$APP" ] || { echo "dist/$APP/$APP not found; build first"; exit 1; }

ROOT="$(mktemp -d)"
trap 'rm -rf "$ROOT"' EXIT
mkdir -p "$ROOT/DEBIAN" "$ROOT/opt/$ID" "$ROOT/usr/bin" "$ROOT/usr/share/applications"
cp -R "dist/$APP/." "$ROOT/opt/$ID/"

printf '#!/bin/sh\nexec "/opt/%s/%s" "$@"\n' "$ID" "$APP" > "$ROOT/usr/bin/$ID"
chmod 755 "$ROOT/usr/bin/$ID"

{
    echo "[Desktop Entry]"
    echo "Type=Application"
    echo "Name=$APP"
    echo "Comment=$SUMMARY"
    echo "Exec=/usr/bin/$ID"
    echo "Terminal=false"
    echo "Categories=AudioVideo;Video;Utility;"
} > "$ROOT/usr/share/applications/$ID.desktop"

{
    echo "Package: $ID"
    echo "Version: $VERSION"
    echo "Architecture: $ARCH"
    echo "Maintainer: Offload <noreply@offload.local>"
    echo "Section: video"
    echo "Priority: optional"
    echo "Depends: libgtk-3-0, libwebkit2gtk-4.1-0"
    [ -n "$RECOMMENDS" ] && echo "Recommends: $RECOMMENDS"
    echo "Description: $SUMMARY"
    echo " $APP for Ubuntu. Local network only: nothing goes to the cloud."
} > "$ROOT/DEBIAN/control"

OUT="dist/${ID}_${VERSION}_${ARCH}.deb"
dpkg-deb --root-owner-group --build "$ROOT" "$OUT" >/dev/null
echo "$OUT"
