# Settings, History Reselection, and Pinning Improvements

**English** | [简体中文](zh-CN/settings-history-focus.md)

Opening Settings from the capture toolbar closes the active capture session first and launches an independent Settings process. A new capture can still be started while the Settings window remains open.

The sample source text in translation settings supports multi-line editing, selection, copy, paste, and input method composition. Test translation requests send the active draft, and **Restore default text** restores the sample matching the target language. The draft stays within the current Settings session without writing to translation credentials or the configuration file. When editing a long path, the field expands to full row width while its restore and save buttons remain on the right; expanding a field near the bottom scrolls it into view.

**About** is a dedicated navigation page showing the version, operating system, desktop environment, window manager or compositor, and display protocol. On Linux, the desktop environment comes from session environment variables, while the window manager is identified via known compositor variables, the Wayland socket peer process, or the X11 EWMH name. Unrecognized entries display as unrecognized rather than substituting the desktop environment name for the window manager.

## History reselection

Completed captures write two PNG files: `capture-…png` for the final exported image and `original-…png` for the unannotated full original image. Selecting a history entry and clicking **Reselect** opens that unannotated original in region selection mode, while **Edit** continues to open the previous completed image. For older records without an original image, the **Reselect** button is disabled.

Both `original-…png` and `capture-…png` count toward the history storage quota, and deletion, clearing, and count-based eviction act on both files together. The original image is written first and cleaned up if writing the final export fails; orphaned original files left by an unexpected exit are removed on the next retention pass. Path validation and PNG checks follow the existing history rules. Save As and headless `--capture-to --region` also store the original image; local image editing uses the source image rather than saving a downscaled screen preview as the original.

## Clipboard pinning

Clipboard pinning accepts images, plain text, HTML bodies, colour values, and copied files.

- Colour values support `#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA`, and three `0–255` integers or `0–1` decimals. Colour cards show the swatch, HEX, and RGB values.
- HTML pinning keeps readable text, paragraph breaks, and character entities while stripping scripts, styles, and tags rather than reproducing full web CSS layouts.
- A single copied image file is pinned as an image; multiple files, non-image files, or special files are rendered as path text.
- The **Pins and frame → Pin copied file paths as text images** setting controls path-text conversion via `pinned.file_paths_to_image` (enabled by default).

Windows uses clipboard sequence numbers and X11 uses selection ownership to detect a fresh copy operation; only those platforms show the path card when pinning the same clipboard file a second time. Wayland does not expose clipboard change sequence numbers, so pinning clipboard files always shows the image on Wayland. Duplicate-file state is persisted in the user state directory so normal image and text pinning does not require write access to the configuration directory.

## Focus filter

Press `M` or `X` for the mosaic tool and pick **Focus** or **Rounded focus** from the effect menu. Inside the region the image remains clear while outside is dimmed with a dark overlay without a coloured border. Intensity controls exterior dimming, and rectangular focus supports rounded corners. Rotation, undo, redo, and final PNG export all share the same geometry.

Adding, deleting, switching effects, or changing intensity invalidates the full drawing bounds. Moving, resizing, or rotating invalidates only the previous and new cutout and control-handle bounds and repaints intersecting items in layer order. The dim mask uses fixed pixel blocks without maintaining an original-image filter cache or full-screen annotation cache.

Performance benchmark entry point: `cargo test -p mark-shot --lib --locked focus_interaction_frame_budget -- --ignored --nocapture --test-threads=1`. It measures move and resize timings at 1080p and 4K through the real pointer and frame-render entry points, while standard tests check that partial damage matches a full redraw. Set `MARK_SHOT_FOCUS_BENCH_LARGE=1` to measure near-fullscreen focus cutouts, and pass `--release` for an optimized build.

## Verification entry points

Rust tests cover translation requests, full-original pixel preservation and paired cleanup, file and colour classification, and focus pixel rendering plus undo. `scripts/settings-history-workflow.py` exercises settings handoff, new capture, full-original storage, path layout, and history reselection inside a private Xvfb session without touching the active desktop. Windows native clipboard format checks run inside an isolated test session via the Wine runner; Wine results are not equivalent to bare-metal Windows verification.
