# Installing ExileTome

ExileTome ships as a single cross-platform desktop application bundling the UI, background watchers, and the embedded Rust Local API (`http://127.0.0.1:48721`).

## Prebuilt Releases (GitHub Releases)

When published on [GitHub Releases](https://github.com/J-Pster/exiletome/releases):

- **Linux (Debian / Ubuntu):** Download `ExileTome_<version>_amd64.deb` and install:
  ```bash
  sudo apt install ./ExileTome_<version>_amd64.deb
  ```
- **Windows (x64):** Download and run `ExileTome_<version>_x64-setup.exe` or `.msi`.
- **macOS (Apple Silicon / Intel):** Open `ExileTome_<version>.dmg` and drag **ExileTome** to Applications.

## Building From Source

### 1. Prerequisites

- **Rust toolchain:** Install via [rustup.rs](https://rustup.rs/) (`rustc` 1.80+ / `cargo`).
- **Node.js 20+** and **npm 10+**.

#### Linux (Debian / Ubuntu)

```bash
sudo apt update
sudo apt install -y \
  build-essential pkg-config curl wget file \
  libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev \
  librsvg2-dev libssl-dev patchelf
```

#### Windows

- Install [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with **Desktop development with C++** and **WebView2** (preinstalled on Windows 10/11).

#### macOS

- Install Xcode Command Line Tools:
  ```bash
  xcode-select --install
  ```

### 2. Clone & Install Frontend Dependencies

```bash
git clone https://github.com/J-Pster/exiletome.git
cd exiletome
npm --prefix apps/desktop install
```

### 3. Build Release Package

```bash
# Linux (.deb)
npm run desktop:build:deb
sudo apt install ./target/release/bundle/deb/ExileTome_*.deb

# Windows / macOS (all platform bundles)
npm run desktop:build
```

### 4. Run Directly Without Installing

```bash
./target/release/exiletome-desktop
```

## Path of Exile 2 Auto-Discovery

On first launch, ExileTome automatically checks:

- Steam libraries parsed from `libraryfolders.vdf` (Linux, Flatpak Steam, Windows, macOS)
- Linux Proton prefix `steamapps/compatdata/2694490/pfx/drive_c/users/steamuser/Documents/My Games/Path of Exile 2/BuildPlanner`
- Native Windows/macOS `Documents/My Games/Path of Exile 2/BuildPlanner` and standalone install folders

For custom install locations, set `EXILETOME_CLIENT_LOG` or `EXILETOME_BUILD_PLANNER_DIR` (see [`.env.example`](../.env.example)).
