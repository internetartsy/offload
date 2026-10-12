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

# No pipe here: a pipe would report tail's exit status and let a red suite ship.
python -m pytest tests -q -p no:cacheprovider
python -m PyInstaller packaging/receiver.spec --noconfirm --log-level WARN

echo
echo "Built:"
ls -d dist/Offload* 2>/dev/null
