pub(super) mod events;
pub(super) mod popup;

use crate::{
    AppResult,
    backend::window::WindowEdge,
    types::{CursorIcon, DamageRect, image_window::Action, text_input::Snapshot},
};
use std::{
    ffi::{CString, c_char, c_void},
    ptr::{self, NonNull},
    sync::atomic::{AtomicU64, Ordering},
};

type Handle = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

#[repr(C)]
struct Caret {
    offset: u32,
    rect: Rect,
}

impl Rect {
    pub fn output(output: &crate::types::Output) -> AppResult<Self> {
        let (w, h) = output.logical_size().ok_or("missing macOS display size")?;
        Ok(Self::new(
            output.info.location,
            (w.try_into()?, h.try_into()?),
        ))
    }

    pub fn new((x, y): (i32, i32), (w, h): (u32, u32)) -> Self {
        Self { x, y, w, h }
    }

    pub fn center(self, size: (u32, u32)) -> Self {
        let x = self
            .x
            .saturating_add((self.w.saturating_sub(size.0) / 2) as i32);
        let y = self
            .y
            .saturating_add((self.h.saturating_sub(size.1) / 2) as i32);
        Self::new((x, y), size)
    }

    pub fn local(self, rect: tiny_skia::IntRect) -> Self {
        Self::new(
            (
                self.x.saturating_add(rect.x()),
                self.y.saturating_add(rect.y()),
            ),
            (rect.width(), rect.height()),
        )
    }
}

#[repr(i32)]
#[derive(Clone, Copy)]
pub(super) enum Role {
    Window,
    Overlay,
    Menu,
    Panel,
    Edge,
}

unsafe extern "C" {
    fn ms_ui_init() -> bool;
    fn ms_ui_restore_focus();
    fn ms_ui_create(
        token: u64,
        role: Role,
        title: *const c_char,
        bounds: Rect,
        minimum: Rect,
        parent: Handle,
    ) -> Handle;
    fn ms_ui_destroy(window: Handle);
    fn ms_ui_frame(window: Handle) -> Rect;
    fn ms_ui_screen(window: Handle) -> Rect;
    fn ms_ui_scale(window: Handle) -> f64;
    fn ms_ui_move(window: Handle, frame: Rect);
    fn ms_ui_action(window: Handle, command: i32);
    fn ms_ui_block(window: Handle, blocked: bool);
    fn ms_ui_ignore(window: Handle, ignore: bool);
    fn ms_ui_level(window: Handle, level: i32);
    fn ms_ui_cursor(window: Handle, cursor: i32);
    fn ms_ui_bitmap(window: Handle, width: u32, height: u32, background: bool) -> *mut u8;
    fn ms_ui_dirty(window: Handle, dirty: Rect);
    fn ms_ui_present(window: Handle, activate: bool);
    fn ms_ui_hide(window: Handle);
    fn ms_ui_input(
        window: Handle,
        target: u64,
        cursor: Rect,
        text: *const u8,
        length: usize,
        begin: usize,
        end: usize,
        points: *const Caret,
        count: usize,
    );
}

pub(super) struct Window {
    pub id: u64,
    handle: NonNull<c_void>,
    staged: bool,
}

impl Window {
    pub fn new(
        title: &str,
        role: Role,
        bounds: Rect,
        minimum: (u32, u32),
        parent: Option<&Window>,
    ) -> AppResult<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        if !unsafe { ms_ui_init() } {
            return Err("AppKit windows must be created on the macOS main thread".into());
        }
        if bounds.w == 0
            || bounds.h == 0
            || u64::from(bounds.w) * u64::from(bounds.h) > 64 * 1024 * 1024
        {
            return Err("invalid macOS window dimensions".into());
        }
        let title = CString::new(title)?;
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let owner = parent.map_or(ptr::null_mut(), Self::ptr);
        let handle = unsafe {
            ms_ui_create(
                id,
                role,
                title.as_ptr(),
                bounds,
                Rect::new((0, 0), minimum),
                owner,
            )
        };
        Ok(Self {
            id,
            handle: NonNull::new(handle).ok_or("cannot create AppKit window")?,
            staged: false,
        })
    }

    fn ptr(&self) -> Handle {
        self.handle.as_ptr()
    }

    pub fn frame(&self) -> Rect {
        unsafe { ms_ui_frame(self.ptr()) }
    }

    pub fn screen(&self) -> Rect {
        unsafe { ms_ui_screen(self.ptr()) }
    }

    pub fn scale(&self) -> f32 {
        unsafe { ms_ui_scale(self.ptr()) as f32 }
    }

    pub fn pixel_size(&self) -> (u32, u32) {
        let frame = self.frame();
        crate::types::px_size((frame.w, frame.h), self.scale())
    }

    pub fn set_frame(&mut self, rect: Rect) {
        unsafe { ms_ui_move(self.ptr(), rect) }
    }

    pub fn action(&mut self, action: Action, proportional: bool) {
        let code = match action {
            Action::Move => -1,
            Action::Minimize => -2,
            Action::ToggleMaximize => -3,
            Action::Resize(edge) => {
                let sides = match edge {
                    WindowEdge::Top => 1,
                    WindowEdge::Left => 2,
                    WindowEdge::Bottom => 4,
                    WindowEdge::Right => 8,
                    WindowEdge::TopLeft => 3,
                    WindowEdge::BottomLeft => 6,
                    WindowEdge::TopRight => 9,
                    WindowEdge::BottomRight => 12,
                };
                sides | if proportional { 16 } else { 0 }
            }
        };
        unsafe { ms_ui_action(self.ptr(), code) }
    }

    pub fn block(&mut self, blocked: bool) {
        unsafe { ms_ui_block(self.ptr(), blocked) }
    }

    pub fn ignore(&mut self, ignore: bool) {
        unsafe { ms_ui_ignore(self.ptr(), ignore) }
    }

    pub fn level(&mut self, top: bool, above: bool) {
        let level = if top { 1 + i32::from(above) } else { 0 };
        unsafe { ms_ui_level(self.ptr(), level) }
    }

    pub fn cursor(&mut self, cursor: CursorIcon) {
        let code = match cursor {
            CursorIcon::Default => 0,
            CursorIcon::Crosshair => 1,
            CursorIcon::Pointer => 2,
            CursorIcon::Progress => 3,
            CursorIcon::Text => 4,
            CursorIcon::Grab => 5,
            CursorIcon::Grabbing => 6,
            CursorIcon::NsResize => 7,
            CursorIcon::EwResize => 8,
            CursorIcon::NeswResize => 9,
            CursorIcon::NwseResize => 10,
        };
        unsafe { ms_ui_cursor(self.ptr(), code) }
    }

    fn bitmap(&mut self, (width, height): (u32, u32), background: bool) -> AppResult<&mut [u8]> {
        let buffer = unsafe { ms_ui_bitmap(self.ptr(), width, height, background) };
        if buffer.is_null() {
            return Err("cannot allocate macOS bitmap".into());
        }
        Ok(unsafe { std::slice::from_raw_parts_mut(buffer, width as usize * height as usize * 4) })
    }

    pub fn background(&mut self, pixels: Option<(&[u8], (u32, u32))>) -> AppResult {
        if let Some((data, size)) = pixels {
            let target = self.bitmap(size, true)?;
            if data.len() != target.len() {
                return Err("invalid macOS background pixels".into());
            }
            target.copy_from_slice(data);
        } else {
            unsafe { ms_ui_bitmap(self.ptr(), 0, 0, true) };
        }
        Ok(())
    }

    fn dirty(&mut self, size: (u32, u32), damage: Option<DamageRect>) {
        let (x, y, w, h) = damage.unwrap_or((0, 0, size.0, size.1));
        unsafe { ms_ui_dirty(self.ptr(), Rect::new((x as i32, y as i32), (w, h))) }
        self.staged = true;
    }

    pub fn scene(&mut self, frame: crate::types::capture_scene::Frame<'_>) -> AppResult {
        let size = (frame.foreground.width(), frame.foreground.height());
        crate::backend::software_scene::compose(&frame, self.bitmap(size, false)?, false)?;
        self.dirty(size, frame.damage);
        Ok(())
    }

    pub fn stage(
        &mut self,
        pixels: &[u8],
        size: (u32, u32),
        damage: Option<DamageRect>,
    ) -> AppResult {
        let target = self.bitmap(size, false)?;
        if pixels.len() != target.len() {
            return Err("macOS frame does not match its pixel grid".into());
        }
        if let Some((x, y, w, h)) = damage {
            if x > size.0 || y > size.1 || w > size.0 - x || h > size.1 - y {
                return Err("invalid macOS damage rectangle".into());
            }
            for row in y..y + h {
                let start = (row * size.0 + x) as usize * 4;
                let end = start + w as usize * 4;
                target[start..end].copy_from_slice(&pixels[start..end]);
            }
        } else {
            target.copy_from_slice(pixels);
        }
        self.dirty(size, damage);
        Ok(())
    }

    pub fn flush(&mut self, activate: bool) {
        if std::mem::take(&mut self.staged) {
            unsafe { ms_ui_present(self.ptr(), activate) }
        }
    }

    pub fn hide(&mut self) {
        self.staged = false;
        unsafe { ms_ui_hide(self.ptr()) }
    }

    pub fn input(&mut self, snapshot: Option<&Snapshot>) {
        let rect = |(x, y, w, h): (i32, i32, i32, i32)| {
            Rect::new((x, y), (w.max(1) as u32, h.max(1) as u32))
        };
        let cursor = snapshot
            .and_then(|s| s.cursor_rect)
            .map(rect)
            .unwrap_or_default();
        let points = snapshot
            .and_then(|s| s.composition.as_ref())
            .map(|composition| {
                composition
                    .positions
                    .iter()
                    .map(|&(offset, r)| Caret {
                        offset,
                        rect: rect(r),
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let (text, a, b) = snapshot
            .and_then(|s| s.surrounding.as_ref())
            .and_then(|s| {
                let a = s.cursor.min(s.anchor) as usize;
                let b = s.cursor.max(s.anchor) as usize;
                (s.text.is_char_boundary(a) && s.text.is_char_boundary(b)).then_some((
                    s.text.as_str(),
                    a,
                    b,
                ))
            })
            .unwrap_or_default();
        unsafe {
            ms_ui_input(
                self.ptr(),
                snapshot.map_or(0, |s| s.target_id),
                cursor,
                text.as_ptr(),
                text.len(),
                a,
                b,
                points.as_ptr(),
                points.len(),
            )
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        unsafe { ms_ui_destroy(self.ptr()) }
    }
}

pub(super) fn restore_focus() {
    unsafe { ms_ui_restore_focus() }
}
