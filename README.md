<div align="center">
  <img src="build/icon.svg" width="88" height="88" alt="Laddaner">
  <h1>Laddaner</h1>
  <p><strong>A download-only-first BitTorrent client — native Rust + GPUI across Linux and Windows.</strong></p>

  <p>
    <a href="https://github.com/Chipi-Chapa-Corp/laddaner/releases/latest/download/laddaner-linux-x64.flatpak">Linux (Flatpak)</a>
    &nbsp;·&nbsp;
    <a href="https://github.com/Chipi-Chapa-Corp/laddaner/releases/latest/download/laddaner-windows-x64-setup.exe">Windows Installer</a>
    &nbsp;·&nbsp;
    <a href="https://github.com/Chipi-Chapa-Corp/laddaner/releases">All Releases</a>
  </p>
</div>

## Highlights

- **Verifiable Zero-Upload Wire Boundary (Default ON)**:
  - Prominent Quick Settings `Download-Only` toggle synced live with `config.toml` (`0600`).
  - Strict outbound peer allowlist permitting only 6 BitTorrent control frames with exact lengths (`keepalive`, `choke`, `interested`, `not_interested`, `request`, `cancel`).
  - Handshakes strip all 8 reserved bytes and randomize `peer_id` per connection; opaque/encrypted outbound handshakes are rejected.
  - Zero listening port, no DHT/PEX/uTP/UPnP/LPD, public global peer IPs only, automatic `port=0 → port=1` fallback for trackers rejecting `port=0`, and idle-peer rotation.
  - Built-in **Verify 0 B** loopback self-test proving `0 B` uploaded against a local TCP seeder.
- **High-Throughput Async Engine**:
  - 256 KiB buffered peer reads, batched outbound `Request` writes, leak-free per-block in-flight tracking, IPv4 + IPv6 (`peers6`) support, and off-lock `spawn_blocking` SHA-1 verification & disk writes.
  - Automatic session persistence (`session.json`) and fast SHA-1 resume verification of partially downloaded files on disk.
- **Integrated Discovery & Pre-Flight**:
  - Search **NNM-Club**, **RuTracker** (native GTK4 + WebKitGTK 6.0 browser sign-in or direct credentials), and **Prowlarr / Jackett** (Torznab) with multi-source toggle filtering.
  - HTTP-only `.torrent` fetching, junk file auto-unchecking, file selection, and sequential stream-in-order pulling.

## Build & Package

```bash
# Run tests and lint
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Build Linux Flatpak bundle (dist/laddaner-linux-x64.flatpak)
./scripts/package-flatpak.sh

# Fast local Flatpak install
LADDANER_FLATPAK_FAST=1 LADDANER_FLATPAK_STATE_DIR=.flatpak-builder ./scripts/package-flatpak.sh
flatpak run com.chipichapa.Laddaner
```

On Windows:

```powershell
./scripts/package-windows.ps1
```

## Releases

Pushing a version tag (`vX.Y.Z` matching `Cargo.toml` and `build/com.chipichapa.Laddaner.metainfo.xml`) triggers `.github/workflows/build.yml`, which validates tests & metadata, builds the Windows x64 NSIS installer and Linux x64 Flatpak bundle, publishes the Flatpak update repository to GitHub Pages, and creates the GitHub Release.

## License

[MIT](LICENSE).
