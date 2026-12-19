#!/usr/bin/env bash
# Zero-Docker macOS installer for RattleDoc.app (Apple Silicon & Intel).
# Builds (or bundles) the single ~830 KB native macOS `rattledoc` binary —
# ZERO Docker, ZERO Python, ZERO Chromium required at runtime!
# Installs /Applications/RattleDoc.app with custom blue RattleDoc.icns icon,
# Desktop shortcut, and ~/.local/bin/rattle-doc CLI.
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

echo "==> Installing RattleDoc.app (Zero-Docker Native Edition) to $APP_DEST"

NATIVE_BIN=""
if [[ -n "$PREBUILT_BIN" && -x "$PREBUILT_BIN" ]]; then
  NATIVE_BIN="$PREBUILT_BIN"
elif command -v cargo >/dev/null 2>&1; then
  echo "==> Compiling native O3 binary from verified Rattle core (rust-engine/)…"
  if command -v python3 >/dev/null 2>&1 && [[ -f "$REPO_ROOT/tools/rattle_to_rust.py" ]]; then
    python3 "$REPO_ROOT/tools/rattle_to_rust.py" >/dev/null
  fi
  cargo build --release --manifest-path "$REPO_ROOT/rust-engine/Cargo.toml"
  NATIVE_BIN="$REPO_ROOT/rust-engine/target/release/rattledoc"
elif [[ "$(uname -s)" == "Linux" && "$(uname -m)" == "x86_64" && -x "$REPO_ROOT/bin/rattledoc-native" ]]; then
  NATIVE_BIN="$REPO_ROOT/bin/rattledoc-native"
fi

rm -rf "$APP_DEST"
mkdir -p "$APP_DEST/Contents/MacOS" "$APP_DEST/Contents/Resources/app"

# 1. Copy custom blue macOS .icns app icon
cp "$REPO_ROOT/assets/icon/RattleDoc.icns" "$APP_DEST/Contents/Resources/RattleDoc.icns"

# 2. Bundle native binary (zero Docker / zero Python needed!) or fallback Studio assets
if [[ -n "$NATIVE_BIN" && -x "$NATIVE_BIN" ]]; then
  cp "$NATIVE_BIN" "$APP_DEST/Contents/MacOS/rattledoc-bin"
  chmod +x "$APP_DEST/Contents/MacOS/rattledoc-bin"
  echo "==> Bundled native zero-dependency binary ($(du -h "$NATIVE_BIN" | awk '{print $1}'))"
else
  echo "==> Rust toolchain not detected; bundling fallback Studio assets (install Rust via https://rustup.rs for native zero-Docker mode)."
  for sub in bin studio examples out assets verification bench; do
    [[ -e "$REPO_ROOT/$sub" ]] && cp -R "$REPO_ROOT/$sub" "$APP_DEST/Contents/Resources/app/$sub"
  done
  cp "$REPO_ROOT/Dockerfile" "$APP_DEST/Contents/Resources/app/Dockerfile"
fi

# 3. Write native macOS Info.plist with blue .icns binding & .rdoc file association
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

# 4. Write ultra-fast macOS launcher (prefers native binary — zero Docker, zero Python!)
cat > "$APP_DEST/Contents/MacOS/RattleDoc" << 'LAUNCHER'
#!/usr/bin/env bash
set -euo pipefail

export PATH="/opt/homebrew/bin:/usr/local/bin:$HOME/.orbstack/bin:/usr/bin:/bin:/usr/sbin:/sbin"
MACOS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
CONTENTS_DIR="$(cd "$MACOS_DIR/.." && pwd -P)"
NATIVE_BIN="$MACOS_DIR/rattledoc-bin"
APP_DIR="$CONTENTS_DIR/Resources/app"

STATE_DIR="$HOME/Library/Application Support/RattleDoc"
mkdir -p "$STATE_DIR"
PORT_FILE="$STATE_DIR/studio.port"
PID_FILE="$STATE_DIR/studio.pid"
LOG_FILE="$STATE_DIR/studio.log"

open_url() {
  if command -v open >/dev/null 2>&1; then
    open "$1"
  fi
}

# Reuse existing healthy Studio instance if already running
if [[ -f "$PID_FILE" && -f "$PORT_FILE" ]]; then
  OLD_PID="$(cat "$PID_FILE" 2>/dev/null || true)"
  OLD_PORT="$(cat "$PORT_FILE" 2>/dev/null || true)"
  if [[ -n "$OLD_PID" && -n "$OLD_PORT" ]] && kill -0 "$OLD_PID" 2>/dev/null; then
    if curl -fsS "http://127.0.0.1:$OLD_PORT/api/health" >/dev/null 2>&1; then
      open_url "http://127.0.0.1:$OLD_PORT"
      exit 0
    fi
  fi
fi

rm -f "$PORT_FILE"
if [[ -x "$NATIVE_BIN" ]]; then
  nohup "$NATIVE_BIN" serve --host 127.0.0.1 --port 0 --allow-quit --port-file "$PORT_FILE" >"$LOG_FILE" 2>&1 &
  echo $! > "$PID_FILE"
else
  nohup python3 "$APP_DIR/studio/server.py" --port-file "$PORT_FILE" >"$LOG_FILE" 2>&1 &
  echo $! > "$PID_FILE"
fi

for _ in $(seq 1 40); do
  if [[ -s "$PORT_FILE" ]]; then
    PORT="$(cat "$PORT_FILE")"
    if curl -fsS "http://127.0.0.1:$PORT/api/health" >/dev/null 2>&1; then
      open_url "http://127.0.0.1:$PORT"
      exit 0
    fi
  fi
  sleep 0.1
done

osascript -e "display alert \"RattleDoc failed to start\" message \"Check log: $LOG_FILE\" as critical" 2>/dev/null || true
exit 1
LAUNCHER

chmod +x "$APP_DEST/Contents/MacOS/RattleDoc"

# 5. Install native CLI into ~/.local/bin/rattle-doc
mkdir -p "$HOME/.local/bin"
if [[ -x "$APP_DEST/Contents/MacOS/rattledoc-bin" ]]; then
  ln -sfn "$APP_DEST/Contents/MacOS/rattledoc-bin" "$HOME/.local/bin/rattle-doc"
else
  cp "$REPO_ROOT/macos/rattle-doc-cli.sh" "$HOME/.local/bin/rattle-doc"
  chmod +x "$HOME/.local/bin/rattle-doc"
fi

# 6. Desktop shortcut
if [[ "$CREATE_DESKTOP_ALIAS" -eq 1 && -d "$HOME/Desktop" ]]; then
  ln -sfn "$APP_DEST" "$HOME/Desktop/RattleDoc.app"
fi

# 7. Refresh macOS LaunchServices blue icon cache
if [[ "$(uname -s)" == "Darwin" ]]; then
  xattr -dr com.apple.quarantine "$APP_DEST" 2>/dev/null || true
  touch "$APP_DEST"
  LSREG="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
  [[ -x "$LSREG" ]] && "$LSREG" -f "$APP_DEST" 2>/dev/null || true
fi

echo ""
echo "Installed RattleDoc.app successfully (Zero Docker required)!"
echo "  App icon : $APP_DEST (also in Spotlight & Desktop)"
echo "  CLI tool : $HOME/.local/bin/rattle-doc"
if [[ "$(uname -s)" == "Darwin" ]]; then
  open "$APP_DEST"
fi
