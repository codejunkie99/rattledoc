#!/usr/bin/env bash
# Builds a clean drag-to-Applications macOS .dmg installer for RattleDoc.app.
# Usage: bash macos/build-dmg.sh <path/to/RattleDoc.app> <output.dmg>
set -euo pipefail

if [[ $# -lt 2 ]]; then
  echo "Usage: bash macos/build-dmg.sh <path/to/RattleDoc.app> <output.dmg>" >&2
  exit 1
fi

APP_PATH="$1"
OUT_DMG="$2"

if [[ ! -d "$APP_PATH" ]]; then
  echo "error: app bundle not found: $APP_PATH" >&2
  exit 1
fi

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

cp -R "$APP_PATH" "$STAGE/RattleDoc.app"
ln -s /Applications "$STAGE/Applications"

rm -f "$OUT_DMG"
hdiutil create \
  -volname "RattleDoc" \
  -srcfolder "$STAGE" \
  -ov \
  -format UDZO \
  "$OUT_DMG"

ls -lh "$OUT_DMG"
