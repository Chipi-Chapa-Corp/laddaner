#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN="${1:-$ROOT/target/release/laddaner}"

if [[ ! -x "$BIN" ]]; then
  echo "Release binary not found at $BIN. Build first with: cargo build --release --workspace" >&2
  exit 1
fi

install -Dm755 "$BIN" "$HOME/.local/bin/laddaner"
install -Dm644 "$ROOT/assets/laddaner.svg" "$HOME/.local/share/icons/hicolor/scalable/apps/laddaner.svg"
install -Dm644 "$ROOT/assets/laddaner.desktop" "$HOME/.local/share/applications/laddaner.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$HOME/.local/share/applications" >/dev/null 2>&1 || true
fi

echo "Installed Laddaner to ~/.local/bin/laddaner"
