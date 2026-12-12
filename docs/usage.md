# Usage

**English** | [简体中文](zh-CN/usage.md)

## Taking a screenshot

Run `mark-shot`. The screen freezes and a selection overlay appears.
On macOS, you can also open **Mark Shot** in Applications. Use `⌘` for the default `Ctrl`
shortcuts in the editor.

1. **Select.** Drag to draw a region. Hovering highlights the window or interface region under
   the pointer; click to accept it, or turn the scroll wheel to switch between the enclosing and
   the nested region. A loupe next to the pointer shows the pixel colour and coordinates.
2. **Adjust.** With the selection tool (`S`), drag the edges or the inside of the selection; dragging
   a resize handle also shows the cursor magnifier for pixel-accurate alignment. The arrow keys move
   it by one pixel and `Alt` with an arrow key resizes it; add `Shift` for ten pixels.
3. **Annotate.** Pick a tool from the toolbar. Floating panels, popovers, size readouts, tooltips,
   and action badges automatically reposition to avoid covering annotations and the pointer. See
   [Annotation tools](annotation-tools.md).
4. **Finish.** Use one of the actions below.

`Esc` or a right click during selection cancels the capture. The top mode selector (`Region`,
`Multi-region`, `Screen`, `Video`, `GIF`) and the bottom-left shortcut hint panel can each be hidden with
`[capture].show_start_bar` and `[capture].show_hints` in **Settings → Capture**.

On Windows, with both `[region_detection].enabled` and `[window_detection].enabled` turned on,
system control boundaries take precedence over image candidates. The deepest detected control is
selected first. Scroll upward to select its enclosing containers and window, or downward to return
to an inner control. `Tab` switches between the whole window and controls during selection. Slow
control providers are queried further after the pointer stops; this preserves a region explicitly
chosen with the wheel. Pressing the mouse locks the highlighted region for that click.

On older niri versions that omit exact tiled-window positions, horizontal custom panels with a
`bar`, `dock` or `panel` namespace use a bounded estimate of their exclusive area. Explicit `top`
and `bottom` names take priority; unnamed bars and panels assume the top, docks the bottom.
If the estimate does not match your panel, override its edge and size in logical pixels:
`env MARK_SHOT_NIRI_PANEL_EDGE=top MARK_SHOT_NIRI_PANEL_SIZE=52 mark-shot`.
Use `MARK_SHOT_NIRI_PANEL_EDGE=none` to disable estimates. Exact positions reported by newer
niri versions always take priority.

### Finishing

| Action | Key | Result |
| --- | --- | --- |
| Accept | `Enter` | Runs the default finish action |
| Copy | `Ctrl+C`, or double-click inside the selection | Copies the image to the clipboard |
| Save | `Ctrl+S` | Saves to the screenshots folder |
| Save as | `Ctrl+Alt+S` | Opens the native system file save dialog and remembers the last chosen directory |
| Pin | `Ctrl+P` | Pins the image above other windows |
| Cancel | `Esc` | Discards the capture |

The **default finish action** is the `to` setting in `[general]`, a combination of letters:

| Letter | Action |
| --- | --- |
| `c` | Copy to the clipboard |
| `s` | Save to the screenshots folder |
| `p` | Pin to the screen |
| `o` | Write the PNG to standard output |

The default is `cs`: copy and save. These actions also run in addition to the one you choose in
the editor, so with `to = "s"` a copy also saves the file. `-t LETTERS` overrides the setting for
one run.

Saved files go to `~/Pictures/screenshots/<year-month>/<date_time>.png`. Change the folder and the
name pattern in the settings window or in `[save]`; `--output DIRECTORY` overrides the folder for
one run.

### Capture modes

| Command | Behaviour |
| --- | --- |
| `mark-shot` | Select a region, then edit |
| `mark-shot -m` | Freeze only the monitor under the pointer |
| `mark-shot --all-outputs` | Freeze the complete desktop |
| `mark-shot --display NAME` | Use a specific output; repeat the option for several |
| `mark-shot --fullscreen` | Open the editor with the whole capture selected |
| `mark-shot -f` | Capture immediately without the editor |
| `mark-shot -r` | Drag a region and finish as soon as the button is released |
| `mark-shot -w` | Capture the active window |
| `mark-shot -d 3` | Wait three seconds first; 0 to 60, fractions allowed |
| `mark-shot picture.png` | Open an image file in the editor |

Without a scope option, all monitors are frozen. Set `freeze_scope = "cursor-screen"` in
`[capture]` to freeze only the monitor under the pointer by default.

Active window capture works on X11, KDE Wayland, niri, Windows and macOS. On niri the finish action must
include copying, for example `mark-shot -w -t c`. `mark-shot --list-displays` prints the output names.

On Linux, launching Mark Shot while a capture is already open hands the new request to the
running instance instead of opening a second overlay.

### Multi-region capture

Choose **Multi-region** in the top mode bar during a desktop capture to compose a non-rectangular
or disjoint selection on the frozen screen:

- **Left drag** adds a rectangle to the selection.
- **Right drag** subtracts a rectangle from the selection, leaving transparent gaps or holes.
- **`Ctrl+Z` / `Ctrl+Shift+Z` / `Ctrl+Y`** undoes or redoes region operations.
- **`Enter`** or **Edit (Enter)** opens the transparent masked composite in the editor at full physical resolution.
- Finish shortcuts (`Ctrl+C`, `Ctrl+S`, `Ctrl+P`, and similar) export the masked composite directly with unselected pixels cleared to transparent.
- **`Esc`** cancels an active drag, or leaves multi-region mode and returns to normal selection.

### Scrolling screenshots

Run `mark-shot --scroll`, or press `Ctrl+Shift+S` after selecting a region. Scroll the content
inside the highlighted selection at a steady pace; Mark Shot captures frames continuously, stitches
them into one long image, and shows both a detail view and the full stitched overview with live
`+px` stitch increments in a borderless preview panel. Fixed headers and footers are kept once, and
stitching keeps tracking cleanly over fixed desktop wallpapers, smooth gradients, frosted-glass blur,
and transparent or translucent windows while keeping whole rows intact. If consecutive frames do not
overlap enough, a hint asks you to scroll back slowly.

## Pinned images

A pinned image is a small window that stays above other windows.

On Wayland, opening the editor from a pin uses the full-screen editor and the same floating, movable toolbar as a capture while hiding the source pin and keeping its position and zoom on screen; when a paired full-screen history snapshot is available, you can also re-select the region over the original desktop frame before finishing. Finishing replaces the pinned image in place at its original position, zoom, and display scale, Save As writes a copy while keeping the source pin, and cancelling restores it. On X11 and Windows, or when editing an image file directly (`mark-shot FILE`), Mark Shot opens a single-toolbar window with minimize, maximize and close controls at its right (still hiding a source pin until editing ends, or re-entering full-screen re-selection when paired history pixels are available). You can also set `[pinned].external_command` to open pins in an external viewer instead of the built-in pin window.

| Start from | How |
| --- | --- |
| The editor | `Ctrl+P` or the pin button |
| An image file | `mark-shot --pin-image FILE` |
| The clipboard | `mark-shot --pin-clipboard` pins an image, formatted HTML/RTF or plain text; local images render and network or unreadable images become placeholders |

| Gesture | Result |
| --- | --- |
| Left drag | Move |
| Drag an edge or corner | Resize, keeping the aspect ratio, and briefly show the current zoom percentage in the top-left corner |
| Scroll wheel | Zoom around the pointer and show the current zoom percentage in the top-left corner; nearby steps crossing `100%` snap cleanly to the original size |
| Double-click | Close |
| Right click | Menu: rotate, zoom, reset size, always on top, edit, copy, recognize text, translate, scan codes, save as, close |
| `Ctrl+V` | Pin the clipboard content as another window |

Actions on a Wayland pinned image (copying image or text, rotating 90 degrees, toggling always on
top, switching text selection mode, toggling between original and translated view, and empty OCR
results) also show a brief status capsule on the pin without modifying the underlying pixels.

When the clipboard holds HTML, its common formatting is preserved in the pinned image: bold,
italic, underline, strikethrough, colours, font sizes, headings, lists, quotes, code, links and
tables. The same formatting is preserved from RTF, including colours, fonts, paragraphs, bullets
and simple tables; embedded objects and images in RTF are ignored. Readable local `file:` images
referenced by clipboard HTML are rendered and scaled to their declared or intrinsic size. Network
and unreadable images are shown as labelled placeholders instead of being downloaded, sized from
their declared dimensions or alt text, and images that share a paragraph are laid out as a single
row. `align` attributes, `text-align` styles and `<center>` are honoured, so centred and right
aligned layouts stay aligned. Embedded RTF images and Office vector objects are not included. Text
wraps at 720 pixels, code blocks keep long lines up to 1600 pixels, and tables use aligned columns
with borders. Container colours from applications such as code editors are kept. Scripts and styles
are never executed.

Copying and saving always use the original pixels, regardless of the displayed size. Images copied
from Mark Shot keep the device pixel ratio written into the PNG, so a screenshot taken at 125%
pins at its original size. For images from other applications, including copied image files,
`[pinned].clipboard_image_scale` chooses between the display scale (`auto` or `system`) and
logical pixels (`1.0`). Text and HTML pins are rendered at the same scale so they stay sharp.
After text recognition, dragging over recognized text selects it and `Ctrl+C` copies the
selection. The border and the always-on-top default are in `[pinned]`.

## Capture history

Completed captures are recorded automatically. Open the history window with `mark-shot --history`
or `Ctrl+H` in the editor. It shows thumbnails and a preview, and offers copy, pin, save as,
edit again (re-selecting over the stored full-screen original snapshot when available), delete and clear.

By default the 50 most recent captures are kept, up to 256 MiB in total; the oldest are removed
first. Cancelled captures are not recorded. Settings are in `[history]`, see
[Configuration](configuration.md#capture-history).

## QR codes and barcodes

```sh
mark-shot --scan               # select a screen region
mark-shot --scan image.png     # scan an image file
mark-shot --scan-json image.png
```

Results open in a window where the text can be selected and copied. `--scan-json` prints a JSON
array of `{ "format", "text" }` objects instead and opens no window; it prints `[]` when nothing is
found. The scan button is also in the editor toolbar and in the pinned image menu. Decoding is
local and needs no model download.

## Upload and external programs

- **Upload** sends the annotated PNG to an image host and copies the returned URL. There is no
  default host; configure one first, see [Configuration](configuration.md#upload).
- **Open with** lists installed desktop applications registered for images (including viewers marked
  `NoDisplay=true`, such as `imv`) and passes the image to the chosen one.

Both buttons are in the action toolbar.

## Scripted capture

`--capture-to` captures without any interface and prints a compact JSON report:

```sh
mark-shot --capture-to ~/shot.png
mark-shot --capture-to ~/shots --output-name build-42
mark-shot --capture-to ~/shot.png --region 100,100,800,600
mark-shot --capture-to ~/shot.png --display DP-1 --include-cursor
```

`--region` takes global logical coordinates as `X,Y,WIDTH,HEIGHT`.

## Command-line reference

```text
mark-shot [OPTIONS] [IMAGE]
```

**Capture and editing**

| Option | Meaning |
| --- | --- |
| `--all-outputs` | Freeze the complete desktop |
| `-m`, `--monitor` | Freeze only the monitor under the pointer |
| `--fullscreen` | Open the editor with the complete capture selected |
| `-f`, `--full` | Capture immediately without the editor |
| `-w`, `--window` | Capture the active window |
| `-r`, `--select-region` | Drag a region and finish immediately |
| `--ocr` | Select a region for text recognition |
| `-S`, `--scroll` | Select a region and stitch a scrolling screenshot |
| `-d`, `--delay SECONDS` | Delay the capture |
| `--display NAME` | Select an output; repeatable |
| `--include-cursor` | Include the pointer where the backend supports it |
| `--default-tool TOOL` | Initial tool after selection |
| `--fullscreen-default-tool TOOL` | Initial tool for `--fullscreen` |
| `--file-default-tool TOOL` | Initial tool for image files |
| `--default-color COLOR` | `#RRGGBB` or `#RRGGBBAA` |
| `--xdg-window` | Use a normal window instead of the overlay layer |
| `-t`, `--to LETTERS` | Finish actions: `c`, `s`, `p`, `o` |
| `--output DIRECTORY` | Save into this directory |

Tool names: `selection`, `pick`, `pen`, `highlighter`, `laser`, `marker`, `ruler`, `magnifier`,
`line`, `arrow`, `rectangle`, `ellipse`, `text`, `number`, `numerated-arrow`, `redact`, `ocr`,
`eyedropper`.

**Scripted capture**

| Option | Meaning |
| --- | --- |
| `--capture-to FILE_OR_DIR` | Write a PNG and print a JSON report |
| `--region X,Y,WIDTH,HEIGHT` | Global logical region; requires `--capture-to` |
| `--output-name NAME` | Base name when writing into a directory |
| `--list-displays` | Print output information as JSON |

**Other windows**

| Option | Meaning |
| --- | --- |
| `--pin-image FILE` | Pin an image file |
| `--pin-clipboard` | Pin a clipboard image, formatted HTML/RTF (local images render, network images become placeholders) or plain text |
| `--scan`, `--scan IMAGE`, `--scan-json IMAGE` | Scan QR codes and barcodes |
| `--history` | Open the capture history |
| `--settings` | Open preferences |
| `--record`, `--record-select` | Open the recording controller, or select a recording region |
| `--recording-status`, `--pause-recording`, `--resume-recording`, `--stop-recording` | Control an active recording |

**Configuration and diagnostics**

| Option | Meaning |
| --- | --- |
| `--background` | Run the tray and global shortcut service until quit |
| `--config FILE` | Use another configuration file |
| `--print-default-config` | Print the complete default configuration |
| `--debug`, `--no-debug` | Enable or disable diagnostic logging (`--debug` prints the active log file path to stderr and propagates to helpers) |
| `--debug-log FILE` | Write diagnostics to a chosen file |
| `-s`, `--speed` | Print startup timings to standard error |
| `-n`, `--nonotify` | Suppress desktop notifications |
| `-h`, `--help`, `-v`, `--version` | Show help or the version |
