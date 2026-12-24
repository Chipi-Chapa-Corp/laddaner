#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

export CARGO_INCREMENTAL=0
export CARGO_PROFILE_RELEASE_STRIP=symbols

arch="${LADDANER_MACOS_ARCH:-arm64}"
case "$arch" in
  arm64)
    rust_target="aarch64-apple-darwin"
    ;;
  x64)
    rust_target="x86_64-apple-darwin"
    ;;
  *)
    echo "Unsupported LADDANER_MACOS_ARCH: $arch" >&2
    exit 1
    ;;
esac

version="$(python3 -c "import tomllib; print(tomllib.load(open('Cargo.toml', 'rb'))['workspace']['package']['version'])")"

cargo build --release --locked --target "$rust_target" --package laddaner-app --bin laddaner

target_dir="${CARGO_TARGET_DIR:-target}"
binary="$target_dir/$rust_target/release/laddaner"

mkdir -p dist
stage="dist/macos-stage"
iconset="dist/Laddaner.iconset"
dmg_path="dist/laddaner-macos-${arch}.dmg"
cleanup() { rm -rf -- "$stage" "$iconset"; }
trap cleanup EXIT
cleanup

app_dir="$stage/Laddaner.app"
mkdir -p "$app_dir/Contents/MacOS" "$app_dir/Contents/Resources" "$iconset"

cp "$binary" "$app_dir/Contents/MacOS/laddaner"
chmod 755 "$app_dir/Contents/MacOS/laddaner"
cp LICENSE "$app_dir/Contents/Resources/LICENSE"

for size in 16 32 128 256 512; do
  sips -z "$size" "$size" build/icon-512.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
  retina=$((size * 2))
  sips -z "$retina" "$retina" build/icon-512.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app_dir/Contents/Resources/icon.icns"

python3 - "$version" "$app_dir/Contents/Info.plist" <<'PY'
import pathlib, sys
version, dest = sys.argv[1], pathlib.Path(sys.argv[2])
template = pathlib.Path("build/Info.plist.in").read_text(encoding="utf-8")
dest.write_text(template.replace("@VERSION@", version), encoding="utf-8")
PY
plutil -lint "$app_dir/Contents/Info.plist" >/dev/null

actual_version="$("$app_dir/Contents/MacOS/laddaner" --version)"
if [[ "$actual_version" != "Laddaner $version" ]]; then
  echo "Unexpected executable version: $actual_version" >&2
  exit 1
fi
/usr/bin/lipo "$app_dir/Contents/MacOS/laddaner" -verify_arch "$arch"

if [[ -n "${CODESIGN_IDENTITY:-}" ]]; then
  codesign --force --deep --options runtime --timestamp --sign "$CODESIGN_IDENTITY" "$app_dir"
else
  codesign --force --deep --sign - "$app_dir"
fi
codesign --verify --deep --strict "$app_dir"

ln -s /Applications "$stage/Applications"
rm -f "$dmg_path"
hdiutil create -volname "Laddaner" -srcfolder "$stage" -ov -format UDZO "$dmg_path"

if [[ -n "${CODESIGN_IDENTITY:-}" ]]; then
  codesign --force --timestamp --sign "$CODESIGN_IDENTITY" "$dmg_path"
  if [[ -n "${APPLE_API_KEY:-}" && -n "${APPLE_API_KEY_ID:-}" && -n "${APPLE_API_ISSUER:-}" ]]; then
    xcrun notarytool submit "$dmg_path" \
      --key "$APPLE_API_KEY" \
      --key-id "$APPLE_API_KEY_ID" \
      --issuer "$APPLE_API_ISSUER" \
      --wait
    xcrun stapler staple "$dmg_path"
  fi
fi

hdiutil verify "$dmg_path"
