use crate::backend::{
    CaptureMethod, ClipboardProvider, Notifier, ScreenOverlay, macos, session::Session,
};

pub fn initialize_capture(session: &Session) -> Box<dyn CaptureMethod> {
    initialize_capture_with_cursor(session, false)
}

pub fn initialize_capture_with_cursor(
    _session: &Session,
    include_cursor: bool,
) -> Box<dyn CaptureMethod> {
    Box::new(macos::capture::Method { include_cursor })
}

pub fn initialize_window_capture(
    session: &Session,
    include_cursor: bool,
    _allow_clipboard: bool,
) -> Box<dyn CaptureMethod> {
    initialize_capture_with_cursor(session, include_cursor)
}

pub fn initialize_overlay(_session: Session) -> crate::AppResult<Box<dyn ScreenOverlay>> {
    Ok(Box::new(macos::overlay::Overlay::new()?))
}

pub fn initialize_clipboard() -> Box<dyn ClipboardProvider> {
    Box::new(macos::clipboard::Provider)
}

pub fn initialize_notifier() -> Box<dyn Notifier> {
    Box::new(macos::notifications::System)
}
