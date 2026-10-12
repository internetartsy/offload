#!/bin/sh
# Shared code is copied, not imported: each folder builds on its own.
# These copies must stay byte-identical. Run after editing any of them.
#
#   sh tools/check-shared.sh
set -u
cd "$(dirname "$0")/.."

# "desktop path|phone/receiver path". Offload carries V2's receiver as a beta
# (desktop/receiver.py is phone/receiver/app.py under another name).
PAIRS="
desktop.py|desktop.py
places.py|places.py
limits.py|limits.py
install.sh|install.sh
install.bat|install.bat
templates/locked.html|templates/locked.html
receiver.py|app.py
tls.py|tls.py
templates/dashboard.html|templates/dashboard.html
templates/send.html|templates/send.html
packaging/make-dmg.sh|packaging/make-dmg.sh
packaging/make-deb.sh|packaging/make-deb.sh
"
status=0
for pair in $PAIRS; do
    a="desktop/${pair%%|*}"
    b="phone/receiver/${pair##*|}"
    if cmp -s "$a" "$b"; then
        echo "  same     $a"
    else
        echo "  DIFFERS  $a vs $b  (edit both, identically)"
        status=1
    fi
done
exit $status
