#!/bin/sh
# Update the installed Offload on this Mac, keeping everything that was set:
# the save folder, camera pairing, licence, cloud destinations, keychain
# passwords and logs all live outside the app and are never touched.
#
# - builds, signs with the stable local identity (sign-local.sh), then
#   replaces /Applications/Offload.app in place: never a fresh install, never
#   the Trash, never `rm` of any Offload.app (AppCleaner's SmartDelete would
#   empty the app data folder; root CLAUDE.md rule 5)
# - the previous build is kept as a zip (the last 3), which SmartDelete ignores
# - asks Offload to quit like Cmd-Q and waits; it never force-quits a copy
set -e
cd "$(dirname "$0")/.."

APP=/Applications/Offload.app
NEW=src-tauri/target/release/bundle/macos/Offload.app
BACKUPS="${OFFLOAD_BACKUPS:-$HOME/Library/Caches/Offload update backups}"

npm run tauri build -- --bundles app
sh scripts/sign-local.sh "$NEW"

# Quit by path and only when running: `tell application "Offload"` would
# launch some copy (even an old backup) when none is running.
running() { pgrep -f "^$APP/Contents/MacOS/offload" >/dev/null; }
if running; then
  echo "asking Offload to quit…"
  osascript -e "if application \"$APP\" is running then tell application \"$APP\" to quit" >/dev/null 2>&1 || true
  i=0
  while running; do
    i=$((i + 1))
    if [ "$i" -gt 30 ]; then
      echo "Offload is still running (a copy in progress?). Quit it, then run this again." >&2
      exit 1
    fi
    sleep 1
  done
fi

if [ -d "$APP" ]; then
  mkdir -p "$BACKUPS"
  old=$(defaults read "$APP/Contents/Info.plist" CFBundleShortVersionString 2>/dev/null || echo unknown)
  ditto -c -k --keepParent "$APP" "$BACKUPS/Offload-$old-$(date +%Y%m%d-%H%M%S).zip"
  # Keep the newest three zips (deleting a zip never triggers SmartDelete).
  ls -1t "$BACKUPS"/Offload-*.zip 2>/dev/null | tail -n +4 | while IFS= read -r z; do rm -f "$z"; done
  rsync -a --delete "$NEW/" "$APP/"
else
  ditto "$NEW" "$APP"
fi

codesign --verify --deep "$APP"
echo "updated $APP to $(defaults read "$APP/Contents/Info.plist" CFBundleShortVersionString); settings kept"
open "$APP"
