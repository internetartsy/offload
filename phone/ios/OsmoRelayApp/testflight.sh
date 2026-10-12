#!/bin/sh
# Archive OsmoRelay for iPhone and upload it to App Store Connect (TestFlight).
#
#   TEAM_ID=ABCDE12345 ./testflight.sh            archive + upload
#   TEAM_ID=ABCDE12345 BUILD=7 ./testflight.sh    with an explicit build number
#
# Needs: Xcode signed in to your Apple account (Settings → Accounts), and the
# app record created once in App Store Connect with the same bundle id.
set -eu
cd "$(dirname "$0")"

: "${TEAM_ID:?Set TEAM_ID to your Apple Developer Team ID (Xcode → Settings → Accounts)}"
BUILD="${BUILD:-$(date +%Y%m%d%H%M)}"   # must increase with every upload

command -v xcodegen >/dev/null || { echo "Install XcodeGen: brew install xcodegen"; exit 1; }
xcodegen --quiet

echo "-> tests"
xcodebuild -project OsmoRelay.xcodeproj -scheme OsmoRelay \
    -destination 'platform=iOS Simulator,name=iPhone 16e' -quiet test

echo "-> archive (build $BUILD)"
xcodebuild -project OsmoRelay.xcodeproj -scheme OsmoRelay -configuration Release \
    -destination 'generic/platform=iOS' -archivePath build/OsmoRelay.xcarchive \
    DEVELOPMENT_TEAM="$TEAM_ID" CURRENT_PROJECT_VERSION="$BUILD" \
    -allowProvisioningUpdates -quiet archive

cat > build/ExportOptions.plist <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>method</key><string>app-store-connect</string>
  <key>destination</key><string>upload</string>
  <key>teamID</key><string>$TEAM_ID</string>
  <key>signingStyle</key><string>automatic</string>
  <key>uploadSymbols</key><true/>
</dict></plist>
EOF

echo "-> upload to App Store Connect"
xcodebuild -exportArchive -archivePath build/OsmoRelay.xcarchive \
    -exportOptionsPlist build/ExportOptions.plist -exportPath build/export \
    -allowProvisioningUpdates

echo "Uploaded build $BUILD. It appears in TestFlight after Apple finishes processing (usually 10-30 min)."
