# Distributables

`.github/workflows/build.yml` builds Windows x64, macOS arm64, and Linux x64 artifacts on pushes to `main`, pull requests, and manual runs. Pushing a `v*` tag matching `Cargo.toml` and `build/com.chipichapa.Laddaner.metainfo.xml` also deploys the Flatpak update repository to GitHub Pages and publishes the GitHub Release.

## Linux (Flatpak)

Install `flatpak`, `flatpak-builder`, `ostree`, Rust/Cargo, and the GNOME 51 SDK refs:

```sh
flatpak install flathub org.gnome.Platform//51 \
  org.gnome.Sdk//51 org.freedesktop.Sdk.Extension.rust-stable//26.08
./scripts/package-flatpak.sh
./scripts/package-flatpak-repository.sh
```

For fast local iteration with a persistent build cache:

```sh
LADDANER_FLATPAK_FAST=1 LADDANER_FLATPAK_STATE_DIR=.flatpak-builder ./scripts/package-flatpak.sh
flatpak run com.chipichapa.Laddaner
```

Install with automatic updates from the hosted repository:

```sh
flatpak remote-add --user --if-not-exists laddaner https://github.com/Chipi-Chapa-Corp/laddaner/releases/latest/download/laddaner.flatpakrepo
flatpak install --user laddaner com.chipichapa.Laddaner
```

## macOS (DMG)

On Apple Silicon macOS with Xcode and Rust (`aarch64-apple-darwin`) installed:

```sh
./scripts/package-macos.sh
```

This produces `dist/laddaner-macos-arm64.dmg`.

## Windows (NSIS)

With Rust (MSVC), Python 3, and NSIS installed:

```powershell
./scripts/package-windows.ps1
```

This produces `dist/laddaner-windows-x64-setup.exe`.
