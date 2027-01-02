# Installation

**English** | [简体中文](zh-CN/installation.md)

The current release is
[0.2.11](https://github.com/jswysnemc/mark-shot/releases/tag/v0.2.11).
The 0.1.x packages contain the earlier Qt implementation, preserved on `qt-old`.

## One-line Linux installer

On Debian, Ubuntu, Fedora, Arch Linux, or any x86_64/aarch64 Linux system, you can install, check,
update, or uninstall Mark Shot with the official installer script. It detects your distribution and
architecture, verifies the release SHA-256 digest, and installs the matching package or portable
archive:

```sh
curl -fsSL https://raw.githubusercontent.com/jswysnemc/mark-shot/main/scripts/install.sh | bash
```

You can also pass subcommands and options (`install`, `update`, `check`, `uninstall`, `--method`,
`--version`, `--prefix`, `-y`, `-f`), for example:

```sh
curl -fsSL https://raw.githubusercontent.com/jswysnemc/mark-shot/main/scripts/install.sh | bash -s -- update -y
```

## Package managers

### Arch Linux (AUR)

Mark Shot is available in the Arch User Repository (AUR) via two mutually exclusive options:

- `mark-shot-bin` (recommended): installs prebuilt binaries without requiring a local Rust toolchain or build dependencies.
- `mark-shot`: builds from source using your local environment.

Install the prebuilt package using an AUR helper:

```sh
# Option A (recommended): prebuilt package
yay -S mark-shot-bin
# or with paru
paru -S mark-shot-bin
```

To build locally from source instead:

```sh
# Option B (alternative): build from source via AUR
yay -S mark-shot
```

Stable releases sync `mark-shot` and `mark-shot-bin` to the AUR automatically after GitHub Releases publication. You can verify the available version with `yay -Si mark-shot-bin`, or download `mark-shot-bin-*.pkg.tar.zst` directly from GitHub Releases and install with `sudo pacman -U`.

### Nix / NixOS

Run directly via Flakes:

```sh
nix run github:jswysnemc/mark-shot
```

See [Nix](nix.md) for package contents, verification and NixOS configuration.

## Prebuilt downloads

Choose a package from the release page for your distribution and architecture. It provides
8 DEB packages, RPM binaries and source packages, Arch packages, AppImage, Flatpak,
Linux portable archives and a Windows x86_64 archive. Prebuilt packages include the recording
library and license notices; Rust is only needed for source builds.

For the Linux x86_64 portable archive, keep the extracted directory intact:

```sh
tar -xzf mark-shot-native-0.2.11-linux-x86_64.tar.gz
./mark-shot-native-0.2.11-linux-x86_64/mark-shot
```

Use the `linux-aarch64` archive on ARM64. On Windows, extract the complete ZIP and run
`mark-shot.exe`; do not separate it from the bundled media and resource files.

## Verify downloads

Expand **Files and SHA-256** on the release page and compare the complete digest with your file.
Checksum files and internal JSON metadata are not separate release assets.

```sh
sha256sum mark-shot-native-0.2.11-linux-x86_64.tar.gz
```

On Windows, use PowerShell:

```powershell
Get-FileHash .\mark-shot-native-0.2.11-windows-x86_64-msvc.zip -Algorithm SHA256
```

## Updating

Mark Shot checks GitHub Releases for newer stable versions periodically (every 24 hours by default)
and verifies the SHA-256 digest before installing any update.

- **Settings window:** Open **Settings → About** to check for updates, download and install, or
  skip a specific version.
- **Tray menu:** Click **Check for updates** to query immediately.
- **Command line:** Run `mark-shot --check-update`, `mark-shot --update`, or
  `mark-shot --skip-update <version>`.
- **Supported install types:** Windows Setup/portable ZIP and Linux DEB/RPM/pacman/AppImage/portable
  installations update automatically; AUR and Flatpak installations show the matching upgrade
  command.

Release filenames use `.` instead of `~` to comply with GitHub asset naming. Package contents and internal versions remain unchanged by filename normalization.

On macOS, quit Mark Shot and replace the app in **Applications** manually. The update checker
links to the release page when a compatible package is available. For local builds, [rebuild the DMG](#macos).

## Requirements

The requirements and commands below apply to source builds.

- Linux on x86_64 or aarch64, Windows on x86_64, or macOS 15 or later
- Rust 1.95 or newer. The repository pins a toolchain in `rust-toolchain.toml`; `rustup` installs
  it automatically on the first build.
- The development packages listed below

## Build dependencies

`scripts/packaging/install_dependencies.sh` installs everything on Debian, Ubuntu, Fedora and Arch
Linux. It calls the system package manager through `sudo`:

```sh
bash scripts/packaging/install_dependencies.sh
```

To install the packages yourself:

**Debian and Ubuntu**

```sh
sudo apt install build-essential clang libclang-dev pkg-config git python3 curl \
  libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libpipewire-0.3-dev \
  libssl-dev libfontconfig-dev libfreetype-dev fontconfig fonts-noto-core fonts-noto-cjk nasm \
  libva-dev libdrm-dev libgbm-dev libpulse-dev xz-utils zstd
```

**Fedora**

```sh
sudo dnf install gcc gcc-c++ make clang clang-devel pkgconf-pkg-config git python3 curl \
  wayland-devel libxkbcommon-devel libxkbcommon-x11-devel libxcb-devel pipewire-devel \
  openssl-devel fontconfig-devel freetype-devel google-noto-sans-fonts google-noto-sans-cjk-fonts nasm \
  libva-devel libdrm-devel mesa-libgbm-devel pulseaudio-libs-devel xz zstd
```

**Arch Linux**

```sh
sudo pacman -S --needed base-devel clang pkgconf git python curl wayland libxkbcommon \
  libxkbcommon-x11 libxcb pipewire openssl fontconfig freetype2 noto-fonts noto-fonts-cjk nasm \
  libva libdrm mesa libpulse xz zstd
```

## Build

Nix users can build the native application with `nix build` or enter the development environment
with `nix develop`. See [Nix](nix.md) for package contents, verification and NixOS configuration.

```sh
git clone https://github.com/jswysnemc/mark-shot.git
cd mark-shot
cargo build --release --locked
./target/release/mark-shot --version
```

The result is a single executable, `target/release/mark-shot`. Screenshots, annotation, pinning,
history and code scanning work with this file alone.

### Recording library

Screen recording loads a separate media library, which `cargo build` does not produce. On
[macOS](#macos), the packaging script installs it in the app bundle. On Linux, build it once
and place it in a `media` directory next to the executable:

```sh
bash scripts/media/build-libraries.sh linux
mkdir -p target/release/media
cp -r target/media-linux/. target/release/media/
```

The script downloads fixed FFmpeg and OpenH264 source archives, verifies their checksums and builds
one private shared library. No recording program is installed or started.

### OCR build options

The default build embeds the MNN CPU inference engine directly into the executable. Only the
language models are downloaded after you click the download buttons in the OCR panel.

| Command | Result |
| --- | --- |
| `cargo build --release --locked` | Default. Built-in MNN CPU engine; language models download on request |
| `cargo build --release --locked --no-default-features --features ocr-gpu` | Built-in MNN engine with Vulkan GPU acceleration |

### Windows

Build with the MSVC toolchain:

```sh
cargo build --release --locked --target x86_64-pc-windows-msvc
```

The optional media library for MKV and GIF export is cross-compiled on Linux with
`bash scripts/media/build-libraries.sh windows`, which needs a MinGW toolchain. Place the result in
a `media` folder next to `mark-shot.exe`.

### macOS

On macOS 15 or later, install the Xcode Command Line Tools, Rust, CMake, Python 3, pkg-config,
NASM, `sha256sum` (Coreutils) and `uvx` (uv). Build the app and recording library from the
repository root, then package them for the current architecture.

```sh
cargo build --release --locked
bash scripts/media/build-libraries.sh macos
bash scripts/packaging/build_macos.sh
```

1. Open the `.dmg` in `target/macos/` and drag **Mark Shot** to **Applications**. Launch the installed copy.
2. For screenshots and video, allow **Mark Shot** in **System Settings → Privacy & Security →
   Screen & System Audio Recording**, then quit and reopen it. For microphone or [mixed audio](recording.md#settings),
   also allow **Microphone** access.
3. If a replacement build keeps asking for access, remove the old Mark Shot entry in the recording
   settings, add the installed copy again and relaunch it. Local builds use an ad hoc signature, so
   a new build may need fresh permission.

For a warning about an unidentified developer, follow [Apple’s guidance](https://support.apple.com/en-us/102445)
only if you trust the source and have verified the download.

To use the CLI, run the executable inside the bundle. For capture commands, macOS may ask for
permission for the terminal app.

```sh
"/Applications/Mark Shot.app/Contents/MacOS/mark-shot" --settings
```

## Runtime dependencies

A source build links against the system libraries below. Packages declare them for you.

| Purpose | Libraries |
| --- | --- |
| Core | glibc, fontconfig, libxkbcommon, libxkbcommon-x11, libxcb, OpenSSL |
| Capture and recording | PipeWire, libpulse, libva, libdrm, Mesa (GBM) |
| Optional | `xdg-desktop-portal` for portal capture and Wayland global shortcuts; Noto fonts for CJK text |

Mark Shot does not use Qt, GTK or a web view, and it does not start external capture, clipboard or
encoding tools such as `grim`, `wl-copy`, `xclip` or `ffmpeg`. The only helper it calls is
`fc-match` from fontconfig, to match system fonts for text annotations.

## Packages

The release workflows build the following packages when a `v*` tag is published. Each
Linux package contains the executable, the media library and the license notices.

| Format | Targets | File name |
| --- | --- | --- |
| DEB | Debian 12 and 13, Ubuntu 24.04 and 26.04; amd64 and arm64 | `mark-shot_<version>_<arch><suffix>.deb` |
| RPM | Fedora; x86_64 and aarch64 | `mark-shot-<version>-1.<dist>.<arch>.rpm` |
| Arch package | x86_64 and aarch64 | `mark-shot-bin-<version>-1-<arch>.pkg.tar.zst` |
| AUR | `mark-shot` (source) and `mark-shot-bin` (prebuilt) | |
| AppImage | x86_64 | `mark-shot-native-<version>-linux-x86_64.AppImage` |
| Flatpak bundle | x86_64 | `mark-shot-native-<version>-linux-x86_64.flatpak` |
| Portable archive | Linux x86_64 and aarch64 | `mark-shot-native-<version>-linux-<arch>.tar.gz` |
| Windows archive | x86_64 MSVC | `mark-shot-native-<version>-windows-x86_64-msvc.zip` |
| Windows installer | x86_64 MSVC | `mark-shot-native-<version>-windows-x86_64-msvc-setup.exe` |

The Windows build workflow generates both the portable ZIP and a Setup installer. Setup installs
for the current user in `%LOCALAPPDATA%\Programs\Mark Shot`, includes the same runtime libraries,
and creates Start menu entries for the application and preferences. Its uninstaller preserves
user preferences and removes login startup registration only when it points to that installation.

Setup also appends its install directory to the current user's `PATH` (the uninstaller removes only
that entry), so `mark-shot`, `mark-shot --ocr` and `mark-shot --help` work from a new terminal. The
executable uses the GUI subsystem and attaches to the parent console for terminal output. Because
double-clicking the program passes no arguments, `mark-shot` without arguments starts the background
tray service on Windows; pass a flag such as `--ocr`, `-r` or `-f` to capture from a terminal.

Installed packages use this layout:

```text
/usr/bin/mark-shot                      symlink to the executable
/usr/lib/jswysnemc/mark-shot            executable
/usr/lib/mark-shot/media/               media library, its sources and licenses
/usr/share/applications/io.github.jswysnemc.MarkShot.desktop
/usr/share/icons/hicolor/scalable/apps/io.github.jswysnemc.MarkShot.svg
/usr/share/licenses/mark-shot/
```

[Development](development.md#packaging) explains how to produce this layout locally.

## After installing

1. Run `mark-shot` once to confirm that capture works on your desktop.
2. Bind it to a key. See [Desktop integration](desktop-integration.md).
3. Open `mark-shot --settings` to choose the theme, the save folder and the finish action.
