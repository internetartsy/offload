#!/bin/sh
# One-command setup for macOS and Ubuntu.
#
#   sh install.sh
#
# Idempotent: safe to re-run. Creates ./venv if needed, installs everything
# from requirements.txt, then tells you how to start.
set -eu

cd "$(dirname "$0")"

need() {
    if ! command -v "$1" >/dev/null 2>&1; then
        echo "missing: $1" >&2
        return 1
    fi
}

OS="$(uname -s)"

if ! need python3; then
    case "$OS" in
        Darwin) echo "install Python 3.11+ from https://www.python.org/downloads/ or: brew install python" >&2 ;;
        Linux)  echo "try: sudo apt update && sudo apt install -y python3 python3-venv python3-pip" >&2 ;;
    esac
    exit 1
fi

PYVER="$(python3 -c 'import sys; print(f"{sys.version_info.major}.{sys.version_info.minor}")')"
echo "python $PYVER"

if [ "$OS" = "Linux" ] && ! python3 -c 'import venv' 2>/dev/null; then
    echo "python3-venv is missing. try:" >&2
    echo "  sudo apt update && sudo apt install -y python3-venv" >&2
    exit 1
fi

if [ ! -d venv ]; then
    echo "creating ./venv"
    python3 -m venv venv
fi

# shellcheck disable=SC1091
. ./venv/bin/activate

echo "installing dependencies (this takes a minute the first time)"
pip install -q -r requirements.txt

echo
echo "Done. Start it with:"
echo "  ./venv/bin/python desktop.py   # the app window"
echo "  ./venv/bin/python app.py       # terminal only"
echo
echo "Optional extras:"
# Shared by V1 Desktop and V2's receiver; only V1 uses Bluetooth.
USES_BLUETOOTH=no
grep -qi '^bleak' requirements.txt && USES_BLUETOOTH=yes
case "$OS" in
    Linux)
        [ "$USES_BLUETOOTH" = yes ] && echo "  Bluetooth needs BlueZ:  sudo apt install -y bluez"
        echo "  Without a system webview the app opens your browser instead —"
        echo "  everything still works, there is just no native window."
        ;;
    Darwin)
        [ "$USES_BLUETOOTH" = yes ] && echo "  Bluetooth needs permission: System Settings -> Privacy & Security -> Bluetooth"
        ;;
esac