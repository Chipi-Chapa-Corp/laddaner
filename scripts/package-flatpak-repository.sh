#!/usr/bin/env bash
set -euo pipefail

readonly branch='stable'
readonly repo_url='https://chipi-chapa-corp.github.io/laddaner/flatpak'
readonly bundle_path="${1:-dist/laddaner-linux-x64.flatpak}"
readonly pages_root="${2:-dist/flatpak-pages}"
readonly repo_dir="${pages_root}/flatpak"

if [[ ! -f "$bundle_path" ]]; then
  echo "Flatpak bundle not found: $bundle_path" >&2
  exit 1
fi

mkdir -p "$pages_root"
if [[ ! -f "$repo_dir/config" ]]; then
  ostree init --repo="$repo_dir" --mode=archive-z2
fi

flatpak build-import-bundle --update-appstream "$repo_dir" "$bundle_path"
flatpak build-update-repo \
  --title='Laddaner' \
  --comment='Stable releases of Laddaner' \
  --description='Stable Flatpak releases of the Laddaner download-only BitTorrent client' \
  --homepage='https://github.com/Chipi-Chapa-Corp/laddaner' \
  --icon="${repo_url}/laddaner.png" \
  --default-branch="$branch" \
  --generate-static-deltas \
  "$repo_dir"

cp build/laddaner.flatpakrepo build/laddaner.flatpakref "$repo_dir/"
cp build/icon.png "$repo_dir/laddaner.png"
touch "$pages_root/.nojekyll"
