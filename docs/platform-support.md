# Platform support

**English** | [简体中文](zh-CN/platform-support.md)

Mark Shot chooses its backends from the protocols the running desktop actually offers, not from
the name of the distribution or desktop. Capturing pixels, listing windows and keeping a window on
top are separate capabilities, so one can work where another does not.

## Overview

| Environment | Screenshot | Editor window | Clipboard |
| --- | --- | --- | --- |
| niri, Sway and other wlroots compositors | ext-image-copy-capture, wlr-screencopy, portal as a fallback | layer-shell or xdg-shell | ext or wlr data-control |
| KDE Plasma (Wayland) | KWin ScreenShot2, then the protocols above | layer-shell or xdg-shell | data-control, Xwayland as a fallback |
| GNOME (Wayland) | ScreenCast portal with PipeWire | xdg-shell | Xwayland selection bridge |
| X11 | XGetImage, RandR, XFixes for the pointer | Native X11 window | CLIPBOARD and PRIMARY |
| macOS 15 or later | ScreenCaptureKit | AppKit | System pasteboard |
| Windows | Windows Graphics Capture, GDI as a fallback | Native window | System clipboard: PNG, DIBV5, Unicode text |

On Linux the session type decides the protocol. A Wayland session uses Wayland even when
`DISPLAY` is set, because Xwayland cannot see the Wayland desktop. `MARK_SHOT_BACKEND` and
`MARK_SHOT_CAPTURE` override the choice, see
[Configuration](configuration.md#environment-variables).

## Feature matrix

| Feature | wlroots, niri | KDE Wayland | GNOME Wayland | X11 | Windows / macOS |
| --- | --- | --- | --- | --- | --- |
| Region and full-screen capture | Yes | Yes | Yes, through the portal | Yes | Yes |
| Multi-monitor capture | Yes | Yes | Yes | Yes | Yes |
| Active window capture (`-w`) | niri only, requires copying | Yes | No | Yes | Yes |
| Window snapping while selecting | niri and Sway | Yes | No | Yes | Yes |
| Interface region detection | Yes | Yes | Yes | Yes | Yes |
| Pinned images always on top | With layer-shell | With layer-shell | No | Yes | Yes |
| Global shortcut | Portal | Portal | Portal | Yes | Yes |
| Tray icon | Yes | Yes | Needs an extension | Yes | Yes |
| Screen recording | Yes | Yes | Through the portal | Yes | Yes |

Text input methods are supported through text-input-v3 on Wayland (across text annotations,
Layer-shell overlays and single-line settings or dialog fields) and XIM on X11. **Save as** uses
`org.freedesktop.portal.FileChooser` on Linux, `IFileSaveDialog` on Windows and `NSSavePanel` on macOS.

"Interface region detection" finds rectangles in the frozen image on every platform. Windows
additionally uses UI Automation control boundaries and ancestor paths when both region and window
detection are enabled. "Window snapping" uses real window geometry from the desktop and needs a
desktop-specific source.

## Notes per environment

### niri, Sway and wlroots compositors

- Window geometry comes from the niri or Sway IPC. Other compositors have no window source yet and
  rely on image-based detection and manual selection.
- On niri the active window capture goes through the compositor's own screenshot action, which
  writes to the clipboard. The finish action must therefore include copy: `mark-shot -w -t c`.
- The editor uses a layer-shell overlay on niri by default, see
  [Desktop integration](desktop-integration.md#editor-window-type).

### KDE Plasma

- Capture uses KWin's ScreenShot2 interface. Set `kde_kwin_screenshot = false` in `[capture]` to
  use the desktop portal instead.
- KWin supplies visible window geometry and stacking through a temporary snapshot script.
- KDE Wayland VM regression covers capture, annotation, pin editing, settings, recording, scrolling
  capture and shortcuts, including window detection with image detection disabled.

### GNOME

- The first capture opens the portal dialog to choose a monitor. The permission is remembered
  after a successful capture; stale restore tokens are retried automatically and hot-plugged
  monitors are queried after portal authorization. Sandbox sessions without `zwp_linux_dmabuf` or
  `xdg-output` fall back cleanly to shared-memory buffers and logical `wl_output` geometry.
- GNOME does not offer layer-shell or data-control. Mark Shot uses a normal window and copies
  through Xwayland, so Xwayland must be available for clipboard support.
- Without `wlr-layer-shell`, single-monitor capture (`--monitor` or `[capture] freeze_scope = "cursor-screen"`)
  defaults to the first output on multi-monitor GNOME setups. Linux packages install the optional
  `mark-shot-pin@jswysnemc` GNOME Shell extension under `/usr/share/gnome-shell/extensions/` (or
  install from source via `scripts/install-gnome-pin-extension.sh`); enabling it keeps pins at
  their selection position, applies Always on Top from the pin window menu, temporarily lowers pins
  while a full-screen capture editor is open, and lets Mark Shot query the pointer's monitor via
  D-Bus. The extension is available through **Settings → Pins & frames → Mark Shot Pin setup
  guide**.
- There is no public interface for the active window or for window geometry, so `-w` and window
  snapping report that they are unsupported.
- The tray needs an extension that provides StatusNotifierItem.
- GNOME Wayland VM regression covers portal capture, annotation, pin editing, settings, recording,
  scrolling capture, shortcuts, pin positioning and stacking during capture, and large PNG
  transfers through Xwayland.

### X11

- Captures use physical pixels and are not resampled per monitor DPI.
- The active window capture contains the visible client area of the foreground window.
- Always-on-top pins use `_NET_WM_STATE_ABOVE`; the window manager decides whether to honour it.
- Xfce 4.20 / Xorg 21.1.26 VM regression covers capture, client geometry, pointer, annotation,
  pins, settings, shortcuts, recording, scrolling capture and large clipboard transfers.
- Monitor hotplug, mixed-DPI hardware, KDE X11 and older GNOME Xorg remain unverified.

### Windows

- Capture, editing, the clipboard, saving, pinning, OCR and recording are implemented with native
  Windows interfaces.
- The UI follows per-monitor DPI: overlay text, selection outlines, the magnifier, scroll controls
  and image windows are scaled from logical units while captures keep full physical pixels.
  Mixed-DPI layouts place each monitor by its own scale; global logical positions on Windows are
  approximate, so selections spanning two differently scaled monitors can be off by a small
  amount.
- Notifications are native WinRT toasts. They appear under **Mark Shot** with the app icon and are
  grouped in the notification centre; the app registers its identity under the current user, so a
  Start-menu shortcut is not required. When **Notification thumbnails** is enabled, a bounded PNG
  preview is attached (only for image files). Toast image files are cached under the user cache
  directory. Clicking a saved-screenshot toast opens the image in the editor; the click handler is
  re-registered from the current executable path on every toast so a moved executable recovers.
- Screenshot capture uses Windows Graphics Capture with a D3D11 readback, so the image matches the
  DWM-composited desktop. Systems that cannot suppress the capture border, or that fail to deliver a
  frame, automatically fall back to GDI; set `MARK_SHOT_CAPTURE=gdi` to force the fallback.
- Active-window capture (`-w` and the active-window shortcut) reads the window's own composited
  surface, so covered content is still captured; when that is unavailable it falls back to the
  visible DWM frame bounds.
- `Win+Shift+S` and bare `Print Screen` can be taken over from the Snipping Tool with two
  off-by-default toggles (see [Desktop integration](desktop-integration.md)). `Alt+PrintScreen`
  is never claimed. While another application is full screen in the foreground, both keys are
  passed through so remote-desktop clients and similar tools keep receiving them.
- The default `Alt+PrintScreen` binding is registered as a second global shortcut for
  active-window capture; record and stop shortcuts are optional and registered independently.
- Upload, translation and user extension commands run through `cmd.exe /C` with Windows argument
  quoting instead of a POSIX shell.
- Starting a second capture while an editor is already open exits quietly instead of reporting an
  error, matching the single-capture behaviour of the Linux backends.
- Window snapping uses the window list, DWM frame bounds and UI Automation.
- Control selection uses cached UI Automation paths, with a separate worker for slow-provider
  refinement. `Tab` selects the whole window; the wheel selects enclosing or nested controls.
- The Windows backend is verified on Windows 11 at 100% and 150% display scaling: capture,
  editor, pinning, toasts, single-instance forwarding and the reserved-shortcut toggles were
  exercised on real hardware. Mixed-DPI multi-monitor layouts and third-party input methods have
  not been fully verified, so treat those combinations as experimental.

### macOS

- Screenshots and recordings require [screen recording access](installation.md#macos).
- `-w` captures the active window. During region selection, Mark Shot snaps to visible windows.
- On displays with a camera notch, the mode bar sits below the notch. The full screen remains selectable.
- Enable the menu bar icon, global shortcuts and launch at login in [desktop settings](desktop-integration.md#macos).

## Reporting a platform problem

Include the following in a bug report:

```sh
mark-shot --version
echo "$XDG_SESSION_TYPE $XDG_CURRENT_DESKTOP"
mark-shot --list-displays
mark-shot --debug-log /tmp/mark-shot.log     # reproduce the problem, then attach the file
```
