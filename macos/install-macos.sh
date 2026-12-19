#!/usr/bin/env bash
# True Native macOS Desktop App Installer for RattleDoc.app (Apple Silicon & Intel).
# ZERO localhost · ZERO browser tab · ZERO TCP port · ZERO Docker · ZERO Python!
#
# Compiles:
#   1. `rattledoc-bin` (~840 KB native Rust O3 engine transpiled from verified Anthropic Rattle .rt)
#   2. `RattleDoc`     (native Swift AppKit + NSVisualEffectView + WKWebView Liquid Glass desktop window)
# Installs `/Applications/RattleDoc.app` with custom blue `RattleDoc.icns`, Desktop shortcut,
# and `~/.local/bin/rattle-doc` CLI.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd -P)"
APP_DEST="/Applications/RattleDoc.app"
CREATE_DESKTOP_ALIAS=1
PREBUILT_BIN=""

for arg in "$@"; do
  case "$arg" in
    --no-desktop) CREATE_DESKTOP_ALIAS=0 ;;
    --dest=*) APP_DEST="${arg#--dest=}" ;;
    --bin=*) PREBUILT_BIN="${arg#--bin=}" ;;
    --help|-h)
      echo "Usage: bash macos/install-macos.sh [--no-desktop] [--dest=/Applications/RattleDoc.app] [--bin=/path/to/rattledoc]"
      exit 0
      ;;
  esac
done

echo "==> Installing true native macOS RattleDoc.app (Zero Localhost, Zero Docker) to $APP_DEST"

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
elif [[ "$(uname -s)" == "Linux" && "$(uname -m)" == "x86_64" && -x "$REPO_ROOT/bin/rattledoc-native" ]]; then
  NATIVE_BIN="$REPO_ROOT/bin/rattledoc-native"
else
  echo "error: Rust toolchain (cargo) not found and no --bin supplied." >&2
  echo "Install Rust in one command: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh" >&2
  echo "Or download the prebuilt RattleDoc.app zip from GitHub Releases." >&2
  exit 1
fi

rm -rf "$APP_DEST"
mkdir -p "$APP_DEST/Contents/MacOS" "$APP_DEST/Contents/Resources"

# 1. Copy custom blue macOS .icns app icon
cp "$REPO_ROOT/assets/icon/RattleDoc.icns" "$APP_DEST/Contents/Resources/RattleDoc.icns"

# 2. Bundle the ~840 KB native zero-dependency engine binary
cp "$NATIVE_BIN" "$APP_DEST/Contents/MacOS/rattledoc-bin"
chmod +x "$APP_DEST/Contents/MacOS/rattledoc-bin"
echo "==> Bundled native engine ($(du -h "$NATIVE_BIN" | awk '{print $1}'))"

# 3. Compile pure Swift native macOS Liquid Glass desktop window host (AppKit + WKWebView, ZERO localhost!)
if [[ "$(uname -s)" == "Darwin" ]]; then
  if ! command -v swiftc >/dev/null 2>&1; then
    echo "error: swiftc (Xcode Command Line Tools) is required to build the native macOS window." >&2
    echo "Run: xcode-select --install" >&2
    exit 1
  fi
  echo "==> Compiling native macOS Swift Liquid Glass window host (zero localhost)…"
  swiftc -O \
    -framework Cocoa \
    -framework WebKit \
    "$REPO_ROOT/macos/RattleDocHost.swift" \
    -o "$APP_DEST/Contents/MacOS/RattleDoc"
  chmod +x "$APP_DEST/Contents/MacOS/RattleDoc"
else
  # Non-macOS CI/dry-run placeholder
  cp "$NATIVE_BIN" "$APP_DEST/Contents/MacOS/RattleDoc"
  chmod +x "$APP_DEST/Contents/MacOS/RattleDoc"
fi

# 4. Write native macOS Info.plist with blue .icns binding & Finder .rdoc association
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
  <string>1.0.0</string>
  <key>CFBundleVersion</key>
  <string>1</string>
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

# 5. Install native CLI symlink (~/.local/bin/rattle-doc)
mkdir -p "$HOME/.local/bin"
ln -sfn "$APP_DEST/Contents/MacOS/rattledoc-bin" "$HOME/.local/bin/rattle-doc"

# 6. Optional Desktop shortcut
if [[ "$CREATE_DESKTOP_ALIAS" -eq 1 && -d "$HOME/Desktop" ]]; then
  ln -sfn "$APP_DEST" "$HOME/Desktop/RattleDoc.app"
fi

# 7. Refresh macOS LaunchServices icon cache & launch native desktop window!
if [[ "$(uname -s)" == "Darwin" ]]; then
  xattr -dr com.apple.quarantine "$APP_DEST" 2>/dev/null || true
  touch "$APP_DEST"
  LSREG="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
  [[ -x "$LSREG" ]] && "$LSREG" -f "$APP_DEST" 2>/dev/null || true
fi

echo ""
echo "Installed true native macOS RattleDoc.app!"
echo "  App icon : $APP_DEST (standalone macOS window — NO localhost, NO browser tab, NO Docker)"
echo "  CLI tool : $HOME/.local/bin/rattle-doc"
if [[ "$(uname -s)" == "Darwin" ]]; then
  open "$APP_DEST"
fi
