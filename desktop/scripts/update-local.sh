#!/bin/sh
# Update the installed Offload on this Mac, keeping everything that was set:
# the save folder, camera pairing, licence, cloud destinations, keychain
# passwords and logs all live outside the app and are never touched.
#
# - builds, signs with the stable local identity (sign-local.sh), then
#   replaces /Applications/Offload.app in place: never a fresh install, never
#   the Trash, never `rm` of any Offload.app (AppCleaner's SmartDelete would
#   empty the app data folder; root CLAUDE.md rule 5)
# - before replacing anything, zips the installed app and the app data folder
#   into ~/.offload/backups (the last 3 of each). Not ~/Library/Caches: clean-up
#   tools, AppCleaner included, empty Caches together with the app's data, so
#   backups there vanished exactly when they were needed (2026-10-27, 2026-11-24)
# - never quits Offload: if it is running (a copy may be going), it stops and
#   asks for it to be quit (root CLAUDE.md rule 4)
set -e
cd "$(dirname "$0")/.."

APP=/Applications/Offload.app
NEW=src-tauri/target/release/bundle/macos/Offload.app
DATA="$HOME/Library/Application Support/app.offload.desktop"
BACKUPS="${OFFLOAD_BACKUPS:-$HOME/.offload/backups}"
OLD_BACKUPS="$HOME/Library/Caches/Offload update backups"

running() { pgrep -f "^$APP/Contents/MacOS/offload" >/dev/null; }
refuse_if_running() {
  if running; then
    echo "Offload is running. Quit it (Cmd-Q), then run this again; it is never quit for you, in case a copy is going." >&2
    exit 1
  fi
}

refuse_if_running
npm run tauri build -- --bundles app
sh scripts/sign-local.sh "$NEW"
refuse_if_running # it may have been opened during the build

mkdir -p "$BACKUPS"
# Bring backups from the old place over once, so they stop living in Caches.
if [ -d "$OLD_BACKUPS" ]; then
  for z in "$OLD_BACKUPS"/*.zip; do [ -f "$z" ] && mv -n "$z" "$BACKUPS/"; done
  rmdir "$OLD_BACKUPS" 2>/dev/null || true
fi

stamp=$(date +%Y%m%d-%H%M%S)
keep_newest_three() { ls -1t "$BACKUPS"/$1 2>/dev/null | tail -n +4 | while IFS= read -r z; do rm -f "$z"; done; }

# The data folder first: it is what a lost app takes with it.
if [ -d "$DATA" ]; then
  ditto -c -k --keepParent "$DATA" "$BACKUPS/Offload-data-$stamp.zip"
  keep_newest_three "Offload-data-*.zip"
  kept="settings kept (backed up to $BACKUPS)"
else
  kept="no app data folder found, so this is a fresh start: choose the save folder and pair the camera again (backups of earlier data, if any, are in $BACKUPS)"
fi

if [ -d "$APP" ]; then
  old=$(defaults read "$APP/Contents/Info.plist" CFBundleShortVersionString 2>/dev/null || echo unknown)
  # Deleting a zip never triggers SmartDelete; deleting an .app would.
  ditto -c -k --keepParent "$APP" "$BACKUPS/Offload-$old-$stamp.zip"
  keep_newest_three "Offload-[0-9u]*.zip"
  rsync -a --delete "$NEW/" "$APP/"
else
  ditto "$NEW" "$APP"
fi

codesign --verify --deep "$APP"
echo "updated $APP to $(defaults read "$APP/Contents/Info.plist" CFBundleShortVersionString); $kept"
open "$APP"
