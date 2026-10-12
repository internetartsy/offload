#!/bin/sh
# One-command build for the V2 receiver (macOS and Linux).
#
#   ./packaging/build.sh          fast dev build (no UPX, reuses cache)
#   ./packaging/build.sh release  small release build (UPX on, clean)
#
# Output: dist/Offload Receiver.app on macOS, dist/Offload Receiver/ elsewhere.
set -eu

cd "$(dirname "$0")/.."

if [ "${1:-}" = "release" ]; then
    echo "-> release build (clean, UPX on)"
    rm -rf build dist
    unset OSMORELAY_NO_UPX
else
    echo "-> fast build (incremental, UPX off)"
    export OSMORELAY_NO_UPX=1
fi

if [ ! -d venv ]; then
    python3 -m venv venv
fi
# shellcheck disable=SC1091
. venv/bin/activate

python -m pip install -q -r requirements.txt

# Ubuntu: the native window needs GTK's Python bindings. Without the system
# dev libraries (see the setup guide) the build still works and the app opens
# in the browser instead.
if [ "$(uname -s)" = "Linux" ]; then
    python -m pip install -q "PyGObject==3.50.0" \
        || echo "-> PyGObject not installed: the app will open in your browser"
fi

# No pipe here: a pipe would report tail's exit status and let a red suite ship.
python -m pytest tests -q -p no:cacheprovider
python -m PyInstaller packaging/receiver.spec --noconfirm --log-level WARN

# What people download: a drag-to-install .dmg on macOS; a .deb (plus a
# plain archive) on Ubuntu.
case "$(uname -s)" in
    Darwin) sh packaging/make-dmg.sh "Offload Receiver" ;;
    Linux)  tar -czf "dist/Offload-Receiver-linux-$(uname -m).tar.gz" -C dist "Offload Receiver"
            sh packaging/make-deb.sh "Offload Receiver" offload-receiver "Receive clips sent from your phone" "" ;;
esac

echo
echo "Built:"
ls -d dist/Offload* 2>/dev/null
