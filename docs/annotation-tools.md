# Annotation tools

**English** | [简体中文](zh-CN/annotation-tools.md)

After a region is selected, the main toolbar holds the drawing tools and the action toolbar holds
finish actions. A property bar next to the toolbar shows the settings of the current tool. Both
toolbars can be rearranged in **Settings → Toolbar**, where you can also switch between the classic
two-bar layout and the optional **compact** single-bar layout (`[toolbar_layout].variant = "compact"`)
with grouped tool menus, dedicated pick and scroll buttons, and a unified filter effect switcher.

Hover over a toolbar button for half a second to see its name and current shortcut.
The hint follows custom bindings, stays within the screen, and closes when you move away or click.

The keys below are the defaults; all of them can be changed, see [Shortcuts](shortcuts.md).

## Tools

| Tool | Key | Purpose |
| --- | --- | --- |
| Selection | `S` | Move and resize the captured region |
| Pick | `V` | Select, move, resize, rotate and delete annotations |
| Pen | `P` | Freehand stroke |
| Highlighter | `H` | Translucent stroke with multiply blend mode; supports freehand and straight lines |
| Line | `D` | Straight or curved line; solid, dashed or dotted |
| Arrow | `A` | Arrow with notched, triangle or open heads; sharp or rounded tail; single or double ended |
| Rectangle | `R` | Outline or filled rectangle with optional rounded corners |
| Ellipse | `C` | Outline or filled ellipse |
| Marker | `K` | One of 24 preset shapes |
| Text | `T` | Text with font, size, bold, italic and background |
| Number | `N` | Auto-incrementing numbered badge |
| Numbered arrow | `Shift+N` | Arrow with a number, counted separately |
| Redact | `M`, `X` | Pixelate, blur, grayscale, invert, brighten or focus a region |
| Magnifier | `Z` | Persistent loupe that enlarges part of the image |
| Ruler | `U` | Measure length or angle |
| Laser | `G` | Temporary stroke for presentations |
| Eyedropper | `I` | Pick a colour from the image |
| OCR | `O` | Recognize text in the selection |
| Recording | Toolbar | Record the selected screen region; adjust parameters in the property bar |

## Tool details

**Highlighter.** Uses multiply blend mode to preserve underlying text and details with authentic translucent marker optics. Supports freehand drawing as well as straight-line mode, remembering stroke width and mode independently.

**Line and arrow.** Hold `Shift` to snap the direction to 45 degree steps. With the pick tool,
double-click the path to insert a control point and drag it to bend the line; `Delete` removes the
selected control point. Arrow heads offer a direct notched head (default), a filled triangle and an open
line head. Tails offer sharp or rounded endings, while double-ended arrows are an independent toggle
combinable with any head and tail style. Direct sharp arrows use continuous polygonal contouring without junction gaps.

**Rectangle and ellipse.** Hold `Shift` while dragging for a square or a circle. The `1:1` switch
in the property bar makes that permanent, and `R` (or the draggable corner-radius handle at the top-right
corner when selected) sets the corner radius of rectangles in image pixels. Square markers, rectangular
filters, and rectangular magnifiers also expose the same draggable corner-radius handle. New rectangles
start with a small radius and a light drop shadow.

**Text.** Click to place the caret and type. A dynamic cyan dashed border indicates active input boundaries
during editing, disappearing automatically on commit and remaining excluded from exported images.
`Enter` starts a new line; `Esc`, `Ctrl+Enter` or a click outside commits the text. The font panel offers
search, a point size from 8 to 300, bold and italic. Native input methods are supported across Wayland, X11,
Windows and macOS. To change an existing text, select it with the pick tool and use the edit button in the property bar.

**Number.** Click for a round badge, or drag to add a pointer tail. Seven styles are available:
digits, upper and lower case letters, upper and lower case Roman numerals, Heavenly Stems and
Chinese numerals. Deleting a badge does not renumber the others. The reset button restarts the
counter.

**Redact.** The effect is computed from the original capture, never from other annotations. The
strength ranges from 4 to 48 and sets the block size or the blur radius in image pixels.
The effect menu also offers **Focus** and **Ellipse focus**. They darken the surrounding image
and preserve the inside without a coloured outline; multiple focus regions combine into a single
mask without stacking the surrounding darkness. Strength controls the surrounding darkness;
`R` sets the corner radius for rectangular focus. Move, resize and rotate with the pick tool.

**Magnifier.** Drag to create a source frame and a lens. Both frames can be moved separately;
resizing one resizes the other so the zoom factor stays fixed. The lens is round or rectangular
and the zoom ranges from 1.25 to 6.

**Ruler.** Shows width, height, diagonal and area, or an angle, in image pixels, and can snap to
detected interface region edges while drawing or moving. Press `U` again to switch between length
and angle for the next measurement. For standard length rulers, the property bar includes a
collapsible readout toggle group (width, height, diagonal and area) that also displays the current
measurement values when a ruler is selected. The **Arrow style** toggle in the property bar (also
`[tools.ruler].style` in the configuration) switches between the standard ruler with tick marks and
floating detail card, and a compact double-headed arrow that displays the pixel span inline at the
center (or raised outside on short spans) without a separate floating card.

**Eyedropper.** Click to sample the underlying pixel colour and place a colour label. Drag the
sampling tip of an existing colour sample to resample another pixel, or press `Ctrl+C` to copy the
live HEX colour under the pointer.

**Laser.** Strokes fade out about two seconds after the button is released. They are never part
of the saved image and are not recorded in the undo history.

## Editing annotations

Press `V` and click an annotation to select it. A dashed frame with handles appears.

Rectangle, ellipse and marker selection frames leave space outside the stroke so its colour and
width remain visible. Dragging a handle resizes the annotation body without adding that space to
the saved geometry.

| Action | How |
| --- | --- |
| Move | Drag the annotation |
| Resize | Drag a handle; hold `Ctrl` to keep the aspect ratio |
| Rotate | Drag the rotation handle; hold `Shift` to snap to 45 degree steps |
| Delete | Click the red cross on the frame, or press `Delete` |
| Select several | Drag a box around them, or press `Ctrl+A` for all |
| Change properties | Use the property bar; the change applies to the selection |
| Undo, redo | `Ctrl+Z`, `Ctrl+Shift+Z` or `Ctrl+Y` |

A right click cancels the annotation being drawn and switches to the pick tool. A double right
click opens the colour panel.

## Size, colour and view

- `[` and `]` decrease and increase the stroke width or font size. With a drawing tool the scroll
  wheel does the same and shows the value next to the pointer.
- The colour panel has a palette, recent colours, a hex field and an opacity slider.
- With the pick tool, or when editing an image file, the scroll wheel zooms the canvas around the
  pointer and displays the current zoom percentage. Drag with the middle button to pan, and press
  `Ctrl` twice quickly to reset the view.
- `Space` hides and shows the toolbars.

The last used colour, width and style of every tool are remembered between sessions.

## Export frame

The export frame adds transparent padding, rounded corners and a soft shadow around the image when
it is saved or copied from the editor. It is off by default. Enable it in
**Settings → Pins & frames**, where a live preview shows the result, or in
`[export.image_frame]`:

```toml
[export.image_frame]
enabled = true
padding = 112
corner_radius = 18.0
shadow_radius = 72
shadow_offset_y = 28
shadow_opacity = 0.32
```

Pinned images and the on-screen preview keep the original image without the frame.
