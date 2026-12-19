#!/usr/bin/env bash
# One-command macOS installer for RattleDoc.app (Apple Silicon & Intel).
# Installs /Applications/RattleDoc.app with custom RattleDoc.icns app icon,
# refreshes LaunchServices icon cache, builds the 1.7 MB FROM scratch Docker
# image if Docker/OrbStack is running, and installs ~/.local/bin/rattle-doc.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd -P)"
APP_DEST="/Applications/RattleDoc.app"
CREATE_DESKTOP_ALIAS=1

for arg in "$@"; do
  case "$arg" in
    --no-desktop) CREATE_DESKTOP_ALIAS=0 ;;
    --dest=*) APP_DEST="${arg#--dest=}" ;;
    --help|-h)
      echo "Usage: bash macos/install-macos.sh [--no-desktop] [--dest=/Applications/RattleDoc.app]"
      exit 0
      ;;
  esac
done

echo "==> Installing RattleDoc.app to $APP_DEST"

rm -rf "$APP_DEST"
mkdir -p "$APP_DEST/Contents/MacOS" "$APP_DEST/Contents/Resources/app"

# 1. Copy custom macOS .icns app icon
cp "$REPO_ROOT/assets/icon/RattleDoc.icns" "$APP_DEST/Contents/Resources/RattleDoc.icns"

# 2. Bundle compiled Rattle ELF, Studio UI, showcase docs, pre-rendered outputs, benchmarks & AnTT verification catalog
for sub in bin studio examples out assets verification bench; do
  if [[ -e "$REPO_ROOT/$sub" ]]; then
    cp -R "$REPO_ROOT/$sub" "$APP_DEST/Contents/Resources/app/$sub"
  fi
done
cp "$REPO_ROOT/Dockerfile" "$APP_DEST/Contents/Resources/app/Dockerfile"
cp "$REPO_ROOT/README.md" "$APP_DEST/Contents/Resources/app/README.md"

# 3. Write native macOS Info.plist with .icns binding & .rdoc file association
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
  <string>0.1.0</string>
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

# 4. Write native macOS app executable launcher
cat > "$APP_DEST/Contents/MacOS/RattleDoc" << 'LAUNCHER'
#!/usr/bin/env bash
set -euo pipefail

export PATH="/opt/homebrew/bin:/usr/local/bin:$HOME/.orbstack/bin:/usr/bin:/bin:/usr/sbin:/sbin"
CONTENTS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
APP_DIR="$CONTENTS_DIR/Resources/app"
STATE_DIR="$HOME/Library/Application Support/RattleDoc"
mkdir -p "$STATE_DIR"
PORT_FILE="$STATE_DIR/studio.port"
PID_FILE="$STATE_DIR/studio.pid"
LOG_FILE="$STATE_DIR/studio.log"

open_url() {
  local url="$1"
  if command -v open >/dev/null 2>&1; then
    open "$url"
  fi
}

# Reuse running Studio instance if healthy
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

PYTHON="$(command -v python3 || true)"
if [[ -z "$PYTHON" ]]; then
  osascript -e 'display alert "Python 3 Required" message "RattleDoc Studio needs python3 (included with Xcode Command Line Tools or Homebrew)." as critical' 2>/dev/null || true
  exit 1
fi

rm -f "$PORT_FILE"
nohup "$PYTHON" "$APP_DIR/studio/server.py" --port-file "$PORT_FILE" >"$LOG_FILE" 2>&1 &
SERVER_PID=$!
echo "$SERVER_PID" > "$PID_FILE"

for _ in $(seq 1 40); do
  if [[ -s "$PORT_FILE" ]]; then
    PORT="$(cat "$PORT_FILE")"
    if curl -fsS "http://127.0.0.1:$PORT/api/health" >/dev/null 2>&1; then
      open_url "http://127.0.0.1:$PORT"
      exit 0
    fi
  fi
  sleep 0.15
done

osascript -e "display alert \"RattleDoc failed to start\" message \"Check log: $LOG_FILE\" as critical" 2>/dev/null || true
exit 1
LAUNCHER

chmod +x "$APP_DEST/Contents/MacOS/RattleDoc" "$APP_DEST/Contents/Resources/app/studio/server.py"

# 5. Install CLI wrapper (~/.local/bin/rattle-doc)
mkdir -p "$HOME/.local/bin"
cp "$REPO_ROOT/macos/rattle-doc-cli.sh" "$HOME/.local/bin/rattle-doc"
chmod +x "$HOME/.local/bin/rattle-doc"

# 6. Optional Desktop alias for instant 1-click access
if [[ "$CREATE_DESKTOP_ALIAS" -eq 1 && -d "$HOME/Desktop" ]]; then
  ln -sfn "$APP_DEST" "$HOME/Desktop/RattleDoc.app"
  echo "==> Added Desktop shortcut: $HOME/Desktop/RattleDoc.app"
fi

# 7. Clear macOS quarantine & refresh LaunchServices icon cache
if [[ "$(uname -s)" == "Darwin" ]]; then
  xattr -dr com.apple.quarantine "$APP_DEST" 2>/dev/null || true
  touch "$APP_DEST"
  LSREG="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
  [[ -x "$LSREG" ]] && "$LSREG" -f "$APP_DEST" 2>/dev/null || true
fi

# 8. Build the 1.7 MB FROM scratch Docker image if Docker / OrbStack is running
DOCKER="$(command -v docker || true)"
if [[ -z "$DOCKER" ]]; then
  for cand in /usr/local/bin/docker /opt/homebrew/bin/docker "$HOME/.orbstack/bin/docker"; do
    [[ -x "$cand" ]] && DOCKER="$cand" && break
  done
fi
if [[ -n "$DOCKER" ]] && "$DOCKER" info >/dev/null 2>&1; then
  echo "==> Building 1.7 MB FROM scratch Docker image (rattledoc:latest)…"
  "$DOCKER" build --platform linux/amd64 -t rattledoc:latest "$APP_DEST/Contents/Resources/app"
else
  echo "==> Note: Docker/OrbStack not running yet. RattleDoc.app will still launch in Preview Mode and auto-build the 1.7 MB image once Docker/OrbStack is started."
fi

echo ""
echo "Installed RattleDoc.app successfully!"
echo "  App icon : $APP_DEST (also in Spotlight & Desktop)"
echo "  CLI tool : $HOME/.local/bin/rattle-doc"
echo ""
if [[ "$(uname -s)" == "Darwin" ]]; then
  echo "Launching RattleDoc.app…"
  open "$APP_DEST"
fi
