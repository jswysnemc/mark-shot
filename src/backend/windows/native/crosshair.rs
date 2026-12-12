//! 【截图光标】【Windows 指针】窗口持有自定义彩色光标，系统光标不参与资源释放

use crate::backend::crosshair::{self, HOT, SIZE};
use windows_sys::Win32::{
    Graphics::Gdi::{CreateBitmap, DeleteObject},
    UI::WindowsAndMessaging::{CreateIconIndirect, DestroyCursor, HCURSOR, ICONINFO},
};

pub(super) struct Handle(pub(super) HCURSOR);

impl Handle {
    /// 【截图光标】【指针创建】无参数，从共享像素创建带透明通道的系统光标，失败返回空值以使用系统十字
    pub(super) fn new() -> Option<Self> {
        let mut pixels = crosshair::pixels();
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        let size = SIZE as i32;
        // 1. 【截图光标】【位图交接】系统复制颜色和掩码位图，创建结束后立即释放两个临时资源
        unsafe {
            let color = CreateBitmap(size, size, 1, 32, pixels.as_ptr().cast());
            if color.is_null() {
                return None;
            }
            let mask = CreateBitmap(size, size, 1, 1, std::ptr::null());
            if mask.is_null() {
                DeleteObject(color);
                return None;
            }
            let cursor = CreateIconIndirect(&ICONINFO {
                fIcon: 0,
                xHotspot: HOT,
                yHotspot: HOT,
                hbmMask: mask,
                hbmColor: color,
            });
            DeleteObject(mask);
            DeleteObject(color);
            (!cursor.is_null()).then(|| Self(cursor))
        }
    }
}

impl Drop for Handle {
    /// 【截图光标】【句柄释放】窗口销毁后回收自定义光标，无参数及返回值
    fn drop(&mut self) {
        unsafe {
            DestroyCursor(self.0);
        }
    }
}
