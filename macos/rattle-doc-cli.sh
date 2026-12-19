#!/usr/bin/env bash
# macOS / cross-platform CLI wrapper for the compiled Rattle x86-64 Linux ELF.
# Uses the 1.7 MB `FROM scratch` Docker image `rattledoc:latest` on macOS,
# or executes bin/rattle-doc directly on x86-64 Linux.
set -euo pipefail

APP_ROOT="${RATTLEDOC_HOME:-/Applications/RattleDoc.app/Contents/Resources/app}"
IMAGE="rattledoc:latest"

if [[ "$(uname -s)" == "Linux" && "$(uname -m)" == "x86_64" && -x "$APP_ROOT/bin/rattle-doc" ]]; then
  exec "$APP_ROOT/bin/rattle-doc" "$@"
fi

DOCKER="$(command -v docker || true)"
if [[ -z "$DOCKER" ]]; then
  for cand in /usr/local/bin/docker /opt/homebrew/bin/docker "$HOME/.orbstack/bin/docker"; do
    [[ -x "$cand" ]] && DOCKER="$cand" && break
  done
fi

if [[ -z "$DOCKER" ]]; then
  echo "error: Docker or OrbStack is required on macOS to run the x86-64 Linux Rattle ELF." >&2
  echo "Install OrbStack (https://orbstack.dev) or Docker Desktop, then retry." >&2
  exit 1
fi

if ! "$DOCKER" image inspect "$IMAGE" >/dev/null 2>&1; then
  "$DOCKER" build --platform linux/amd64 -t "$IMAGE" "$APP_ROOT" >&2
fi

# Simple flags (--help / --version) or stdin/stdout mode
if [[ $# -eq 0 || "$1" == "--help" || "$1" == "-h" || "$1" == "--version" || "$1" == "-V" ]]; then
  exec "$DOCKER" run --rm --platform linux/amd64 "$IMAGE" "$@"
fi

# Mount current working directory (and absolute paths if passed under $HOME)
PWD_ABS="$(pwd -P)"
exec "$DOCKER" run --rm -i --platform linux/amd64 \
  -v "$PWD_ABS:$PWD_ABS" \
  -w "$PWD_ABS" \
  "$IMAGE" "$@"
