#!/usr/bin/env bash
# True Native macOS Desktop App Packager & Installer for RattleDoc.app (Apple Silicon & Intel).
# ZERO localhost · ZERO browser tab · ZERO TCP port · ZERO Docker · ZERO Python!
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd -P)"
APP_DEST="/Applications/RattleDoc.app"
CREATE_DESKTOP_ALIAS=1
OPEN_APP=1
UNIVERSAL=0
PREBUILT_BIN=""

for arg in "$@"; do
  case "$arg" in
    --no-desktop) CREATE_DESKTOP_ALIAS=0 ;;
    --no-open) OPEN_APP=0 ;;
    --universal) UNIVERSAL=1 ;;
    --dest=*) APP_DEST="${arg#--dest=}" ;;
    --bin=*) PREBUILT_BIN="${arg#--bin=}" ;;
    --help|-h)
      echo "Usage: bash macos/install-macos.sh [--no-desktop] [--no-open] [--universal] [--dest=/Applications/RattleDoc.app] [--bin=/path/to/rattledoc]"
      exit 0
      ;;
  esac
done

echo "==> Packaging true native macOS RattleDoc.app (Zero Localhost, Zero Docker) to $APP_DEST"

NATIVE_BIN=""
if [[ -n "$PREBUILT_BIN" && -x "$PREBUILT_BIN" ]]; then
  NATIVE_BIN="$PREBUILT_BIN"
elif command -v cargo >/dev/null 2>&1; then
  echo "==> Compiling native O3 engine from verified Rattle core (rust-engine/)…"
  if command -v python3 >/dev/null 2>&1 && [[ -f "$REPO_ROOT/tools/rattle_to_rust.py" ]]; then
    python3 "$REPO_ROOT/tools/rattle_to_rust.py" >/dev/null
  fi
  cargo build --release --manifest-path "$REPO_ROOT/rust-engine/Cargo.toml"
  NATIVE_BIN="$REPO_ROOT/rust-engine/target/release/rattledoc"
else
  echo "error: Rust toolchain (cargo) not found and no --bin supplied." >&2
  echo "Download the ready-to-use RattleDoc-macOS-Universal.dmg from GitHub Releases." >&2
  exit 1
fi

rm -rf "$APP_DEST"
mkdir -p "$APP_DEST/Contents/MacOS" "$APP_DEST/Contents/Resources"

# 1. Custom blue macOS .icns app icon
cp "$REPO_ROOT/assets/icon/RattleDoc.icns" "$APP_DEST/Contents/Resources/RattleDoc.icns"

# 2. Bundle native zero-dependency engine binary
cp "$NATIVE_BIN" "$APP_DEST/Contents/MacOS/rattledoc-bin"
chmod +x "$APP_DEST/Contents/MacOS/rattledoc-bin"
echo "==> Bundled native engine ($(du -h "$NATIVE_BIN" | awk '{print $1}'))"

# 3. Compile native Swift Liquid Glass desktop host (single-arch or Universal arm64+x86_64)
if [[ "$(uname -s)" == "Darwin" ]]; then
  if ! command -v swiftc >/dev/null 2>&1; then
    echo "error: swiftc (Xcode Command Line Tools) is required." >&2
    exit 1
  fi
  if [[ "$UNIVERSAL" -eq 1 ]]; then
    echo "==> Compiling Universal Swift host (arm64 + x86_64)…"
    TMP_SWIFT="$(mktemp -d)"
    swiftc -O -target arm64-apple-macos12.0 -framework Cocoa -framework WebKit \
      "$REPO_ROOT/macos/RattleDocHost.swift" -o "$TMP_SWIFT/RattleDoc-arm64"
    swiftc -O -target x86_64-apple-macos12.0 -framework Cocoa -framework WebKit \
      "$REPO_ROOT/macos/RattleDocHost.swift" -o "$TMP_SWIFT/RattleDoc-x64"
    lipo -create "$TMP_SWIFT/RattleDoc-arm64" "$TMP_SWIFT/RattleDoc-x64" -output "$APP_DEST/Contents/MacOS/RattleDoc"
    rm -rf "$TMP_SWIFT"
  else
    echo "==> Compiling native Swift host…"
    swiftc -O -framework Cocoa -framework WebKit \
      "$REPO_ROOT/macos/RattleDocHost.swift" -o "$APP_DEST/Contents/MacOS/RattleDoc"
  fi
  chmod +x "$APP_DEST/Contents/MacOS/RattleDoc"
else
  cp "$NATIVE_BIN" "$APP_DEST/Contents/MacOS/RattleDoc"
  chmod +x "$APP_DEST/Contents/MacOS/RattleDoc"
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
  <string>dev.codejunkie99.rattledoc</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>RattleDoc</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>1.1.0</string>
  <key>CFBundleVersion</key>
  <string>2</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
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
  mkdir -p "$HOME/.local/bin"
  ln -sfn "$APP_DEST/Contents/MacOS/rattledoc-bin" "$HOME/.local/bin/rattle-doc"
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
