# Desktop integration

**English** | [简体中文](zh-CN/desktop-integration.md)

There are two ways to start a capture with a key: bind the `mark-shot` command in your compositor,
or let Mark Shot register a global shortcut itself. The first is the simplest on tiling
compositors; the second works without editing compositor configuration.

## Binding a key in the compositor

**niri** (`~/.config/niri/config.kdl`)

```kdl
binds {
    Print { spawn "mark-shot"; }
    Shift+Print { spawn "mark-shot" "--scroll"; }
}
```

**Sway** (`~/.config/sway/config`)

```text
bindsym Print exec mark-shot
bindsym Shift+Print exec mark-shot --scroll
```

**Hyprland** (`~/.config/hypr/hyprland.conf`)

```text
bind = , Print, exec, mark-shot
bind = SHIFT, Print, exec, mark-shot --scroll
```

On GNOME and KDE, add a custom shortcut in the system keyboard settings and enter `mark-shot` as
the command.

## Built-in global shortcut and tray icon

Both are off by default on Linux and macOS. Windows enables the tray and PrintScreen shortcut by default. These can be changed in the settings window:

- **Settings → Shortcuts** enables the global capture shortcut. Click the key field and press the
  combination. The default is `PrintScreen` on Linux and Windows.
- The editor's **Record video** shortcut `Ctrl+Shift+R` also works globally: press it in any app to
  open capture directly in recording region selection. Rebind or clear it under **Settings →
  Shortcuts**.
- The editor's **Stop and save recording** shortcut `Ctrl+Shift+E` is global too: while recording,
  press it in any app to stop without opening the capture interface.
- **Settings → Appearance** enables the tray icon. Its menu offers capture, pin clipboard, screen
  recording, settings and quit.

```toml
[desktop]
tray_enabled = true
shortcuts_enabled = true
screenshot_shortcut = "Ctrl+Shift+S"
```

| Platform | Global shortcut | Tray |
| --- | --- | --- |
| Linux X11 | Registered directly; a conflict is reported as a failure | StatusNotifierItem |
| Linux Wayland | XDG GlobalShortcuts portal; the desktop may ask for confirmation and decides the final combination | StatusNotifierItem |
| macOS | Registered directly | Menu bar |
| Windows | Registered directly; system-reserved keys use a low-level keyboard hook | Notification area |

The settings window shows whether registration succeeded. Notes:

- On Wayland, the shortcut requires a portal that implements GlobalShortcuts. Without one,
  registration fails and a compositor binding is the alternative.
- GNOME has no tray area by default. Install an extension that supports StatusNotifierItem, such
  as AppIndicator support.
- If the desktop already uses `PrintScreen`, pick a free combination.

### macOS

In the capture editor, press `⌘,` to open Settings. Turn on **Show menu bar icon** under
**Appearance** or **Enable global capture and recording shortcuts** under **Shortcuts**.
The switches work independently.

Global shortcuts use Control (`⌃`). The defaults are `⌃⇧4` for a screenshot, `⌃⇧3` for the active
window, `⌃⇧R` to select a recording region and `⌃⇧E` to stop and save. In the editor,
the corresponding recording shortcuts are `⇧⌘R` and `⇧⌘E`.

### Windows-reserved keys (Win+Shift+S and Print Screen)

Windows reserves `Win+Shift+S` and bare `Print Screen` for the Snipping Tool, so
`RegisterHotKey` cannot claim them, and setting the global shortcut to `Win+Shift+S` alone still
opens the Snipping Tool. Two independent toggles in **Settings → Shortcuts** opt in to taking
them over:

- **Use Mark Shot for Win+Shift+S** maps `Win+Shift+S` to a capture.
- **Use Mark Shot for Print Screen** maps bare `Print Screen` to a capture. `Alt+PrintScreen`
  is never claimed and still reaches the active-window shortcut.

Both are off by default and only add system keys on top of the configured shortcut. When the
configured shortcut itself is one of these reserved keys, Mark Shot already uses the hook for it.
They are implemented with a low-level keyboard hook and only act while Mark Shot is running:

- The hook is not delivered while an elevated window has focus (UIPI), so the Snipping Tool may
  still appear there.
- Some security tools flag keyboard hooks.
- While a shortcut field in Settings is being edited the background service is paused, so the
  system tool can appear; use the toggles for everyday use.
- When another application is full screen in the foreground, such as a remote-desktop client,
  both keys are passed through instead of being captured, so the other tool keeps receiving
  them exactly as it did with the Snipping Tool. On an ordinary desktop or with windowed apps
  the toggles still capture them.

```toml
[desktop]
take_over_win_shift_s = false
take_over_print_screen = false
```

## Background service

When the tray or the global shortcut is enabled, a small background service holds the
registration. It starts automatically with the settings window or the editor, and keeps running
after they close. Choosing **Quit** in the tray menu stops it; turning both switches off stops it
as well.

Enable **Settings → Appearance → Launch at login** to start the background service after signing
in. This switch is off by default and updates the current user's startup entry immediately.
Windows uses a `MarkShot` value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`;
Linux uses `~/.config/autostart/io.github.jswysnemc.MarkShot.desktop` (or `XDG_CONFIG_HOME`).
macOS uses a LaunchAgent at `~/Library/LaunchAgents/io.github.jswysnemc.MarkShot.plist`.
The entry preserves the current configuration path; AppImage uses its original image file.
Disabling the switch removes the entry. Flatpak does not support this switch yet.

You can also start the service from your session configuration:

```sh
mark-shot --background
```

For example, in niri:

```kdl
spawn-at-startup "mark-shot" "--background"
```

Explicit background startup restores the tray if both saved switches are disabled.

## Editor window type

On Wayland the editor can be a layer-shell overlay or a normal fullscreen window:

```toml
[general]
overlay = "auto"    # auto | window | layer
```

| Value | Behaviour |
| --- | --- |
| `window` | A fullscreen window that can be moved to another workspace or minimized |
| `layer` | Drawn above everything until the capture ends |
| `auto` | `layer` on niri and COSMIC, `window` elsewhere |

`mark-shot --xdg-window` forces a normal window for one run.

## Opening images

The desktop entry registers Mark Shot for PNG, JPEG and WebP files, so "Open with Mark Shot" in a
file manager opens the image in the editor. The same works from a terminal:

```sh
mark-shot picture.png
```

## Notifications

Mark Shot sends a desktop notification when a capture is saved or fails. Disable them in the
settings window, in `[notifications]`, or for one run with `--nonotify`. On Windows, notifications
are native toasts, and clicking one for a saved screenshot opens that image in the editor.

On Windows, launching the executable without arguments starts the background service without a console or capture window.
Use `--capture` for immediate capture. Explicit background startup restores the tray if both saved switches are disabled.
A one-shot standby process prepares fonts, reads current settings only after activation, and is replaced after capture.
