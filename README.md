# Laddaner

A reimagined, download-only-first BitTorrent desktop client written in Rust and GPUI.

## What makes it different
- **Large Download-Only toggle (persisted to `config.toml`)**: Locks the engine into a strict zero-upload wire boundary by default (`~/.config/laddaner/config.toml`).
- **Verifiable zero-upload wire boundary**:
  - Outbound peer allowlist of only 6 BitTorrent control frames with exact lengths: `keepalive`, `choke (0)`, `interested (2)`, `not_interested (3)`, `request (6)`, `cancel (8)`.
  - Outbound `piece (7)`, `have (4)`, `bitfield (5)`, `unchoke (1)`, `port (9)`, fast-ext, extended (`ut_metadata` / PEX), and malformed frames are dropped and counted.
  - Handshakes zero all 8 reserved bytes and randomize `peer_id` per connection; opaque/encrypted outbound handshakes are rejected.
  - No listening port (`port=0`), no DHT, no PEX, no uTP, no UPnP/NAT-PMP, no LPD, public global peer IPs only, and smart idle-peer rotation.
  - Built-in **Run 0-Byte Loopback Self-Test** in the Proof drawer proves 0 bytes uploaded against a local TCP seeder.
- **Connected source discovery**: Search RuTracker, NNM-Club, and Torznab (Prowlarr / Jackett) directly inside the app, fetch `.torrent` metainfo over HTTP (zero peer contact), auto-skip junk (`Sample/`, `.nfo`, `.txt`), and pick files before starting.
- **Live Shelf instead of a spreadsheet**: Clean release titles, 48-segment spatial piece ribbons, sequential stream-ready pulling, inline file toggles, speed presets (`Quiet` / `Balanced` / `Max`), and direct file actions.

## Run & Test

```bash
cargo test --workspace
cargo run -p laddaner-app
```

Configuration is automatically created on first launch at `~/.config/laddaner/config.toml` (override with `LADDANER_CONFIG`).
