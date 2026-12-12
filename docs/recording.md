# Screen recording

**English** | [简体中文](zh-CN/recording.md)

Mark Shot records one monitor, or a region of one monitor, as MP4, MKV or GIF. Capture and
encoding run inside the application; no external recorder is started.

A source build needs the media library first, see
[Installation](installation.md#recording-library). Packages include it; if the bundled library is
absent, Mark Shot also falls back to a system-installed copy and surfaces any startup error directly
in the recording UI.

In the macOS editor, use `⇧⌘R` for video, `⇧⌘G` for GIF, `⇧⌘P` to pause or resume and `⇧⌘E` to stop.
[Global shortcuts](desktop-integration.md#macos) use Control (`⌃`) and are off by default on macOS.

## Starting a recording

| From | How |
| --- | --- |
| Command line | `mark-shot --record` opens the controller; `mark-shot --record-select` goes straight to region selection |
| Global shortcut | `Ctrl+Shift+R` opens capture directly in recording region selection |
| Tray | Screen recording → Start recording |
| Editor | Select the recording tool, or use `Ctrl+Shift+R` for video and `Ctrl+Shift+G` for GIF |

In the controller, choose the format, audio source, quality, frame rate and countdown, then click
**Start recording**. **Select region** lets you draw the area, which must lie within one monitor.

In the editor, recording keeps the current selection and shows format, frame rate, countdown,
audio, quality, encoder and cursor options with concise icons and short labels in the compact tool settings bar. Selecting the tool
does not start capture. Click **Start recording** or press `Enter` to submit the selected region
and the current parameters. These parameters apply to this recording without changing defaults. While
recording a region, a click-through border is drawn just outside the capture area aligned to physical
pixels so the recorded video stays clean.

## Controlling a recording

| Action | Capture interface or control panel | Command |
| --- | --- | --- |
| Pause, resume | Pause button, `Ctrl+Shift+P` | `mark-shot --pause-recording`, `mark-shot --resume-recording` |
| Stop and save | Stop button, `Ctrl+Shift+E` | `mark-shot --stop-recording` |
| Query state | | `mark-shot --recording-status` prints JSON |

While recording, `Ctrl+Shift+E` is a global shortcut: press it from any app to stop and save
without opening the capture interface.

Enable **Recording → Keep recording controls visible** to show a compact panel with recording
time, pause/resume, stop and hide buttons. The option is off by default and applies to the next
recording. The preparation window closes when recording starts. On Wayland layer-shell sessions,
dragging the panel moves a frame-throttled preview layer and commits the final position on release
to avoid surface-margin oscillation.

Hiding the panel, pressing `Esc` in it or closing it keeps recording active. A four-second hint
explains how to open the capture interface again or use the tray to pause, resume and stop.
This hint also appears when desktop notifications are disabled. Disable
**Recording → Show notice when controls are hidden** to suppress it while recording continues in
the background. The listed keyboard shortcuts work inside the capture interface.

Paused time is not part of the result. Stopping during the countdown cancels the recording.
Only one recording can run per configuration and desktop session; control commands must use
the same `--config` as the recording.

## Output

| Format | Video | Audio | Notes |
| --- | --- | --- | --- |
| MP4 | H.264 | AAC | Written while recording |
| MKV | H.264 | AAC | Remuxed without re-encoding after the recording stops |
| GIF | Palette-based | None | Converted after the recording stops |

Files are saved to the `Mark Shot` folder inside the system videos folder unless another folder is
configured. An existing file is never overwritten.

If a recording fails, the controller shows the reason and the working video is kept in a hidden
`.Recording_*.recording` folder next to the output, so that it can be recovered.

## Settings

Available on the **Recording** settings page and in the configuration file:

```toml
[recording]
format = "mp4"          # mp4 | mkv | gif
quality = "balanced"    # balanced | high | efficient
encoder = "auto"        # auto | hardware | software
fps = 30
gif_fps = 12
countdown = 3           # seconds
audio = "off"           # off | system | microphone | mixed (macOS only)
cursor = true
keep_controls_visible = false
show_hidden_notice = true
directory = ""          # empty uses the videos folder
```

On macOS, choose **Recording → Audio source → System audio + microphone** or set
`audio = "mixed"` to record both sources. The recording toolbar calls this **System + Mic**.
Grant [screen recording and microphone access](installation.md#macos) first. MP4 and MKV
contain one mixed stereo AAC track. GIFs are silent.

`efficient`
(shown as "Smaller file") lowers the bitrate target, which does not necessarily lower CPU usage.

## Platform behaviour

| Platform | Capture | Encoding |
| --- | --- | --- |
| Wayland with ext-image-copy-capture or wlr-screencopy | In-process protocol session; DMA-BUF when the GPU path is compatible, shared memory otherwise | VAAPI, NVENC, or OpenH264 in software |
| Other Wayland desktops | Desktop portal with a PipeWire stream | VAAPI, NVENC, or OpenH264 |
| X11 | MIT-SHM, or GetImage as a fallback | VAAPI, NVENC, or OpenH264 |
| Windows | Windows Graphics Capture with Direct3D 11, GDI as a fallback | Media Foundation H.264 and AAC |
| macOS | ScreenCaptureKit | VideoToolbox or OpenH264, AAC |

## Limits

- One monitor or a region of it; several monitors are not combined into one video.
- SDR, 8 bit, 4:2:0. HDR is not supported.
- The recording stops when the monitor layout or the frame size changes; start again afterwards.
- With `encoder = "hardware"`, a failure is reported instead of silently switching to software
  encoding. `auto` chooses an encoder that works.
- On portal-based desktops the recorded source must match the monitor you selected. If the portal
  omits stream coordinates (such as KDE Plasma 6.3), verification falls back to matching logical or
  physical dimensions; mismatched sources are still refused instead of recording the wrong area.
  Portal ScreenCast restore tokens are saved per display so subsequent recordings avoid repeated
  share dialogs, and revoked or mismatched tokens are cleared and retried automatically.
- When DMA-BUF capture cannot be imported by the active GPU driver or format, recording
  automatically falls back to CPU frames with hardware upload (or software encoding under
  `encoder = "auto"`).
- On Windows an MP4 that was interrupted by a forced termination may not be recoverable.
- macOS excludes the control panel and the notice shown when it is hidden.
  The panel and hidden-controls hint request capture exclusion on supported Windows versions.
  Linux screen capture includes visible windows; hide the panel or move it outside the selected
  recording region when it should not appear in the result.
