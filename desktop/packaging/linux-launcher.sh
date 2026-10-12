#!/bin/sh
# Add Offload to the Ubuntu Applications menu (per user, no sudo).
# Run once after building, from the folder that holds this app:
#
#   sh packaging/linux-launcher.sh
set -eu
cd "$(dirname "$0")/.."
BIN="$(pwd)/dist/Offload/Offload"
[ -x "$BIN" ] || { echo "Build first: ./packaging/build.sh"; exit 1; }
mkdir -p "$HOME/.local/share/applications"
FILE="$HOME/.local/share/applications/offload.desktop"
{
    echo "[Desktop Entry]"
    echo "Type=Application"
    echo "Name=Offload"
    echo "Comment=Copy footage straight from your DJI Osmo camera"
    echo "Exec=\"$BIN\""
    echo "Terminal=false"
    echo "Categories=AudioVideo;Video;Utility;"
} > "$FILE"
echo "Added Offload to the Applications menu."
