# 安装说明

[English](../installation.md) | **简体中文**

当前正式版为
[0.2.11](https://github.com/jswysnemc/mark-shot/releases/tag/v0.2.11)。
0.1.x 安装包属于此前的 Qt 实现，源码保留在 `qt-old` 分支。

## Linux 一键安装脚本

在 Debian、Ubuntu、Fedora、Arch Linux 或其他 x86_64/aarch64 Linux 系统上，可直接运行官方管理脚本完成安装、检查、升级与卸载。脚本会自动识别发行版与架构，校验 GitHub Releases 的 SHA-256 摘要，并安装对应安装包或便携归档：

```sh
curl -fsSL https://raw.githubusercontent.com/jswysnemc/mark-shot/main/scripts/install.sh | bash
```

也支持显式传入子命令与选项（`install`、`update`、`check`、`uninstall`、`--method`、`--version`、`--prefix`、`-y`、`-f`），例如一键升级：

```sh
curl -fsSL https://raw.githubusercontent.com/jswysnemc/mark-shot/main/scripts/install.sh | bash -s -- update -y
```

## 包管理器安装

### Arch Linux (AUR)

Mark Shot 在 Arch Linux 用户软件仓库（AUR）提供两种安装方式，选择其中一种即可：

- `mark-shot-bin`（推荐）：使用官方预编译资产，免去本地编译耗时与开发依赖。
- `mark-shot`：获取源码并在本地编译。

推荐使用 AUR 辅助工具安装预编译版本：

```sh
# 方式 A（推荐）：预编译版本
yay -S mark-shot-bin
# 或使用 paru
paru -S mark-shot-bin
```

若需在本地由源码构建安装：

```sh
# 方式 B（二选一）：从源码构建
yay -S mark-shot
```

正式版在 GitHub Releases 公开后会自动同步更新 AUR 中的 `mark-shot` 与 `mark-shot-bin`。安装前可通过 `yay -Si mark-shot-bin` 核对当前版本，或直接在发布页面下载对应架构的 `mark-shot-bin-*.pkg.tar.zst` 并使用 `sudo pacman -U` 安装。

### Nix / NixOS

通过 Flake 直接运行：

```sh
nix run github:jswysnemc/mark-shot
```

详细打包、验证与 NixOS 模块说明见 [Nix](nix.md)。

## 下载预编译安装包

在发布页面按发行版和架构选择安装包。当前提供 8 个 DEB 安装包、RPM 二进制包与源码包、
Arch 安装包、AppImage、Flatpak、Linux 便携归档和 Windows x86_64 归档。
预编译安装包已包含录制媒体库和许可声明，只有从源码构建时才需要 Rust。

Linux x86_64 便携归档解压后应保留完整目录：

```sh
tar -xzf mark-shot-native-0.2.11-linux-x86_64.tar.gz
./mark-shot-native-0.2.11-linux-x86_64/mark-shot
```

ARM64 使用 `linux-aarch64` 归档。Windows 解压完整 ZIP 后运行 `mark-shot.exe`，
不要将程序与随包提供的媒体库和资源文件分开。

## 校验下载文件

展开发布页面的 **Files and SHA-256 / 文件列表与 SHA-256**，核对完整摘要。
摘要文件和内部 JSON 元数据不再作为独立发布资产上传。

```sh
sha256sum mark-shot-native-0.2.11-linux-x86_64.tar.gz
```

Windows 使用 PowerShell：

```powershell
Get-FileHash .\mark-shot-native-0.2.11-windows-x86_64-msvc.zip -Algorithm SHA256
```

## 检查与升级

Mark Shot 会定期检查 GitHub Releases 最新稳定版（默认每 24 小时检查一次，不静默覆盖），下载安装前均强制校验 SHA-256 摘要。

- **设置窗口：** 打开**设置 → 关于**可手动检查更新、一键下载安装或跳过指定版本。
- **托盘菜单：** 点击**检查更新**即可立即查询。
- **命令行：** 支持 `mark-shot --check-update`、`mark-shot --update` 与 `mark-shot --skip-update <版本号>`。
- **支持的安装方式：** Windows 安装包/便携 ZIP 以及 Linux DEB/RPM/pacman/AppImage/便携包可直接完成升级；AUR 与 Flatpak 安装会提示对应包管理器升级命令。

发布文件名用 `.` 替换 `~`，以符合 GitHub 资产命名规则。
文件名规范化不改变安装包内容或包内版本。

macOS 需手动升级。若有匹配的安装包，更新检查会提示前往发布页下载。自行构建时请[重新生成 DMG](#macos)。
退出 Mark Shot 后，替换“应用程序”中的旧版本。

## 环境要求

以下环境要求和命令适用于从源码构建。

- x86_64 或 aarch64 的 Linux、x86_64 的 Windows，或 macOS 15 及以上版本
- Rust 1.95 或更新版本。仓库在 `rust-toolchain.toml` 中固定了工具链，`rustup` 会在首次构建时自动安装。
- 下文列出的开发库

## 构建依赖

`scripts/packaging/install_dependencies.sh` 可以在 Debian、Ubuntu、Fedora 和 Arch Linux
上安装全部依赖。脚本通过 `sudo` 调用系统包管理器：

```sh
bash scripts/packaging/install_dependencies.sh
```

也可以手动安装：

**Debian 与 Ubuntu**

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

## 构建

Nix 用户可以通过 `nix build` 构建原生程序，或通过 `nix develop` 进入开发环境。
软件包内容、验证命令和 NixOS 配置见 [Nix](nix.md)。

```sh
git clone https://github.com/jswysnemc/mark-shot.git
cd mark-shot
cargo build --release --locked
./target/release/mark-shot --version
```

构建结果是单个可执行文件 `target/release/mark-shot`。截图、标注、贴图、历史和扫码只需要这一个文件。

### 录制媒体库

屏幕录制需要加载独立的媒体库，`cargo build` 不会生成它。
[macOS](#macos) 的打包脚本会将媒体库放入应用。在 Linux 上，构建一次后把结果放到可执行文件旁的 `media` 目录：

```sh
bash scripts/media/build-libraries.sh linux
mkdir -p target/release/media
cp -r target/media-linux/. target/release/media/
```

脚本下载固定版本的 FFmpeg 与 OpenH264 源码归档，校验摘要后构建一个私有动态库，
不安装也不启动任何录制程序。

### 文字识别构建选项

默认构建已直接内置 MNN CPU 推理引擎，无需单独下载运行库；首次使用时只需在文字识别面板中按需下载语言模型。

| 命令 | 结果 |
| --- | --- |
| `cargo build --release --locked` | 默认方式，内置 MNN CPU 推理引擎，语言模型按需下载 |
| `cargo build --release --locked --no-default-features --features ocr-gpu` | 内置 MNN 引擎并启用 Vulkan GPU 加速 |

### Windows

使用 MSVC 工具链构建：

```sh
cargo build --release --locked --target x86_64-pc-windows-msvc
```

MKV 与 GIF 导出使用的媒体库是可选组件，需要在 Linux 上用
`bash scripts/media/build-libraries.sh windows` 交叉编译，该命令依赖 MinGW 工具链。
把构建结果放到 `mark-shot.exe` 旁的 `media` 文件夹。

### macOS

在 macOS 15 及以上版本安装 Xcode 命令行工具、Rust、CMake、Python 3、pkg-config、NASM、
`sha256sum`（Coreutils）和 `uvx`（uv）。在仓库根目录构建应用和录制媒体库，再按本机架构打包。

```sh
cargo build --release --locked
bash scripts/media/build-libraries.sh macos
bash scripts/packaging/build_macos.sh
```

1. 打开 `target/macos/` 下的 `.dmg`，将 **Mark Shot** 拖到“应用程序”，从那里启动。
2. 截图和录屏都需要在**系统设置 → 隐私与安全性 → 录屏与系统录音**中允许 **Mark Shot**，然后退出并重新打开。
   使用麦克风或[混录](recording.md#设置)时，还需在**麦克风**中授权。
3. 本地构建使用临时签名（ad hoc），更换版本后可能需要重新授权。若开关已打开仍反复弹窗，
   请从录屏权限列表中移除旧的 Mark Shot 条目，重新添加“应用程序”中的副本，再重启应用。

如果系统提示无法验证开发者，请先确认来源可信且下载文件完整，再按 [Apple 的说明](https://support.apple.com/zh-cn/102445)操作。

在终端中可直接调用应用内的可执行文件。通过命令行截图时，系统可能会要求为终端授权。

```sh
"/Applications/Mark Shot.app/Contents/MacOS/mark-shot" --settings
```

## 运行依赖

源码构建的程序会链接下列系统库。使用安装包时，这些依赖已在包中声明。

| 用途 | 库 |
| --- | --- |
| 核心 | glibc、fontconfig、libxkbcommon、libxkbcommon-x11、libxcb、OpenSSL |
| 截图与录制 | PipeWire、libpulse、libva、libdrm、Mesa（GBM） |
| 可选 | `xdg-desktop-portal` 用于门户截图和 Wayland 全局快捷键；Noto 字体用于显示中日韩文字 |

Mark Shot 不使用 Qt、GTK 或 WebView，也不启动 `grim`、`wl-copy`、`xclip`、`ffmpeg`
这类外部截图、剪贴板或编码工具。程序调用的外部命令只有 fontconfig 提供的 `fc-match`，
用于为文字标注匹配系统字体。

## 安装包

发布 `v*` 标签后，发布流程会构建下列安装包。每个 Linux 安装包都包含可执行文件、媒体库和许可声明。

| 格式 | 目标 | 文件名 |
| --- | --- | --- |
| DEB | Debian 12、13，Ubuntu 24.04、26.04；amd64 与 arm64 | `mark-shot_<版本>_<架构><后缀>.deb` |
| RPM | Fedora；x86_64 与 aarch64 | `mark-shot-<版本>-1.<发行版>.<架构>.rpm` |
| Arch 软件包 | x86_64 与 aarch64 | `mark-shot-bin-<版本>-1-<架构>.pkg.tar.zst` |
| AUR | `mark-shot`（源码构建）与 `mark-shot-bin`（预编译） | |
| AppImage | x86_64 | `mark-shot-native-<版本>-linux-x86_64.AppImage` |
| Flatpak 单文件包 | x86_64 | `mark-shot-native-<版本>-linux-x86_64.flatpak` |
| 便携归档 | Linux x86_64 与 aarch64 | `mark-shot-native-<版本>-linux-<架构>.tar.gz` |
| Windows 归档 | x86_64 MSVC | `mark-shot-native-<版本>-windows-x86_64-msvc.zip` |
| Windows 安装器 | x86_64 MSVC | `mark-shot-native-<版本>-windows-x86_64-msvc-setup.exe` |

Windows 构建工作流同时生成 ZIP 便携包和 Setup 安装包。安装包以当前用户权限安装到
`%LOCALAPPDATA%\Programs\Mark Shot`，包含相同运行依赖，并创建程序与设置的开始菜单入口。
卸载保留用户配置，仅在开机启动项指向本安装目录时移除注册。

安装包还会把安装目录追加到当前用户的 `PATH`（卸载时只移除该目录项），因此在新开的终端中
可直接使用 `mark-shot`、`mark-shot --ocr` 和 `mark-shot --help`。可执行文件使用图形子系统，
会连接到父控制台以显示终端输出。由于双击启动不带参数，Windows 上不带参数运行 `mark-shot`
仍会启动后台托盘服务；从终端截图请使用 `--ocr`、`-r` 或 `-f` 等参数。

安装后的目录布局如下：

```text
/usr/bin/mark-shot                      指向可执行文件的符号链接
/usr/lib/jswysnemc/mark-shot            可执行文件
/usr/lib/mark-shot/media/               媒体库及其源码和许可
/usr/share/applications/io.github.jswysnemc.MarkShot.desktop
/usr/share/icons/hicolor/scalable/apps/io.github.jswysnemc.MarkShot.svg
/usr/share/licenses/mark-shot/
```

在本地生成该布局的方法见[开发说明](development.md#打包)。

## 安装之后

1. 运行一次 `mark-shot`，确认当前桌面可以正常截图。
2. 为它绑定按键，见[桌面集成](desktop-integration.md)。
3. 运行 `mark-shot --settings`，选择主题、保存目录和完成动作。
