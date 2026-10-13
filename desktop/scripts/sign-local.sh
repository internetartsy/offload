#!/bin/sh
# Re-sign a local build with a stable identity so macOS keeps its Bluetooth
# and Local Network permissions across rebuilds (ad-hoc signatures change
# every build, and macOS then asks again). Uses the self-signed
# "Offload Local Dev" certificate in the login keychain when it exists;
# without it the build stays ad-hoc signed. CI never needs this.
set -e
APP="${1:-src-tauri/target/release/bundle/macos/Offload.app}"
if security find-identity -p codesigning 2>/dev/null | grep -q '"Offload Local Dev"'; then
  codesign --force --deep -s "Offload Local Dev" "$APP"
  echo "signed $APP as Offload Local Dev"
else
  echo "no \"Offload Local Dev\" certificate; $APP stays ad-hoc signed"
fi
# Keep the build output out of Launch Services, so Spotlight, Launchpad and
# "Open With" only list the installed /Applications/Offload.app.
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -u "$APP" 2>/dev/null || true
