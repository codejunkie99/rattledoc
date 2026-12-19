#!/usr/bin/env bash
# Pure Native GPU macOS Desktop App Packager & Installer for RattleDoc.app (Apple Silicon & Intel).
# Built with anomalyco/rune (Metal GPU + NSGlassEffectView Liquid Glass) over the verified Rattle/Rust engine.
# ZERO WKWebView · ZERO Electron · ZERO localhost · ZERO Docker · ZERO Python!
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd -P)"
APP_DEST="/Applications/RattleDoc.app"
CREATE_DESKTOP_ALIAS=1
OPEN_APP=1
PREBUILT_APP_BIN=""
PREBUILT_CLI_BIN=""

for arg in "$@"; do
  case "$arg" in
    --no-desktop) CREATE_DESKTOP_ALIAS=0 ;;
    --no-open) OPEN_APP=0 ;;
    --universal) ;; # accepted for CLI compatibility
    --dest=*) APP_DEST="${arg#--dest=}" ;;
    --app-bin=*) PREBUILT_APP_BIN="${arg#--app-bin=}" ;;
    --bin=*) PREBUILT_CLI_BIN="${arg#--bin=}" ;;
    --help|-h)
      echo "Usage: bash macos/install-macos.sh [--no-desktop] [--no-open] [--dest=/Applications/RattleDoc.app] [--app-bin=/path/to/RattleDoc] [--bin=/path/to/rattledoc]"
      exit 0
      ;;
  esac
done

echo "==> Packaging pure native GPU macOS RattleDoc.app (Rune Metal UI) to $APP_DEST"

APP_BIN=""
if [[ -n "$PREBUILT_APP_BIN" && -x "$PREBUILT_APP_BIN" ]]; then
  APP_BIN="$PREBUILT_APP_BIN"
elif command -v cargo >/dev/null 2>&1; then
  echo "==> Compiling native GPU Rune desktop app (rune-app/)…"
  if command -v python3 >/dev/null 2>&1 && [[ -f "$REPO_ROOT/tools/rattle_to_rust.py" ]]; then
    python3 "$REPO_ROOT/tools/rattle_to_rust.py" >/dev/null
  fi
  cargo build --release --manifest-path "$REPO_ROOT/rune-app/Cargo.toml"
  APP_BIN="$REPO_ROOT/rune-app/target/release/RattleDoc"
else
  echo "error: Rust toolchain (cargo) not found and no --app-bin supplied." >&2
  echo "Download the ready-to-use RattleDoc-macOS-Universal.dmg from GitHub Releases." >&2
  exit 1
fi

rm -rf "$APP_DEST"
mkdir -p "$APP_DEST/Contents/MacOS" "$APP_DEST/Contents/Resources"

# 1. Custom blue macOS .icns app icon
cp "$REPO_ROOT/assets/icon/RattleDoc.icns" "$APP_DEST/Contents/Resources/RattleDoc.icns"

# 2. Pure native GPU Rune binary as the main macOS executable (zero WKWebView, zero Swift host)
cp "$APP_BIN" "$APP_DEST/Contents/MacOS/RattleDoc"
chmod +x "$APP_DEST/Contents/MacOS/RattleDoc"
echo "==> Bundled native Rune GPU app ($(du -h "$APP_BIN" | awk '{print $1}'))"

# 3. Optional bundled 1 MB zero-dep CLI binary for terminal / AI agent pipelines
if [[ -n "$PREBUILT_CLI_BIN" && -x "$PREBUILT_CLI_BIN" ]]; then
  cp "$PREBUILT_CLI_BIN" "$APP_DEST/Contents/MacOS/rattledoc-cli"
  chmod +x "$APP_DEST/Contents/MacOS/rattledoc-cli"
  echo "==> Bundled zero-dep CLI engine ($(du -h "$PREBUILT_CLI_BIN" | awk '{print $1}'))"
fi

# 4. Native Info.plist with blue .icns & .rdoc association
cat > "$APP_DEST/Contents/Info.plist" << 'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleDisplayName</key>
  <string>RattleDoc</string>
  <key>CFBundleExecutable</key>
  <string>RattleDoc</string>
  <key>CFBundleIconFile</key>
  <string>RattleDoc</string>
  <key>CFBundleIdentifier</key>
  <string>dev.rattledoc.studio</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>RattleDoc</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>2.0.0</string>
  <key>CFBundleVersion</key>
  <string>5</string>
  <key>LSMinimumSystemVersion</key>
  <string>13.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSPrincipalClass</key>
  <string>NSApplication</string>
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeExtensions</key>
      <array>
        <string>rdoc</string>
      </array>
      <key>CFBundleTypeName</key>
      <string>RattleDoc Document</string>
      <key>CFBundleTypeRole</key>
      <string>Editor</string>
    </dict>
  </array>
</dict>
</plist>
PLIST

# 5. Ad-hoc sign the app bundle on macOS so Apple Silicon launches cleanly
if [[ "$(uname -s)" == "Darwin" ]]; then
  codesign --force --deep --sign - "$APP_DEST" 2>/dev/null || true
fi

# 6. Optional local CLI & Desktop alias (skip in CI)
if [[ -z "${CI:-}" ]]; then
  if [[ -x "$APP_DEST/Contents/MacOS/rattledoc-cli" ]]; then
    mkdir -p "$HOME/.local/bin"
    ln -sfn "$APP_DEST/Contents/MacOS/rattledoc-cli" "$HOME/.local/bin/rattle-doc"
  fi
  if [[ "$CREATE_DESKTOP_ALIAS" -eq 1 && -d "$HOME/Desktop" ]]; then
    ln -sfn "$APP_DEST" "$HOME/Desktop/RattleDoc.app"
  fi
fi

if [[ "$(uname -s)" == "Darwin" && -z "${CI:-}" ]]; then
  xattr -dr com.apple.quarantine "$APP_DEST" 2>/dev/null || true
  touch "$APP_DEST"
  LSREG="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
  [[ -x "$LSREG" ]] && "$LSREG" -f "$APP_DEST" 2>/dev/null || true
  if [[ "$OPEN_APP" -eq 1 ]]; then
    open "$APP_DEST"
  fi
fi

echo "==> Done: $APP_DEST"
