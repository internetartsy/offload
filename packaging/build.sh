#!/bin/sh
# One-command build for macOS and Linux.
#
#   ./packaging/build.sh          fast dev build (no UPX, reuses cache)
#   ./packaging/build.sh release  small release build (UPX on, clean)
#
# Output: dist/OsmoRelay.app on macOS, dist/OsmoRelay/ elsewhere.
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

pip install -q -r requirements.txt
python -m pytest tests -q 2>&1 | tail -2
python -m PyInstaller packaging/osmorelay.spec --noconfirm --log-level WARN

echo
echo "Built:"
ls -d dist/OsmoRelay* 2>/dev/null
du -sh dist/OsmoRelay*