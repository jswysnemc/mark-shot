# 平台支持

[English](../platform-support.md) | **简体中文**

Mark Shot 根据当前桌面实际提供的协议选择后端，不依据发行版或桌面的名称。
获取像素、枚举窗口和保持窗口置顶是相互独立的能力，因此可能出现其中一项可用而另一项不可用的情况。

## 概览

| 环境 | 截图 | 编辑器窗口 | 剪贴板 |
| --- | --- | --- | --- |
| niri、Sway 等 wlroots 合成器 | ext-image-copy-capture、wlr-screencopy，可回退到门户 | layer-shell 或 xdg-shell | ext 或 wlr 数据控制协议 |
| KDE Plasma（Wayland） | KWin ScreenShot2，其次为上述协议 | layer-shell 或 xdg-shell | 数据控制协议，可回退到 Xwayland |
| GNOME（Wayland） | ScreenCast 门户与 PipeWire | xdg-shell | Xwayland 选择区桥接 |
| X11 | XGetImage、RandR，指针使用 XFixes | 原生 X11 窗口 | CLIPBOARD 与 PRIMARY |
| macOS 15 及以上 | ScreenCaptureKit | AppKit | 系统剪贴板 |
| Windows | Windows Graphics Capture，可回退到 GDI | 原生窗口 | 系统剪贴板：PNG、DIBV5、Unicode 文本 |

在 Linux 上，会话类型决定使用的协议。Wayland 会话即使设置了 `DISPLAY` 也使用 Wayland，
因为 Xwayland 无法获取 Wayland 桌面的画面。`MARK_SHOT_BACKEND` 和 `MARK_SHOT_CAPTURE`
可以覆盖自动选择，见[配置](configuration.md#环境变量)。

## 功能对照

| 功能 | wlroots、niri | KDE Wayland | GNOME Wayland | X11 | Windows / macOS |
| --- | --- | --- | --- | --- | --- |
| 区域与全屏截图 | 支持 | 支持 | 支持，通过门户 | 支持 | 支持 |
| 多显示器截图 | 支持 | 支持 | 支持 | 支持 | 支持 |
| 活动窗口截图（`-w`） | 仅 niri，且必须复制 | 支持 | 不支持 | 支持 | 支持 |
| 框选时吸附窗口 | niri 与 Sway | 支持 | 不支持 | 支持 | 支持 |
| 界面区域识别 | 支持 | 支持 | 支持 | 支持 | 支持 |
| 贴图置顶 | 需要 layer-shell | 需要 layer-shell | 不支持 | 支持 | 支持 |
| 全局快捷键 | 门户 | 门户 | 门户 | 支持 | 支持 |
| 托盘图标 | 支持 | 支持 | 需要扩展 | 支持 | 支持 |
| 屏幕录制 | 支持 | 支持 | 通过门户 | 支持 | 支持 |

文字输入法在 Wayland 上通过 text-input-v3 支持（覆盖文字标注、Layer 覆盖层及设置和弹窗中的单行输入框），在 X11 上通过 XIM 支持。
“另存为”在 Linux 上调用 `org.freedesktop.portal.FileChooser` 门户，在 Windows 上调用原生 `IFileSaveDialog`，在 macOS 上调用 `NSSavePanel`。

“界面区域识别”在所有平台上都可从冻结画面查找矩形区域。Windows 同时启用区域识别与窗口识别时，
还会使用 UI Automation 提供的控件边界与祖先路径。
“吸附窗口”使用桌面提供的真实窗口几何信息，需要针对具体桌面的数据来源。

## 各环境说明

### niri、Sway 与 wlroots 合成器

- 窗口几何信息来自 niri 或 Sway 的 IPC。其他合成器目前没有窗口数据来源，只能使用图像识别和手动框选。
- 在 niri 上，活动窗口截图通过合成器自身的截图动作完成，该动作会写入剪贴板。
  因此完成动作必须包含复制：`mark-shot -w -t c`。
- 在 niri 上，编辑器默认使用 layer-shell 覆盖层，见[桌面集成](desktop-integration.md#编辑器窗口类型)。

### KDE Plasma

- 截图使用 KWin 的 ScreenShot2 接口。在 `[capture]` 中设置 `kde_kwin_screenshot = false`
  后改用桌面门户。
- KWin 通过一次性快照脚本提供可见窗口边界和堆叠顺序。
- KDE Wayland 虚拟机已验证截图、标注、贴图编辑、设置、录屏、长截图及快捷键，
  包括关闭图像识别后的窗口识别、遮挡和最小化过滤。

### GNOME

- 首次截图时门户会弹出对话框，由用户选择显示器。截图成功后授权会被记住；失效的恢复令牌会自动重试，
  热插拔显示器在门户授权后读取。缺少 `zwp_linux_dmabuf` 或 `xdg-output` 的沙箱会话会自动回退到共享内存缓冲与
  `wl_output` 逻辑几何。
- GNOME 不提供 layer-shell 和数据控制协议。Mark Shot 使用普通窗口，并通过 Xwayland 复制内容，
  因此剪贴板功能要求 Xwayland 可用。
- 缺少 `wlr-layer-shell` 时，GNOME 多屏下的单显示器模式（`--monitor` 或 `[capture] freeze_scope = "cursor-screen"`）会默认使用第一个输出。Linux 安装包已将可选的 `mark-shot-pin@jswysnemc` GNOME Shell 扩展安装至 `/usr/share/gnome-shell/extensions/`（源码构建可执行 `scripts/install-gnome-pin-extension.sh`），启用后既可保留贴图选区位置、在贴图窗口菜单中切换置顶、在截图编辑器全屏时临时降低贴图层级，也能通过 D-Bus 查询当前光标所在的显示器。该扩展可从**设置 → 贴图与外框 → Mark Shot Pin 安装引导**打开说明。
- GNOME 没有公开接口用于获取活动窗口和窗口几何信息，`-w` 与窗口吸附会报告不支持。
- 托盘需要提供 StatusNotifierItem 的扩展。
- GNOME Wayland 虚拟机回归覆盖门户截图、标注、贴图编辑、设置、录屏、长截图、快捷键、
  贴图定位与截图期间的层级恢复，以及通过 Xwayland 传输大 PNG。

### X11

- 截图使用物理像素，不按各显示器的 DPI 重新采样。
- 活动窗口截图包含前台窗口客户区的可见部分。
- 贴图置顶使用 `_NET_WM_STATE_ABOVE`，是否生效由窗口管理器决定。
- Xfce 4.20／Xorg 21.1.26 虚拟机已验证截图、客户区、指针、标注、贴图、设置、
  快捷键、录屏、长截图和大数据剪贴板传输。
- 显示器热插拔、混合 DPI 硬件、KDE X11 和旧版 GNOME Xorg 尚未验证。

### Windows

- 截图、编辑、剪贴板、保存、贴图、文字识别和录制均已使用 Windows 原生接口实现。
- 界面遵循各显示器 DPI：覆盖层文字、选区边框、放大镜、长截图控制和图片窗口按逻辑单位缩放，
  截图仍保留完整物理像素。混合 DPI 布局按各显示器自身比例定位；Windows 没有全局逻辑坐标系，
  跨不同比例显示器选择时可能有少量偏差。
- 通知使用原生 WinRT Toast，以 **Mark Shot** 名称和应用图标显示，并按当前用户注册应用标识，
  无需开始菜单快捷方式。开启**通知中显示缩略图**后会附带经过缩放的 PNG 预览（仅限图片文件），
  缓存于用户缓存目录；点击截图保存通知会在编辑器中打开该图片，点击处理程序会随每次通知
  按当前可执行文件路径重新注册，程序移动后仍可恢复。
- 截图优先使用 Windows Graphics Capture 并通过 D3D11 回读，画面与 DWM 合成后的桌面一致。
  无法关闭捕获边框或未能收到画面的系统会自动回退到 GDI；设置 `MARK_SHOT_CAPTURE=gdi`
  可强制使用回退路径。
- 活动窗口截图（`-w` 与活动窗口快捷键）读取窗口自身的合成画面，即使被遮挡也能完整截取；
  不可用时回退到可见的 DWM 边框范围。
- 可用两个默认关闭的开关接管 `Win+Shift+S` 和单独的 `PrintScreen`
  （见[桌面集成](desktop-integration.md)），`Alt+PrintScreen` 不会被占用。前台是其他程序的
  全屏窗口时这两个按键会透传，远程桌面等工具仍能照常接收。
- 默认的 `Alt+PrintScreen` 会注册为第二个全局快捷键，用于活动窗口截图；录屏与停止快捷键
  独立注册，冲突时不影响其他热键。
- 上传、翻译和用户扩展命令通过 `cmd.exe /C` 执行，并使用 Windows 参数引用规则，不再依赖 POSIX shell。
- 已有编辑窗口时再次截图会安静退出，与 Linux 后端的单次截图行为一致。
- 窗口吸附使用窗口列表、DWM 边框范围和 UI Automation。
- 组件选择缓存 UI Automation 路径，并由独立线程补充查询响应较慢的控件接口。`Tab` 切换整窗与组件，
  滚轮切换外层容器和内部组件。
- Windows 后端已在 Windows 11、100% 与 150% 缩放的真实设备上验证：截图、编辑器、贴图、通知、
  单实例转交以及系统保留按键接管均已实际运行。混合 DPI 的多显示器布局与第三方输入法
  尚未完成全部验证，请把这些组合视为实验性版本。

### macOS

- 截图和录屏都需要[录屏权限](installation.md#macos)。
- `-w` 直接截取活动窗口。手动框选时，选区可吸附到可见窗口。
- 在有刘海的显示器上，顶部模式栏会下移避开刘海，仍可选择整个屏幕。
- 菜单栏图标、全局快捷键与登录时启动的设置见[桌面集成](desktop-integration.md#macos)。

## 报告平台问题

报告缺陷时请附上以下信息：

```sh
mark-shot --version
echo "$XDG_SESSION_TYPE $XDG_CURRENT_DESKTOP"
mark-shot --list-displays
mark-shot --debug-log /tmp/mark-shot.log     # 重现问题后附上该文件
```
