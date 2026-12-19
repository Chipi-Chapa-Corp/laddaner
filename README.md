# Laddaner

A download-only-first BitTorrent desktop client built with **Rust** and **GPUI**, designed in **PixelOS Material 3 Expressive Dark**.

## Highlights

- **Verifiable Zero-Upload Wire Boundary (Default ON)**:
  - Prominent Quick Settings `Download-Only` toggle synced live with `~/.config/laddaner/config.toml` (`0600`).
  - Strict outbound peer allowlist permitting only 6 BitTorrent control frames with exact lengths (`keepalive`, `choke`, `interested`, `not_interested`, `request`, `cancel`).
  - Handshakes strip all 8 reserved bytes and randomize `peer_id` per connection; opaque/encrypted outbound handshakes are rejected.
  - Zero listening port, no DHT/PEX/uTP/UPnP/LPD, public global peer IPs only, automatic `port=0 → port=1` fallback for trackers rejecting `port=0` (e.g., RuTracker), and idle-peer rotation.
  - Built-in **Verify 0 B** loopback self-test proving `0 B` uploaded against a local TCP seeder.
- **High-Throughput Async Engine**:
  - 256 KiB buffered peer reads, batched outbound `Request` writes, leak-free per-block in-flight tracking, IPv4 + IPv6 (`peers6`) support, and off-lock `spawn_blocking` SHA-1 verification & disk writes.
  - Automatic session persistence (`~/.local/share/laddaner/session.json`) and fast SHA-1 resume verification of partially downloaded files on disk.
- **Integrated Discovery & Pre-Flight**:
  - Search **NNM-Club** (no auth required), **RuTracker** (native GTK4 + WebKitGTK 6.0 browser sign-in or direct credentials), and **Prowlarr / Jackett** (Torznab).
  - HTTP-only `.torrent` fetching, junk file auto-unchecking, file selection, and sequential stream-ready pulling.
  - Supports opening `.torrent` files and `magnet:` links via CLI (`laddaner <file.torrent | magnet:...>`) and `.desktop` MIME handlers.

## Build & Install

```bash
cargo test --workspace
cargo build --release --workspace
./install.sh
```

Configuration lives at `~/.config/laddaner/config.toml` (`LADDANER_CONFIG`) and session state at `~/.local/share/laddaner` (`LADDANER_DATA_DIR`).
