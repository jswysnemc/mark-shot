# 桌面集成

[English](../desktop-integration.md) | **简体中文**

用按键启动截图有两种方式：在合成器中绑定 `mark-shot` 命令，或由 Mark Shot 自行注册全局快捷键。
前者在平铺式合成器上最简单，后者不需要修改合成器配置。

## 在合成器中绑定按键

**niri**（`~/.config/niri/config.kdl`）

```kdl
binds {
    Print { spawn "mark-shot"; }
    Shift+Print { spawn "mark-shot" "--scroll"; }
}
```

**Sway**（`~/.config/sway/config`）

```text
bindsym Print exec mark-shot
bindsym Shift+Print exec mark-shot --scroll
```

**Hyprland**（`~/.config/hypr/hyprland.conf`）

```text
bind = , Print, exec, mark-shot
bind = SHIFT, Print, exec, mark-shot --scroll
```

在 GNOME 和 KDE 上，请在系统的键盘设置中添加自定义快捷键，命令填写 `mark-shot`。

## 内置的全局快捷键与托盘图标

Linux 和 macOS 上两项功能默认关闭；Windows 上默认开启托盘和 `PrintScreen` 快捷键，可以在设置窗口修改：

- **设置 → 快捷键**用于启用全局截图快捷键。点击按键字段后按下组合键即可录入，Linux 和 Windows 默认使用 `PrintScreen`。
- 编辑器里的**选择录屏区域**快捷键 `Ctrl+Shift+R` 同时作为全局入口：在其他应用中按下即可打开截图界面并直接进入录屏框选。可在**设置 → 快捷键**中修改或清空。
- 编辑器里的**停止并保存录制**快捷键 `Ctrl+Shift+E` 也作为全局快捷键：录制期间在任何应用按下即可停止，无需打开截图界面。
- **设置 → 外观与语言**用于启用托盘图标。托盘菜单提供截图、剪贴板贴图、屏幕录制、设置和退出。

```toml
[desktop]
tray_enabled = true
shortcuts_enabled = true
screenshot_shortcut = "Ctrl+Shift+S"
```

| 平台 | 全局快捷键 | 托盘 |
| --- | --- | --- |
| Linux X11 | 直接注册，按键冲突时报告失败 | StatusNotifierItem |
| Linux Wayland | XDG GlobalShortcuts 门户；桌面可能要求确认，并决定最终的组合键 | StatusNotifierItem |
| macOS | 直接注册 | 菜单栏 |
| Windows | 直接注册；系统保留按键改用低级键盘钩子 | 通知区域 |

设置窗口会显示注册是否成功。补充说明：

- 在 Wayland 上，全局快捷键需要桌面门户实现 GlobalShortcuts 接口。缺少该接口时注册失败，
  可以改用合成器按键绑定。
- GNOME 默认没有托盘区域，需要安装支持 StatusNotifierItem 的扩展，例如 AppIndicator 支持扩展。
- 桌面已占用 `PrintScreen` 时，请选择其他未被占用的组合键。

### macOS

在截图编辑器中按 `⌘,` 打开设置。菜单栏图标和全局快捷键可分别通过
**外观与语言 → 显示菜单栏图标**和**快捷键 → 启用全局截图和录制快捷键**开启。

全局快捷键使用 Control（`⌃`）。默认按 `⌃⇧4` 截图、`⌃⇧3` 截取活动窗口、`⌃⇧R` 选择录屏区域、
`⌃⇧E` 停止并保存。在编辑器内，后两个操作对应 `⇧⌘R` 和 `⇧⌘E`。

### Windows 系统保留按键（Win+Shift+S 与 PrintScreen）

Windows 把 `Win+Shift+S` 和单独的 `PrintScreen` 保留给截图工具，`RegisterHotKey` 无法接管，
因此只把全局快捷键设为 `Win+Shift+S` 仍会打开系统截图工具。**设置 → 快捷键**中有两个互相
独立的开关可主动接管：

- **接管 Win+Shift+S 截图**：把 `Win+Shift+S` 映射为 Mark Shot 截图。
- **接管 PrintScreen 截图**：把单独的 `PrintScreen` 映射为 Mark Shot 截图；`Alt+PrintScreen`
  不会被占用，仍然触发活动窗口截图。

两个开关默认关闭，只在已配置快捷键的基础上增加系统按键；当已配置的快捷键本身就是这些
系统保留按键时，Mark Shot 已经会用钩子处理它。实现使用低级键盘钩子，仅在 Mark Shot 运行时生效：

- 前台是提权窗口时系统不会投递钩子（UIPI），该窗口中仍可能打开系统截图工具。
- 部分安全软件会把键盘钩子标记为可疑行为。
- 正在编辑设置中的快捷键字段时后台服务会暂停，此时可能打开系统截图工具；日常使用请用开关接管。
- 前台是其他程序的全屏窗口（例如远程桌面客户端）时，这两个按键会直接透传而不是被接管，
  其他工具保持与系统截图工具相同的接收方式；普通桌面或窗口化程序中开关仍然生效。

```toml
[desktop]
take_over_win_shift_s = false
take_over_print_screen = false
```

## 后台服务

启用托盘或全局快捷键后，由一个轻量的后台服务持有注册。打开设置窗口或编辑器时服务自动启动，
窗口关闭后继续运行。在托盘菜单中选择**退出**会停止服务，关闭两个开关也会停止服务。

在**设置 → 外观与语言 → 开机启动**中启用开关，登录系统后会自动启动后台服务。
该开关默认关闭，保存时立即更新当前用户的启动项；关闭后移除启动项。
Windows 使用 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 中的 `MarkShot` 值；
Linux 使用 `~/.config/autostart/io.github.jswysnemc.MarkShot.desktop`，设置了 `XDG_CONFIG_HOME` 时使用对应目录。
macOS 使用 `~/Library/LaunchAgents/io.github.jswysnemc.MarkShot.plist` 注册登录启动项。
启动项保留当前配置文件路径；AppImage 使用原始镜像文件。Flatpak 版本暂不支持此开关。

也可以在会话启动时手动运行服务：

```sh
mark-shot --background
```

以 niri 为例：

```kdl
spawn-at-startup "mark-shot" "--background"
```

若保存设置中两个开关都关闭，明确启动后台时会恢复托盘入口。
Windows 无参数启动会进入后台，不打开截图窗口或控制台；使用 `--capture` 直接进入截图。

Windows 后台会提前准备一次性截图进程，触发后才读取最新配置。取消或完成截图后会准备下一次，
待命期间不捕获屏幕。

## 编辑器窗口类型

在 Wayland 上，编辑器可以使用 layer-shell 覆盖层，也可以使用普通的全屏窗口：

```toml
[general]
overlay = "auto"    # auto | window | layer
```

| 取值 | 行为 |
| --- | --- |
| `window` | 全屏窗口，可以移动到其他工作区或最小化 |
| `layer` | 截图结束前始终绘制在所有内容上方 |
| `auto` | 在 niri 和 COSMIC 上使用 `layer`，在其他桌面使用 `window` |

`mark-shot --xdg-window` 仅对本次运行强制使用普通窗口。

## 打开图片

桌面入口文件把 Mark Shot 注册为 PNG、JPEG 和 WebP 文件的可选程序，因此在文件管理器中选择
“使用 Mark Shot 打开”即可在编辑器中打开图片。在终端中同样可以：

```sh
mark-shot picture.png
```

## 通知

截图保存成功或失败时，Mark Shot 会发送桌面通知。可以在设置窗口或 `[notifications]`
中关闭通知，也可以用 `--nonotify` 仅对本次运行关闭。在 Windows 上通知使用原生 Toast，
点击截图保存通知会在编辑器中打开对应图片。
