use crate::{
    backend::{CaptureMethod, capture_session},
    types::{
        Capture, CaptureResult, MonitorFrame, Output, StreamInfo, frozen_pixmap::FrozenPixmap,
    },
};
use async_trait::async_trait;
use std::{
    ffi::{CStr, c_char, c_void},
    ptr::NonNull,
};
use tiny_skia::Pixmap;

unsafe extern "C" {
    fn ms_macos_screen_access() -> bool;
    fn ms_macos_active_window() -> u32;
    fn ms_macos_filters(
        ids: *const u32,
        count: usize,
        window: bool,
        panel: bool,
        error: *mut c_char,
    ) -> *mut c_void;
    fn ms_macos_release_filters(filters: *mut c_void);
    fn ms_macos_try_display(
        display: u32,
        scale: f32,
        cursor: bool,
        allocate: unsafe extern "C" fn(*mut c_void, u32, u32, f32) -> *mut u8,
        context: *mut c_void,
    ) -> bool;
    fn ms_macos_snapshot(
        filters: *mut c_void,
        cursor: bool,
        allocate: unsafe extern "C" fn(*mut c_void, u32, u32, f32) -> *mut u8,
        context: *mut c_void,
        error: *mut c_char,
    ) -> bool;
}

pub struct Method {
    pub include_cursor: bool,
}

struct Filters {
    handle: NonNull<c_void>,
    cursor: bool,
}

unsafe impl Send for Filters {}
unsafe impl Sync for Filters {}

impl Drop for Filters {
    fn drop(&mut self) {
        unsafe { ms_macos_release_filters(self.handle.as_ptr()) };
    }
}

pub(crate) fn authorize() -> Result<(), String> {
    if unsafe { ms_macos_screen_access() } {
        Ok(())
    } else {
        Err("请在「系统设置 → 隐私与安全性 → 屏幕与系统录音」允许当前应用或终端，退出并重新打开。 / Allow the app or terminal in System Settings → Privacy & Security → Screen & System Audio Recording, then relaunch it.".into())
    }
}

unsafe extern "C" fn allocate(
    context: *mut c_void,
    width: u32,
    height: u32,
    scale: f32,
) -> *mut u8 {
    let Some(mut image) = Pixmap::new(width, height) else {
        return std::ptr::null_mut();
    };
    let pixels = image.data_mut().as_mut_ptr();
    let images = unsafe { &mut *context.cast::<Vec<(Pixmap, f32)>>() };
    images.push((image, scale));
    pixels
}

fn message(error: &[c_char; 512]) -> String {
    unsafe { CStr::from_ptr(error.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

impl Filters {
    fn displays(outputs: &[Output], cursor: bool, panel: bool) -> Result<Self, String> {
        let ids: Vec<_> = outputs.iter().map(|output| output.info.id).collect();
        Self::open(&ids, false, cursor, panel)
    }

    fn open(ids: &[u32], window: bool, cursor: bool, panel: bool) -> Result<Self, String> {
        if ids.is_empty() {
            return Err("No capture targets".into());
        }
        authorize()?;
        let mut error = [0; 512];
        let raw =
            unsafe { ms_macos_filters(ids.as_ptr(), ids.len(), window, panel, error.as_mut_ptr()) };
        let handle = NonNull::new(raw).ok_or_else(|| message(&error))?;
        Ok(Self { handle, cursor })
    }

    fn snapshot(&self) -> Result<Vec<(Pixmap, f32)>, String> {
        let mut error = [0; 512];
        let mut images = Vec::new();
        let ok = unsafe {
            ms_macos_snapshot(
                self.handle.as_ptr(),
                self.cursor,
                allocate,
                (&raw mut images).cast(),
                error.as_mut_ptr(),
            )
        };
        if !ok {
            return Err(message(&error));
        }
        Ok(images)
    }
}

#[async_trait]
impl CaptureMethod for Filters {
    async fn capture_frame(&self, outputs: &[Output]) -> crate::AppResult<CaptureResult> {
        frames(outputs, self.snapshot()?)
    }
}

fn frames(outputs: &[Output], images: Vec<(Pixmap, f32)>) -> crate::AppResult<CaptureResult> {
    if outputs.len() != images.len() {
        return Err("Captured display count changed".into());
    }
    let mut frames = Vec::with_capacity(outputs.len());
    for (output, ((image, scale), monitor)) in images.into_iter().zip(outputs).enumerate() {
        let (width, height) = (image.width(), image.height());
        if scale != monitor.scale()
            || !monitor
                .info
                .modes
                .iter()
                .any(|mode| mode.current && mode.dimensions == (width as i32, height as i32))
        {
            return Err("显示器分辨率已改变 / Display resolution changed".into());
        }
        frames.push(MonitorFrame {
            output,
            pixels: image.take(),
            pw_width: width,
            pw_height: height,
            pw_stride: width * 4,
            info: StreamInfo {
                node_id: monitor.info.id,
                size: monitor.logical_size(),
                position: monitor.info.logical_position,
            },
        });
    }
    Ok(CaptureResult { frames })
}

#[async_trait]
impl CaptureMethod for Method {
    async fn capture_frame(&self, outputs: &[Output]) -> crate::AppResult<CaptureResult> {
        if let [output] = outputs {
            let mut images: Vec<(Pixmap, f32)> = Vec::new();
            if unsafe {
                ms_macos_try_display(
                    output.info.id,
                    output.scale(),
                    self.include_cursor,
                    allocate,
                    (&raw mut images).cast(),
                )
            } {
                return frames(outputs, images);
            }
        }
        Filters::displays(outputs, self.include_cursor, false)?
            .capture_frame(outputs)
            .await
    }

    async fn open_session(
        &self,
        outputs: &[Output],
    ) -> capture_session::Result<Box<dyn capture_session::CaptureSession>> {
        let filters = Filters::displays(outputs, self.include_cursor, true)?;
        let first = filters
            .capture_frame(outputs)
            .await
            .map_err(|error| error.to_string())?;
        Ok(capture_session::seeded(
            capture_session::repeated(Box::new(filters), outputs),
            first,
        ))
    }

    async fn capture_active_window(&self) -> crate::AppResult<Capture> {
        let window = unsafe { ms_macos_active_window() };
        if window == 0 {
            return Err("没有可采集的活动窗口 / No active window to capture".into());
        }
        let _visibility = crate::backend::capture_visibility::Guard::begin(
            crate::config::preferences::current()
                .capture
                .hide_own_windows,
        )?;
        let (image, scale) = Filters::open(&[window], true, self.include_cursor, false)?
            .snapshot()?
            .pop()
            .ok_or("Empty window capture")?;
        Ok(Capture {
            pixmap: FrozenPixmap::cached(image),
            scale,
        })
    }
}
