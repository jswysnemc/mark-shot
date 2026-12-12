use super::{Window, geometry};
use std::ffi::c_void;

unsafe extern "C" {
    fn ms_macos_window_list(
        context: *mut c_void,
        append: unsafe extern "C" fn(*mut c_void, f64, f64, f64, f64),
    );
}

unsafe extern "C" fn append(context: *mut c_void, x: f64, y: f64, width: f64, height: f64) {
    if let Some(rect) = geometry::rect(x, y, width, height) {
        let windows = unsafe { &mut *context.cast::<Vec<Window>>() };
        geometry::append(windows, rect, Some(-(windows.len() as i32)));
    }
}

pub async fn snapshot(_connection: &super::Connection) -> Vec<Window> {
    let mut windows = Vec::new();
    unsafe { ms_macos_window_list((&raw mut windows).cast(), append) };
    windows
}
