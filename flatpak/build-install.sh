#!/usr/bin/env bash
set -euo pipefail

APP_ID="com.chipichapa.Laddaner"
RUNTIME="org.gnome.Platform/x86_64/51"
SDK="org.freedesktop.Sdk/x86_64/26.08"
REPO_NAME="laddaner-local"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BUILD_DIR="$ROOT/flatpak-build"
REPO_DIR="$ROOT/flatpak-repo"
DIST_DIR="$ROOT/dist"
CARGO_HOME_DIR="${CARGO_HOME:-$HOME/.cargo}"
TARGET_DIR="$ROOT/target-flatpak"

BIN="${LADDANER_BIN:-$TARGET_DIR/release/laddaner}"
if [[ -z "${LADDANER_BIN:-}" ]]; then
  flatpak run --user \
    --filesystem="$ROOT:rw" \
    --filesystem="$CARGO_HOME_DIR:rw" \
    --share=network \
    --command=sh \
    "$SDK" -c "
      set -euo pipefail
      export PATH='/usr/lib/sdk/rust-stable/bin:/usr/bin:/bin'
      export CARGO_HOME='$CARGO_HOME_DIR'
      export RUSTC='/usr/lib/sdk/rust-stable/bin/rustc'
      cd '$ROOT'
      /usr/lib/sdk/rust-stable/bin/cargo build --release --locked --target-dir '$TARGET_DIR' --bin laddaner
    "
fi

test -x "$BIN"

rm -rf "$BUILD_DIR"
mkdir -p "$REPO_DIR" "$DIST_DIR"
if [[ ! -f "$REPO_DIR/config" ]]; then
  ostree --repo="$REPO_DIR" init --mode=archive-z2
fi
ostree --repo="$REPO_DIR" config set core.min-free-space-size 500MB
ostree --repo="$REPO_DIR" config set core.min-free-space-percent 0

flatpak build-init "$BUILD_DIR" "$APP_ID" "$SDK" "$RUNTIME"
install -Dm755 "$BIN" "$BUILD_DIR/files/bin/laddaner"
install -Dm644 "$ROOT/assets/${APP_ID}.desktop" "$BUILD_DIR/files/share/applications/${APP_ID}.desktop"
for sz in 128 256 512; do
  install -Dm644 "$ROOT/assets/icons/${sz}x${sz}/${APP_ID}.png" "$BUILD_DIR/files/share/icons/hicolor/${sz}x${sz}/apps/${APP_ID}.png"
done
install -Dm644 "$ROOT/assets/${APP_ID}.metainfo.xml" "$BUILD_DIR/files/share/metainfo/${APP_ID}.metainfo.xml"

flatpak build-finish "$BUILD_DIR" \
  --command=laddaner \
  --share=network \
  --share=ipc \
  --socket=wayland \
  --socket=fallback-x11 \
  --device=dri \
  --filesystem=xdg-download:rw

flatpak build-export "$REPO_DIR" "$BUILD_DIR" stable
flatpak build-bundle "$REPO_DIR" "$DIST_DIR/${APP_ID}.flatpak" "$APP_ID" stable

flatpak remote-add --user --if-not-exists --no-gpg-verify "$REPO_NAME" "file://$REPO_DIR"
if flatpak info --user "$APP_ID" >/dev/null 2>&1; then
  flatpak install --user --reinstall -y "$REPO_NAME" "$APP_ID"
else
  flatpak install --user -y "$REPO_NAME" "$APP_ID"
fi

echo "Installed $APP_ID (bundle: $DIST_DIR/${APP_ID}.flatpak)"
