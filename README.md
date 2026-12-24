<div align="center">
  <img src="build/icon.svg" width="88" height="88" alt="Laddaner">
  <h1>Laddaner</h1>
  <p><strong>A fast, download-only BitTorrent client for Linux, macOS, and Windows.</strong></p>

  <p>
    <a href="https://github.com/Chipi-Chapa-Corp/laddaner/releases/latest/download/laddaner-linux-x64.flatpak"><img src="docs/download-linux.svg" width="216" alt="Download for Linux (Flatpak)"></a>&nbsp;&nbsp;<a href="https://github.com/Chipi-Chapa-Corp/laddaner/releases/latest/download/laddaner-macos-arm64.dmg"><img src="docs/download-macos.svg" width="216" alt="Download for macOS (Apple Silicon)"></a>&nbsp;&nbsp;<a href="https://github.com/Chipi-Chapa-Corp/laddaner/releases/latest/download/laddaner-windows-x64-setup.exe"><img src="docs/download-windows.svg" width="216" alt="Download for Windows (x64)"></a>
  </p>

  <p>
    <a href="https://github.com/Chipi-Chapa-Corp/laddaner/releases/latest/download/laddaner.flatpakrepo">Flatpak Repo (Auto-Updates)</a>
    &nbsp;·&nbsp;
    <a href="#macos">macOS Gatekeeper Fix</a>
    &nbsp;·&nbsp;
    <a href="https://github.com/Chipi-Chapa-Corp/laddaner/releases">All Releases</a>
  </p>
</div>

<br>

<p align="center">
  <img src="docs/screenshots/downloads.webp" width="100%" alt="Laddaner live download view with zero-upload guard">
</p>

<p align="center">
  <img src="docs/screenshots/search.webp" width="48.5%" alt="Built-in tracker search with source filters and seeder counts">&nbsp;&nbsp;<img src="docs/screenshots/guard.webp" width="48.5%" alt="Download-Only Guard with live zero-upload verification">
</p>

<br>

## Features

- **Download-only by default** — One big toggle to block all uploading, with a built-in self-test that verifies `0 B` sent.
- **0-upload streaming without download** — Click **Stream** to play videos instantly in your media player from a bounded RAM buffer with zero disk writes and full seeking.
- **Built-in tracker search** — Search RuTracker, NNM-Club, and Prowlarr / Jackett right from the app, including one-click browser sign-in.
- **Pre-flight file picker** — Pick exactly which files to pull before starting, skip junk automatically, and stream in order.
- **Native & fast** — Written in Rust with GPUI for instant startup, smooth rendering, and low memory usage.

## macOS

Download `laddaner-macos-arm64.dmg` (Apple Silicon) and drag **Laddaner** into **Applications**.

> [!IMPORTANT]
> macOS builds are unsigned and trigger Gatekeeper on first launch. If macOS says Laddaner is damaged or cannot be opened, remove the quarantine attribute and launch it again:
>
> ```sh
> sudo xattr -dr com.apple.quarantine /Applications/Laddaner.app
> open /Applications/Laddaner.app
> ```

## Build from source

```sh
cargo run --release
```

See [`build/README.md`](build/README.md) for Linux Flatpak, macOS DMG, and Windows packaging instructions.

## License

[MIT](LICENSE).
