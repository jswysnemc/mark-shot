use std::{ffi::c_void, path::PathBuf};

pub use crate::backend::clipboard_helper::{DAEMON_ARG, daemon};
pub struct Provider;

const IMAGE_LIMIT: usize = 128 * 1024 * 1024;
const TEXT_LIMIT: usize = 16 * 1024 * 1024;

unsafe extern "C" {
    fn ms_clip_open(isolated: bool) -> *const c_void;
    fn ms_clip_close(handle: *const c_void, isolated: bool);
    fn ms_clip_write(
        handle: *const c_void,
        bytes: *const u8,
        length: usize,
        image: bool,
        scale: f64,
    ) -> bool;
    fn ms_clip_read(
        handle: *const c_void,
        kind: u32,
        limit: usize,
        out: *mut c_void,
        copy: unsafe extern "C" fn(*mut c_void, *const u8, usize),
    ) -> bool;
    fn ms_clip_sequence(handle: *const c_void) -> u32;
}

struct Board(*const c_void);

thread_local! {
    static BOARD: Board = Board(unsafe { ms_clip_open(cfg!(test)) });
}

impl Drop for Board {
    fn drop(&mut self) {
        unsafe { ms_clip_close(self.0, cfg!(test)) };
    }
}

impl crate::backend::ClipboardProvider for Provider {
    fn copy_image_to_clipboard(&self, png: &[u8]) -> crate::AppResult {
        if png.len() > IMAGE_LIMIT {
            return Err("clipboard image exceeds limit".into());
        }
        let info = crate::features::capture_history::png_metadata::inspect(
            &mut std::io::Cursor::new(png),
        )?;
        if !BOARD.with(|board| unsafe {
            ms_clip_write(board.0, png.as_ptr(), png.len(), true, info.scale.into())
        }) {
            return Err("NSPasteboard rejected the image".into());
        }
        Ok(())
    }
}

pub fn copy_text(text: &str) -> crate::AppResult {
    if text.len() > TEXT_LIMIT || text.contains('\0') {
        return Err("invalid clipboard text".into());
    }
    if !BOARD.with(|board| unsafe { ms_clip_write(board.0, text.as_ptr(), text.len(), false, 1.0) })
    {
        return Err("NSPasteboard rejected the text".into());
    }
    Ok(())
}

fn read(kind: u32, limit: usize) -> crate::AppResult<Vec<u8>> {
    unsafe extern "C" fn copy(out: *mut c_void, bytes: *const u8, len: usize) {
        unsafe {
            (*out.cast::<Vec<u8>>()).extend_from_slice(std::slice::from_raw_parts(bytes, len));
        }
    }
    let mut out = Vec::<u8>::new();
    if !BOARD
        .with(|board| unsafe { ms_clip_read(board.0, kind, limit, (&raw mut out).cast(), copy) })
    {
        return Err("requested clipboard format is unavailable or exceeds limit".into());
    }
    Ok(out)
}

pub fn read_text() -> crate::AppResult<String> {
    Ok(String::from_utf8(read(0, TEXT_LIMIT)?)?)
}

pub fn read_image_png() -> crate::AppResult<Vec<u8>> {
    read(1, IMAGE_LIMIT)
}

pub fn read_html() -> crate::AppResult<String> {
    let bytes = read(2, TEXT_LIMIT)?;
    Ok(encoding_rs::UTF_8.decode(&bytes).0.into_owned())
}

pub fn read_rtf() -> crate::AppResult<Vec<u8>> {
    read(3, TEXT_LIMIT)
}

pub fn read_files() -> crate::AppResult<Vec<PathBuf>> {
    Ok(serde_json::from_slice(&read(4, 1024 * 1024)?)?)
}

pub fn sequence() -> u32 {
    BOARD.with(|board| unsafe { ms_clip_sequence(board.0) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_clipboard_users_keep_separate_text_and_sequences() {
        let barrier = std::sync::Barrier::new(8);
        std::thread::scope(|scope| {
            for id in 0..8 {
                let barrier = &barrier;
                scope.spawn(move || {
                    let text = format!("截图 {id} 🖼️");
                    let before = sequence();
                    let result = copy_text(&text);
                    barrier.wait();
                    result.unwrap();
                    assert_ne!(sequence(), before);
                    assert_eq!(read_text().unwrap(), text);
                });
            }
        });
    }
}
