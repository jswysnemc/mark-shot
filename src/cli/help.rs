pub(super) fn print() {
    let history = if cfg!(target_os = "macos") {
        "⌘H"
    } else {
        "Ctrl+H"
    };
    print!("\
Mark Shot - native Rust screenshot editor for Linux (X11 and Wayland), Windows and macOS

Usage: mark-shot [OPTIONS] [IMAGE]

Capture and editing:
  --capture                     Open the screenshot editor
  --all-outputs, --all-output   Capture the complete desktop (editor default)
  -m, --monitor                 Capture the monitor under the pointer (default for --full and --capture-to)
  --fullscreen, --full-screen   Open the editor with the complete capture selected
  -f, --full                    Capture immediately without the editor
  -w, --window                  Capture the active window (X11, KDE, Windows, macOS, or niri via clipboard)
  -r, --select-region           Drag a region and finish immediately
  --ocr                         Select a region for builtin OCR; first use offers models
  -S, --scroll                  Select a region and stitch a scrolling screenshot
  -d, --delay SECONDS           Delay capture 0–60 seconds; fractional values are accepted
  --display NAME                Select an output (repeatable for screenshots)
  --include-cursor              Include the pointer in supported capture backends
  --default-tool TOOL           Initial annotation tool after selection
  --fullscreen-default-tool TOOL  Initial fullscreen annotation tool
  --file-default-tool TOOL       Initial image-file tool; overrides fullscreen defaults
  --default-color COLOR         #RRGGBB or #RRGGBBAA
  --xdg-window                  Use an xdg-shell window instead of the overlay
  -t, --to LETTERS              Finish actions: c copy, s save, p pin, o stdout
  --output DIRECTORY            Save into this directory

Headless capture:
  --capture-to FILE_OR_DIR      Write PNG and print a compact JSON report
  --region X,Y,WIDTH,HEIGHT     Global logical region; requires --capture-to
  --output-name NAME           Basename when writing into a directory
  --list-displays               Print available output information as JSON

Screen recording:
  --record [--display NAME]     Open the recording controller for one display
  --record-select               Select a recording region within one display
  --recording-status            Print the current recording state as JSON
  --pause-recording             Pause the active recording
  --resume-recording            Resume the paused recording
  --stop-recording              Stop and finalize the recording

Pinning:
  --pin-image FILE              Open an image as a separate pinned window
  --pin-clipboard               Pin a clipboard image, formatted HTML/RTF (local images render, network images become placeholders), or plain text

QR codes and barcodes:
  --scan, --scan-code            Select a screen region and show decoded results
  --scan IMAGE                  Scan an image file in the native result window
  --scan-json IMAGE             Decode locally and print a JSON array without a window

Screenshot history:
  --settings                    Open preferences and configure capture tools
  --history                     Browse, search and manage completed captures
                                {history} opens history from the editor

Configuration and diagnostics:
  --background                  Run configured tray and global shortcuts until quit
  --check-update                Check GitHub Releases for a newer stable version
  --update                      Install a verified update or show manual upgrade instructions
  --skip-update VERSION         Skip update reminders for a specific version
  --config FILE                 Use this file instead of the default configuration
  --print-default-config        Print the complete default configuration
  --debug / --no-debug          Enable or disable diagnostic logging
  --debug-log FILE              Write diagnostics to a chosen file
  -s, --speed                   Print startup stage timings to stderr
  -n, --nonotify                Suppress desktop notifications
  -h, --help                    Show this help
  -v, --version                 Show the application version

OCR runs locally with PP-OCRv5. Models are downloaded only after an explicit click.
Recording export tools are included in the complete build package. QR/barcode scanning is built in.
");
}
