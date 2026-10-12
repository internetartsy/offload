#!/bin/sh
# Shared code is copied, not imported: V1 and V2 stay fully independent.
# These copies must stay byte-identical. Run after editing any of them.
#
#   sh tools/check-shared.sh
set -u
cd "$(dirname "$0")/.."

SHARED="desktop.py places.py limits.py install.sh install.bat templates/locked.html"
status=0
for f in $SHARED; do
    if cmp -s "desktop/$f" "phone/receiver/$f"; then
        echo "  same     $f"
    else
        echo "  DIFFERS  $f   (desktop/$f vs phone/receiver/$f: edit both, identically)"
        status=1
    fi
done
exit $status
