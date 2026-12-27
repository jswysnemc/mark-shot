<div align="center">
  <img src="assets/hicolor/scalable/apps/mark-shot.svg" alt="Mark Shot 标志" width="112" />
  <h1>Mark Shot</h1>
  <p>面向 Linux、Windows 与 macOS 的原生截图、标注、屏幕录制与贴图工具。</p>
  <p><a href="README.md">English</a> | <strong>简体中文</strong></p>
  <p>
    <a href="https://mark-shot.github.io/zh-cn/">
      <img src="https://img.shields.io/badge/website-mark--shot.github.io-0d9488?labelColor=4a5054&style=flat-square" alt="官方网站" />
    </a>
    <a href="https://github.com/jswysnemc/mark-shot/releases">
      <img src="https://img.shields.io/github/v/release/jswysnemc/mark-shot?color=6da0f2&labelColor=4a5054&label=release&style=flat-square&logo=github" alt="发行版本" />
    </a>
    <a href="https://gitter.im/mark-shot/community">
      <img src="https://img.shields.io/badge/gitter-join%20chat-46bc99?labelColor=4a5054&style=flat-square&logo=gitter" alt="Gitter" />
    </a>
    <img src="https://img.shields.io/badge/language-Rust-dfb56c?labelColor=4a5054&style=flat-square&logo=rust" alt="语言：Rust" />
    <img src="https://img.shields.io/badge/platform-Linux%20%7C%20Windows%20%7C%20macOS-28c0e7?labelColor=4a5054&style=flat-square" alt="平台：Linux、Windows、macOS" />
    <img src="https://img.shields.io/badge/display-Wayland%20%7C%20X11-9979d9?labelColor=4a5054&style=flat-square" alt="显示协议：Wayland、X11" />
    <img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-92d076?labelColor=4a5054&style=flat-square" alt="许可：MIT 或 Apache-2.0" />
  </p>
</div>

Mark Shot 冻结屏幕画面，由用户框选区域并添加标注，然后复制、保存、贴图、识别文字、翻译或上传。
程序使用 Rust 编写，界面由自身的软件渲染器绘制，不依赖 Qt、GTK 或 WebView。

> **当前状态。** `main` 分支为原生 Rust 实现，0.1.x Qt 实现保留在
> [`qt-old`](https://github.com/jswysnemc/mark-shot/tree/qt-old) 分支。
> Linux（Wayland 与 X11）是主要目标平台。Windows 使用 Windows Graphics Capture，
> 在不可用时回退到 GDI，支持逐显示器 DPI 和原生 WinRT 通知；已在 Windows 11 的
> 100% 与 150% 缩放环境验证，混合 DPI 多屏布局和第三方输入法仍属实验性。
> macOS 15 及以上通过 ScreenCaptureKit 与 AppKit 提供原生支持，安装包由源码构建。

## 功能

| 类别 | 内容 |
| --- | --- |
| 截图 | 区域、多选区、活动窗口、显示器与整桌面截图；延时截图；带细节与全览预览的滚动长截图；输出 JSON 报告的无界面脚本截图 |
| 标注 | 画笔、荧光笔、直线与曲线、可配置箭头、支持拖动圆角把手的矩形、椭圆、24 种形状标记、序号、文字、遮挡滤镜、放大镜、尺子、激光笔与取色器 |
| 编辑 | 移动、缩放与旋转标注，多选，撤销与重做，画布缩放平移，带留白和阴影的导出外框；经典双栏或简洁单栏工具栏；Wayland 触控输入 |
| 贴图 | 置顶显示截图、图片文件或剪贴板内容（图片、HTML/RTF 富文本或文字）；保留设备像素比，支持原位编辑、在全屏原图上重新框选、外部程序打开、可选剪贴板贴图全局快捷键以及 Wayland 触控拖动 |
| 文字识别 | 内置 MNN 本地 PP-OCRv5 与 DeepSeek OCR 接口；可编辑结果窗口；公式视图与 LaTeX 复制；表格支持多格选择并导出为 TSV、CSV、Markdown、HTML 和 LaTeX |
| 翻译 | 哔哩哔哩 Index-Translate、OpenAI、Anthropic、Gemini、腾讯、百度、有道，或自定义命令 |
| 录制 | MP4、MKV 与 GIF；默认 H.264，支持可选的 AV1 导出；暂停与继续；系统声音、麦克风，macOS 支持两者混录；硬件可用时使用硬件编码；录制区域外围提供可穿透边框 |
| 历史 | 截图历史窗口，提供缩略图与预览，支持复制、贴图、另存为、编辑、在原全屏画面上重新框选、删除与清空 |
| 其他 | 二维码与条形码识别、图片上传、托盘图标与后台服务、全局快捷键（含可选的 Windows 系统保留键接管）、登录时启动、内置检查更新与升级程序、浅色/深色/跟随系统主题与自定义配色及可选 Matugen 模板；截图可保存为 PNG 或无损 JPEG XL |

## 平台支持

| 平台 | 截图方式 | 说明 |
| --- | --- | --- |
| Wayland：niri、Sway 等 wlroots 合成器 | ext-image-copy-capture、wlr-screencopy，可回退到门户 | niri 与 Sway 支持窗口吸附；layer-shell 覆盖层与触控输入 |
| Wayland：KDE Plasma | KWin ScreenShot2，可回退到门户 | 通过 KWin 快照脚本识别窗口；layer-shell 或 xdg-shell |
| Wayland：GNOME | 桌面门户与 PipeWire | 可选贴图扩展；不支持原生活动窗口截图与窗口吸附 |
| X11 | XGetImage 与 RandR | 通过 EWMH 支持窗口吸附；XIM 文字输入；CLIPBOARD 与 PRIMARY |
| Windows | Windows Graphics Capture，可回退到 GDI | 逐显示器 DPI、WinRT 通知、系统保留键接管；混合 DPI 与第三方输入法属实验性 |
| macOS 15 及以上 | ScreenCaptureKit | AppKit 窗口、菜单栏、全局快捷键、系统声音与麦克风混录；构建 DMG 并授予录屏权限 |

各桌面的能力与已知限制见[平台支持](docs/zh-CN/platform-support.md)。

GNOME Wayland 可在本仓库目录执行 `bash scripts/install-gnome-pin-extension.sh`，
注销并重新登录后执行 `gnome-extensions enable mark-shot-pin@jswysnemc`。
该可选扩展会保留贴图选区位置、在贴图窗口菜单中切换“总在最前”、在截图编辑器全屏时临时降低
贴图层级，并在多屏单显示器模式（`--monitor` 或 `freeze_scope = "cursor-screen"`）下提供光标
所在显示器定位。Linux 安装包已包含该扩展；**设置 → 贴图与外框 → Mark Shot Pin 安装引导**可
打开这些说明。独占全屏窗口仍可能遮挡贴图。其他 Wayland 合成器需要提供 `wlr-layer-shell`，
程序才能控制贴图置顶。

## 安装

### 1. 包管理器快速安装（推荐）

#### Arch Linux（AUR）

Mark Shot 在 Arch Linux 用户软件仓库（AUR）提供预编译包 `mark-shot-bin` 与源码包
`mark-shot`（两者二选一，推荐无需本地编译的预编译包）：

```sh
# 方式 A（推荐）：安装预编译版本
yay -S mark-shot-bin
# 或使用 paru
paru -S mark-shot-bin
```

如需在本地由源码编译，使用源码包：

```sh
# 方式 B（二选一）：从源码构建安装
yay -S mark-shot
```

正式版在 GitHub Releases 公开后会自动同步更新 AUR 中的 `mark-shot` 与 `mark-shot-bin`。
安装前可使用 `yay -Si mark-shot-bin` 核对当前版本，或直接从 Releases 页面下载对应架构的
`mark-shot-bin-*.pkg.tar.zst`，再通过 `sudo pacman -U` 安装。

#### Debian / Ubuntu

在 [Releases](https://github.com/jswysnemc/mark-shot/releases) 页面按系统版本与硬件架构下载
对应的 `.deb` 安装包。Debian 12/13 与 Ubuntu 24.04/26.04 均提供 amd64 与 arm64 安装包。
例如在 Ubuntu 24.04（amd64）下执行：

```sh
sudo apt install ./mark-shot_0.2.11-1_amd64.ubuntu24.04.deb
```

请按实际使用的系统版本与架构替换文件名。

#### Fedora 43

当前 RPM 安装包针对 Fedora 43 的 x86_64 与 aarch64 构建。在
[Releases](https://github.com/jswysnemc/mark-shot/releases) 页面下载对应架构的 `.rpm` 文件后执行：

```sh
sudo dnf install ./mark-shot-0.2.11-1.fc43.x86_64.rpm
```

#### Linux 一键安装脚本

自动识别发行版与架构、校验 SHA-256，并完成安装、升级或卸载：

```sh
curl -fsSL https://raw.githubusercontent.com/jswysnemc/mark-shot/main/scripts/install.sh | bash
```

#### Nix / NixOS

使用 Flake 直接运行或加入系统配置：

```sh
nix run github:jswysnemc/mark-shot
```

软件包内容、检查项与 NixOS 用法见 [Nix](docs/zh-CN/nix.md)。

### 2. 通用包与独立文件

- **AppImage**：下载 `mark-shot-native-*-linux-x86_64.AppImage`，添加可执行权限后直接运行：
  ```sh
  chmod +x mark-shot-native-*-linux-x86_64.AppImage
  ./mark-shot-native-*-linux-x86_64.AppImage
  ```
- **Flatpak**：下载 `.flatpak` 单文件安装包，执行
  `flatpak install mark-shot-native-*-linux-x86_64.flatpak`。
- **便携归档**：在 [Releases](https://github.com/jswysnemc/mark-shot/releases) 页面下载 Linux
  `.tar.gz`（x86_64 或 aarch64）或 Windows `.zip` 便携包，解压后直接运行。
- **Windows 安装程序**：下载 `mark-shot-native-*-windows-x86_64-msvc-setup.exe` 并运行安装向导，
  也可以使用便携 ZIP。
- **macOS**：按[安装说明](docs/zh-CN/installation.md#macos)从源码构建应用与 DMG。

发布页面的折叠列表展示全部安装包文件及 SHA-256 校验摘要。完整校验方法与包格式详情见
[安装说明](docs/zh-CN/installation.md)。

### 3. 从源码构建

从源码构建需要 Rust 1.95 或更新版本；`rustup` 会按 `rust-toolchain.toml` 自动选用固定的工具链。

```sh
git clone https://github.com/jswysnemc/mark-shot.git
cd mark-shot
bash scripts/packaging/install_dependencies.sh   # Debian、Ubuntu、Fedora 或 Arch
cargo build --release --locked
./target/release/mark-shot --help
```

预编译安装包已包含录制媒体库。从源码构建时还需单独构建媒体库，具体步骤及各发行版的依赖见
[安装说明](docs/zh-CN/installation.md)。

## 快速开始

```sh
mark-shot                    # 框选区域后进入标注
mark-shot -r -t c            # 拖动选区并立即复制
mark-shot -m -f -t s         # 保存指针所在的显示器画面
mark-shot -w -t c            # 截取活动窗口并复制
mark-shot --scroll           # 滚动长截图
mark-shot --ocr              # 识别选区内的文字
mark-shot --record           # 打开录制控制窗口
mark-shot --history          # 打开截图历史
mark-shot --pin-clipboard    # 把剪贴板中的图片、富文本或文字贴到屏幕上
mark-shot picture.png        # 标注已有图片
mark-shot --settings         # 打开设置
```

可以在合成器中把 `mark-shot` 绑定到按键，也可以在设置窗口启用内置的全局快捷键和托盘图标。
编辑器中 `Enter` 完成截图，`Ctrl+C` 复制，`Ctrl+S` 保存，`Ctrl+H` 打开历史，
`Ctrl+P` 贴图，`Esc` 取消。工具栏可在经典双栏布局与带分组菜单的简洁单栏布局之间切换。

在 macOS 上，从“应用程序”打开 **Mark Shot** 即可截图。在编辑器中按 `⌘C` 复制、`⌘S` 保存、
`⌘P` 贴图、`⌘,` 打开[设置](docs/zh-CN/configuration.md)。

## 文档

| 文档 | 内容 |
| --- | --- |
| [安装说明](docs/zh-CN/installation.md) | 构建依赖、构建步骤、媒体库、安装包 |
| [Nix](docs/zh-CN/nix.md) | 原生软件包、开发环境和 Flake 验证 |
| [使用说明](docs/zh-CN/usage.md) | 截图方式、完成截图、贴图、历史、扫码、上传、命令行 |
| [标注工具](docs/zh-CN/annotation-tools.md) | 全部工具、选中后的编辑操作、导出外框 |
| [快捷键](docs/zh-CN/shortcuts.md) | 默认按键及修改方法 |
| [配置](docs/zh-CN/configuration.md) | 配置文件、设置窗口、环境变量、数据位置 |
| [文字识别与翻译](docs/zh-CN/ocr-and-translation.md) | 模型、推理库、结果窗口、翻译服务 |
| [屏幕录制](docs/zh-CN/recording.md) | 格式、音频、控制命令、各平台实现 |
| [桌面集成](docs/zh-CN/desktop-integration.md) | 合成器按键绑定、全局快捷键、托盘、后台服务 |
| [平台支持](docs/zh-CN/platform-support.md) | 各桌面的能力与限制 |
| [界面字体](doc/zh-CN/ui-fonts.md) | Linux 界面字体匹配与 Fontconfig 渲染配置 |
| [开发说明](docs/zh-CN/development.md) | 仓库结构、架构、测试、打包 |

英文版本位于 [docs](docs/README.md)。

## 参与贡献

缺陷报告和合并请求请提交到[问题跟踪页](https://github.com/jswysnemc/mark-shot/issues)。
报告缺陷时请附上桌面环境、显示协议和 `mark-shot --version` 的输出。
[开发说明](docs/zh-CN/development.md)列出了提交修改前需要通过的检查。

## 致谢

感谢所有为 Mark Shot 提交 Pull Request 的[贡献者](https://github.com/jswysnemc/mark-shot/graphs/contributors)：

- **0.2.10：** [@AJcubes](https://github.com/AJcubes)（#249–#256）、
  [@KIDult2226](https://github.com/KIDult2226)（#260–#263）、
  [@eacheat53](https://github.com/eacheat53)（#258）、
  [@mengdehong](https://github.com/mengdehong)（#247）
- **0.2.11：** [@eacheat53](https://github.com/eacheat53)（#267）
- **0.2.9：** [@brucexiaok](https://github.com/brucexiaok)（#246）
- **历史版本：** [@Crescentm](https://github.com/Crescentm)、
  [@Asanilo](https://github.com/Asanilo)、
  [@hup2c](https://github.com/hup2c)、
  [@VedaChen](https://github.com/VedaChen)、
  [@mlfc666](https://github.com/mlfc666)、
  [@poiuntwl](https://github.com/poiuntwl)、
  [@suinxinliulang](https://github.com/suinxinliulang)、
  [@522247020](https://github.com/522247020)、
  [@chengongliang](https://github.com/chengongliang)、
  [@arkhan](https://github.com/arkhan)、
  [@san-ren](https://github.com/san-ren)、
  [@IAKSH](https://github.com/IAKSH)、
  [@eacheat53](https://github.com/eacheat53)、
  [@moliyu](https://github.com/moliyu)、
  [@GodKeawa](https://github.com/GodKeawa)、
  [@arpagon](https://github.com/arpagon)、
  [@sommio](https://github.com/sommio)、
  [@vlenio](https://github.com/vlenio)、
  [@with1874](https://github.com/with1874)、
  [@FitzzZOwO](https://github.com/FitzzZOwO)、
  [@webfrogs](https://github.com/webfrogs)、
  [@tystudio-26020701](https://github.com/tystudio-26020701)、
  [@JimMoen](https://github.com/JimMoen)、
  [@kogekiplay](https://github.com/kogekiplay)、
  [@suif4599](https://github.com/suif4599)、
  [@everyx](https://github.com/everyx)、
  [@rsp4jack](https://github.com/rsp4jack)、
  [@chenydev](https://github.com/chenydev)、
  [@starknt](https://github.com/starknt)、
  [@changye-chen](https://github.com/changye-chen)、
  [@mengdehong](https://github.com/mengdehong)

## 友情链接

- [LINUX DO](https://linux.do/)

## 许可

Mark Shot 采用 [MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE) 双许可，可任选其一。
原生 Wayland 界面、截图后端和部分编辑器代码基于 LumineCapture，后者采用相同的双许可。
内置字体采用 SIL Open Font License（[Inter](assets/fonts/LICENSE-OFL.txt)、
[Mark Shot Numerals](assets/fonts/LICENSE-NUMERALS.txt)），工具栏图标采用
[MIT 许可](assets/icons/mark-shot/LICENSE)。
