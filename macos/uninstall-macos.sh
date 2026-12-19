#!/usr/bin/env bash
set -euo pipefail

PID_FILE="$HOME/Library/Application Support/RattleDoc/studio.pid"
if [[ -f "$PID_FILE" ]]; then
  PID="$(cat "$PID_FILE" 2>/dev/null || true)"
  [[ -n "$PID" ]] && kill "$PID" 2>/dev/null || true
fi

rm -rf "/Applications/RattleDoc.app" "$HOME/Desktop/RattleDoc.app" "$HOME/.local/bin/rattle-doc" "$HOME/Library/Application Support/RattleDoc"
echo "Uninstalled RattleDoc.app and CLI wrapper."
