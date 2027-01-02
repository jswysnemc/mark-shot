<div align="center">
  <img src="assets/hicolor/scalable/apps/mark-shot.svg" alt="Mark Shot logo" width="112" />
  <h1>Mark Shot</h1>
  <p>Native screenshot, annotation, screen recording and pinning for Linux, Windows and macOS.</p>
  <p><strong>English</strong> | <a href="README.zh-CN.md">简体中文</a></p>
  <p>
    <a href="https://mark-shot.github.io/">
      <img src="https://img.shields.io/badge/website-mark--shot.github.io-0d9488?labelColor=4a5054&style=flat-square" alt="Website" />
    </a>
    <a href="https://github.com/jswysnemc/mark-shot/releases">
      <img src="https://img.shields.io/github/v/release/jswysnemc/mark-shot?color=6da0f2&labelColor=4a5054&label=release&style=flat-square&logo=github" alt="Release" />
    </a>
    <a href="https://gitter.im/mark-shot/community">
      <img src="https://img.shields.io/badge/gitter-join%20chat-46bc99?labelColor=4a5054&style=flat-square&logo=gitter" alt="Gitter" />
    </a>
    <img src="https://img.shields.io/badge/language-Rust-dfb56c?labelColor=4a5054&style=flat-square&logo=rust" alt="Language: Rust" />
    <img src="https://img.shields.io/badge/platform-Linux%20%7C%20Windows%20%7C%20macOS-28c0e7?labelColor=4a5054&style=flat-square" alt="Platform: Linux, Windows, macOS" />
    <img src="https://img.shields.io/badge/display-Wayland%20%7C%20X11-9979d9?labelColor=4a5054&style=flat-square" alt="Display: Wayland, X11" />
    <img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-92d076?labelColor=4a5054&style=flat-square" alt="License: MIT OR Apache-2.0" />
  </p>
</div>

Mark Shot freezes the screen, lets you select a region, annotate it, and then copy, save, pin,
recognize, translate or upload the result. It is written in Rust and draws its own interface in
software, so it does not depend on Qt, GTK or a web view.

> **Status.** `main` contains the native Rust implementation. The earlier 0.1.x Qt implementation
> is preserved on the [`qt-old`](https://github.com/jswysnemc/mark-shot/tree/qt-old) branch.
> Linux on Wayland and X11 is the primary target. Windows uses Windows Graphics Capture with a GDI
> fallback, per-monitor DPI and native WinRT notifications; it is verified on Windows 11 at 100% and
> 150% display scaling, while mixed-DPI multi-monitor layouts and third-party input methods remain
> experimental. macOS 15 or later is supported through ScreenCaptureKit and AppKit, with packages
> built from source.

## Features

| Area | What you get |
| --- | --- |
| Capture | Region, multi-region, active-window, monitor/display and full-desktop capture; delayed capture; scrolling screenshots with a detail and overview preview; scripted headless capture with a JSON report |
| Annotation | Pen, highlighter, straight and curved lines, configurable arrows, rectangles with a draggable corner-radius handle, ellipses, 24 shape markers, numbering, text, redact filters, magnifier, ruler, laser pointer and eyedropper |
| Editing | Move, resize and rotate annotations, multi-selection, undo and redo, canvas zoom and pan, export frame with padding and shadow, classic two-bar or compact single-bar toolbar, Wayland touch input |
| Pinning | Pin captures, image files or clipboard content (image, formatted HTML/RTF or text) above other windows; keep the device pixel ratio, edit in place, re-select over the original full-screen snapshot, open in an external viewer, bind an optional global pin-clipboard shortcut, drag by touch on Wayland |
| OCR | Built-in MNN local PP-OCRv5 and DeepSeek OCR API; editable result window; formula view with LaTeX copy; multi-cell table selection exported to TSV, CSV, Markdown, HTML and LaTeX |
| Translation | Bilibili Index-Translate, OpenAI, Anthropic, Gemini, Tencent, Baidu, Youdao, or a custom command |
| Recording | MP4, MKV and GIF; H.264 by default with optional AV1 export; pause and resume; system audio, microphone, or both together on macOS; hardware encoding where available; click-through border around the recorded region |
| History | Capture history window with thumbnails and preview; copy, pin, save as, edit, re-select over the stored full-screen original, delete and clear |
| Extras | QR code and barcode scanning, image upload, tray icon and background service, global shortcuts (including optional Windows reserved-key takeover), launch at login, built-in update check and updater, light/dark/system themes with custom colors and an optional Matugen template, PNG or lossless JPEG XL for saved screenshots |

## Platform support

| Platform | Capture | Notes |
| --- | --- | --- |
| Wayland: niri, Sway and other wlroots compositors | ext-image-copy-capture, wlr-screencopy, portal fallback | Window snapping on niri and Sway; layer-shell overlays and touch input |
| Wayland: KDE Plasma | KWin ScreenShot2, portal fallback | Window detection through a KWin snapshot script; layer-shell or xdg-shell |
| Wayland: GNOME | ScreenCast portal with PipeWire | Optional pin extension; no native active-window capture or window snapping |
| X11 | XGetImage with RandR | Window snapping through EWMH; XIM text input; CLIPBOARD and PRIMARY |
| Windows | Windows Graphics Capture, GDI fallback | Per-monitor DPI, WinRT notifications, reserved-key shortcuts; mixed-DPI and third-party input methods experimental |
| macOS 15 or later | ScreenCaptureKit | AppKit windows, menu bar, global shortcuts, mixed system and microphone audio; build the DMG and allow screen recording |

Details and known limits are in [Platform support](docs/platform-support.md).

On GNOME Wayland, install the optional extension from this checkout with
`bash scripts/install-gnome-pin-extension.sh`, log out and back in, then run
`gnome-extensions enable mark-shot-pin@jswysnemc`. It keeps pins at their selection position,
applies Always on Top from the pin window menu, temporarily lowers pins while a full-screen
capture editor is open, and lets single-monitor capture (`--monitor` or
`freeze_scope = "cursor-screen"`) pick the monitor under the pointer on multi-monitor setups.
Packaged Linux builds include the extension; **Settings → Pins & frames → Mark Shot Pin setup
guide** opens these instructions. Exclusive fullscreen windows may still cover pins. Other
Wayland compositors need `wlr-layer-shell` for client-controlled pinning.

## Install

### 1. Package managers (recommended)

#### Arch Linux (AUR)

Mark Shot is available in the Arch User Repository (AUR) as `mark-shot-bin` (prebuilt binary,
recommended) and `mark-shot` (built from source) as mutually exclusive options:

```sh
# Option A (recommended): install prebuilt binary
yay -S mark-shot-bin
# or with paru
paru -S mark-shot-bin
```

To build locally from source instead:

```sh
# Option B (alternative): build from source via AUR
yay -S mark-shot
```

Stable releases sync `mark-shot` and `mark-shot-bin` to the AUR automatically after GitHub
Releases publication. Verify the available version with `yay -Si mark-shot-bin`, or download
`mark-shot-bin-*.pkg.tar.zst` directly from GitHub Releases and install it with
`sudo pacman -U`.

#### Debian / Ubuntu

Download the `.deb` package matching your distribution and architecture from
[Releases](https://github.com/jswysnemc/mark-shot/releases). Debian 12/13 and Ubuntu 24.04/26.04
are built for amd64 and arm64. For example, on Ubuntu 24.04 (amd64):

```sh
sudo apt install ./mark-shot_0.2.11-1_amd64.ubuntu24.04.deb
```

Replace the filename with the package matching your distribution version and architecture.

#### Fedora 43

RPM packages are built for Fedora 43 on x86_64 and aarch64. Download the matching package from
[Releases](https://github.com/jswysnemc/mark-shot/releases), then install:

```sh
sudo dnf install ./mark-shot-0.2.11-1.fc43.x86_64.rpm
```

#### One-line Linux installer

For automatic distribution and architecture detection, SHA-256 verification, installation,
updates, and uninstallation on Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/jswysnemc/mark-shot/main/scripts/install.sh | bash
```

#### Nix / NixOS

Run directly via Flakes or integrate into your configuration:

```sh
nix run github:jswysnemc/mark-shot
```

See [Nix](docs/nix.md) for package contents, checks, and NixOS usage.

### 2. Universal packages and portable archives

- **AppImage**: Download `mark-shot-native-*-linux-x86_64.AppImage`, make it executable, and run:
  ```sh
  chmod +x mark-shot-native-*-linux-x86_64.AppImage
  ./mark-shot-native-*-linux-x86_64.AppImage
  ```
- **Flatpak**: Download the `.flatpak` bundle and install it with
  `flatpak install mark-shot-native-*-linux-x86_64.flatpak`.
- **Portable archive**: Download the Linux `.tar.gz` (x86_64 or aarch64) or Windows `.zip`
  archive from [Releases](https://github.com/jswysnemc/mark-shot/releases), extract it, and run
  the executable.
- **Windows installer**: Download `mark-shot-native-*-windows-x86_64-msvc-setup.exe` and follow
  the setup wizard, or run `winget install jswysnemc.mark-shot`. Setup adds the install directory
  to your user PATH, so `mark-shot --ocr`, `mark-shot --help` and the other flags work from a new
  terminal; uninstall removes that PATH entry again. The portable ZIP is available as well.
- **macOS**: Build the app and DMG from source as described in
  [Installation](docs/installation.md#macos).

The release page contains a collapsed file list with SHA-256 values. See
[Installation](docs/installation.md) for download verification and detailed format specifications.

### 3. Build from source

Building from source requires Rust 1.95 or newer; `rustup` picks the pinned toolchain from
`rust-toolchain.toml` automatically.

```sh
git clone https://github.com/jswysnemc/mark-shot.git
cd mark-shot
bash scripts/packaging/install_dependencies.sh   # Debian, Ubuntu, Fedora or Arch
cargo build --release --locked
./target/release/mark-shot --help
```

Prebuilt packages include the recording media library. Source builds need to build it separately;
see [Installation](docs/installation.md) for that step and per-distribution dependencies.

## Quick start

```sh
mark-shot                    # select a region, then annotate it
mark-shot -r -t c            # drag a region and copy it immediately
mark-shot -m -f -t s         # save the monitor under the pointer
mark-shot -w -t c            # capture and copy the active window
mark-shot --scroll           # scrolling screenshot
mark-shot --ocr              # recognize text in a region
mark-shot --record           # open the recording controller
mark-shot --history          # browse capture history
mark-shot --pin-clipboard    # pin the clipboard image, rich text or text
mark-shot picture.png        # annotate an existing image
mark-shot --settings         # open preferences
```

Bind `mark-shot` to a key in your compositor, or enable the built-in global shortcut and tray icon
in the settings window. In the editor, `Enter` finishes, `Ctrl+C` copies, `Ctrl+S` saves,
`Ctrl+H` opens history, `Ctrl+P` pins and `Esc` cancels. The toolbar can use the classic two-bar
layout or the compact single-bar layout with grouped tool menus.

On macOS, open **Mark Shot** from Applications to start a capture. In the editor, use `⌘C` to
copy, `⌘S` to save, `⌘P` to pin and `⌘,` to open [settings](docs/configuration.md).

## Documentation

| Document | Content |
| --- | --- |
| [Installation](docs/installation.md) | Build dependencies, building, the media library, packages |
| [Nix](docs/nix.md) | Native package, development shell and Flake checks |
| [Usage](docs/usage.md) | Capture modes, finishing a capture, pinning, history, scanning, upload, command line |
| [Annotation tools](docs/annotation-tools.md) | Every tool, selection editing and the export frame |
| [Shortcuts](docs/shortcuts.md) | Default key bindings and how to change them |
| [Configuration](docs/configuration.md) | Configuration file, settings window, environment variables, data locations |
| [OCR and translation](docs/ocr-and-translation.md) | Models, runtime, result window, translation services |
| [Screen recording](docs/recording.md) | Formats, audio, control commands, platform paths |
| [Desktop integration](docs/desktop-integration.md) | Compositor key bindings, global shortcut, tray, background service |
| [Platform support](docs/platform-support.md) | Per-desktop capabilities and limits |
| [Interface fonts](doc/ui-fonts.md) | Fontconfig matching and font rendering on Linux |
| [Development](docs/development.md) | Repository layout, architecture, tests, packaging |

Chinese versions are in [docs/zh-CN](docs/zh-CN/README.md).

## Contributing

Bug reports and pull requests are welcome in the
[issue tracker](https://github.com/jswysnemc/mark-shot/issues). Include the desktop environment,
the display protocol and the output of `mark-shot --version` in bug reports.
[Development](docs/development.md) describes the checks a change is expected to pass.

## Acknowledgments

Thanks to all [contributors](https://github.com/jswysnemc/mark-shot/graphs/contributors) who have
submitted pull requests to Mark Shot:

- **0.2.10:** [@AJcubes](https://github.com/AJcubes) (#249–#256),
  [@KIDult2226](https://github.com/KIDult2226) (#260–#263),
  [@eacheat53](https://github.com/eacheat53) (#258),
  [@mengdehong](https://github.com/mengdehong) (#247)
- **0.2.11:** [@eacheat53](https://github.com/eacheat53) (#267)
- **0.2.9:** [@brucexiaok](https://github.com/brucexiaok) (#246)
- **Previous releases:** [@Crescentm](https://github.com/Crescentm),
  [@Asanilo](https://github.com/Asanilo),
  [@hup2c](https://github.com/hup2c),
  [@VedaChen](https://github.com/VedaChen),
  [@mlfc666](https://github.com/mlfc666),
  [@poiuntwl](https://github.com/poiuntwl),
  [@suinxinliulang](https://github.com/suinxinliulang),
  [@522247020](https://github.com/522247020),
  [@chengongliang](https://github.com/chengongliang),
  [@arkhan](https://github.com/arkhan),
  [@san-ren](https://github.com/san-ren),
  [@IAKSH](https://github.com/IAKSH),
  [@eacheat53](https://github.com/eacheat53),
  [@moliyu](https://github.com/moliyu),
  [@GodKeawa](https://github.com/GodKeawa),
  [@arpagon](https://github.com/arpagon),
  [@sommio](https://github.com/sommio),
  [@vlenio](https://github.com/vlenio),
  [@with1874](https://github.com/with1874),
  [@FitzzZOwO](https://github.com/FitzzZOwO),
  [@webfrogs](https://github.com/webfrogs),
  [@tystudio-26020701](https://github.com/tystudio-26020701),
  [@JimMoen](https://github.com/JimMoen),
  [@kogekiplay](https://github.com/kogekiplay),
  [@suif4599](https://github.com/suif4599),
  [@everyx](https://github.com/everyx),
  [@rsp4jack](https://github.com/rsp4jack),
  [@chenydev](https://github.com/chenydev),
  [@starknt](https://github.com/starknt),
  [@changye-chen](https://github.com/changye-chen),
  [@mengdehong](https://github.com/mengdehong)

## Links

- [LINUX DO](https://linux.do/)

## License

Mark Shot is dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your
option. The native Wayland interface, the capture backends and parts of the editor are based on
LumineCapture, which uses the same dual license. Bundled fonts are covered by the SIL Open Font
License ([Inter](assets/fonts/LICENSE-OFL.txt),
[Mark Shot Numerals](assets/fonts/LICENSE-NUMERALS.txt)); toolbar icons are covered by the
[MIT license](assets/icons/mark-shot/LICENSE).
