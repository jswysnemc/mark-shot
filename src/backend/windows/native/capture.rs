//! 【Windows捕获】【原生像素】优先用 WGC/D3D11 读取桌面合成结果，旧系统与异常路径回退 GDI，均返回紧密 BGRA

use super::{Bitmap, Bounds, wgc};
use std::io;
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{BitBlt, CAPTUREBLT, DeleteObject, GetDC, HDC, ReleaseDC, SRCCOPY},
    UI::WindowsAndMessaging::{
        CURSOR_SHOWING, CURSORINFO, DI_NORMAL, DrawIconEx, GetCursorInfo, GetIconInfo,
        GetSystemMetrics, GetWindowRect, ICONINFO, IsIconic, SM_CXVIRTUALSCREEN,
        SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    },
};

#[link(name = "dwmapi")]
unsafe extern "system" {
    /// 【Windows捕获】【可见边界】读取窗口排除隐形边框后的 DWM 物理矩形
    fn DwmGetWindowAttribute(
        hwnd: HWND,
        attribute: u32,
        value: *mut std::ffi::c_void,
        size: u32,
    ) -> i32;
}

struct DesktopDc(HDC);
impl Drop for DesktopDc {
    /// 【Windows捕获】【桌面上下文释放】无参数，归还本次借用的桌面设备上下文，不销毁系统桌面，无返回值
    fn drop(&mut self) {
        unsafe {
            ReleaseDC(std::ptr::null_mut(), self.0);
        }
    }
}

/// 【Windows捕获】【光标合成】按bounds将当前原生光标绘入bitmap，返回系统结果，不可见或没有光标时保持原图
fn cursor(bitmap: &Bitmap, bounds: Bounds) -> io::Result<()> {
    let mut cursor: CURSORINFO = unsafe { std::mem::zeroed() };
    cursor.cbSize = size_of::<CURSORINFO>() as u32;
    if unsafe { GetCursorInfo(&mut cursor) } == 0 {
        return Err(super::last_error());
    }
    if cursor.flags & CURSOR_SHOWING == 0 || cursor.hCursor.is_null() {
        return Ok(());
    }
    let mut icon: ICONINFO = unsafe { std::mem::zeroed() };
    if unsafe { GetIconInfo(cursor.hCursor, &mut icon) } == 0 {
        return Err(super::last_error());
    }
    let result = unsafe {
        DrawIconEx(
            bitmap.dc(),
            cursor.ptScreenPos.x - bounds.left - icon.xHotspot as i32,
            cursor.ptScreenPos.y - bounds.top - icon.yHotspot as i32,
            cursor.hCursor,
            0,
            0,
            0,
            std::ptr::null_mut(),
            DI_NORMAL,
        )
    };
    // 1. 【Windows捕获】【光标副本回收】系统光标保持借用，GetIconInfo创建的颜色与遮罩副本分别销毁
    unsafe {
        if !icon.hbmColor.is_null() {
            DeleteObject(icon.hbmColor);
        }
        if !icon.hbmMask.is_null() {
            DeleteObject(icon.hbmMask);
        }
    }
    if result == 0 {
        Err(super::last_error())
    } else {
        Ok(())
    }
}

/// 【Windows捕获】【区域读取】按bounds和include_cursor返回紧密BGRA屏幕像素，所有背景像素不透明；本次位图和DC随后释放
fn gdi(bounds: Bounds, include_cursor: bool) -> io::Result<Vec<u8>> {
    let mut bitmap = Bitmap::new((bounds.width, bounds.height))?;
    let desktop = DesktopDc(unsafe { GetDC(std::ptr::null_mut()) });
    if desktop.0.is_null() {
        return Err(super::last_error());
    }
    if unsafe {
        BitBlt(
            bitmap.dc(),
            0,
            0,
            bounds.width as i32,
            bounds.height as i32,
            desktop.0,
            bounds.left,
            bounds.top,
            SRCCOPY | CAPTUREBLT,
        )
    } == 0
    {
        return Err(super::last_error());
    }
    if include_cursor {
        cursor(&bitmap, bounds)?;
    }
    for pixel in bitmap.pixels_mut().as_chunks_mut::<4>().0 {
        pixel[3] = 255;
    }
    Ok(bitmap.pixels().to_vec())
}

/// 【Windows捕获】【现代路径开关】无参数，`MARK_SHOT_CAPTURE=gdi` 时跳过 WGC，供驱动异常时强制传统路径
fn wgc_disabled() -> bool {
    std::env::var("MARK_SHOT_CAPTURE").is_ok_and(|value| value.eq_ignore_ascii_case("gdi"))
}

/// 【Windows捕获】【区域读取】按bounds和include_cursor返回紧密BGRA；WGC不可用时回退GDI，不改变请求坐标
pub fn capture(bounds: Bounds, include_cursor: bool) -> io::Result<Vec<u8>> {
    if !wgc_disabled() {
        match wgc::capture(bounds, include_cursor) {
            Ok(pixels) => return Ok(pixels),
            Err(error) => log::info!("【Windows捕获】【WGC区域回退】{error}"),
        }
    }
    gdi(bounds, include_cursor)
}

/// 【Windows捕获】【窗口读取】按hwnd捕获窗口自身合成内容，WGC不可用时按DWM可见范围回退GDI，返回像素与尺寸
pub fn capture_window(hwnd: isize, include_cursor: bool) -> io::Result<(Vec<u8>, u32, u32)> {
    if hwnd == 0 || unsafe { IsIconic(hwnd as *mut _) } != 0 {
        return Err(io::Error::other("Windows has no visible foreground window"));
    }
    if !wgc_disabled() {
        match wgc::window(hwnd, include_cursor) {
            Ok(result) => return Ok(result),
            Err(error) => log::info!("【Windows捕获】【WGC窗口回退】{error}"),
        }
    }
    let bounds = visible_bounds(hwnd)?;
    let pixels = gdi(bounds, include_cursor)?;
    Ok((pixels, bounds.width, bounds.height))
}

/// 【Windows捕获】【可见范围】按hwnd返回DWM可见边框与虚拟桌面交集，窗口最小化或完全在桌面外时返回错误
fn visible_bounds(hwnd: isize) -> io::Result<Bounds> {
    if hwnd == 0 || unsafe { IsIconic(hwnd as *mut _) } != 0 {
        return Err(io::Error::other("Windows has no visible foreground window"));
    }
    let mut rect: windows_sys::Win32::Foundation::RECT = unsafe { std::mem::zeroed() };
    // 1. 【Windows捕获】【可见边框】优先读取DWM可见边框，排除Win32矩形包含的隐形缩放边
    let visible = unsafe {
        DwmGetWindowAttribute(
            hwnd as *mut _,
            9,
            std::ptr::from_mut(&mut rect).cast(),
            size_of_val(&rect) as u32,
        )
    };
    if visible < 0 && unsafe { GetWindowRect(hwnd as *mut _, &mut rect) } == 0
        || rect.right <= rect.left
        || rect.bottom <= rect.top
    {
        return Err(io::Error::last_os_error());
    }
    // 2. 【Windows捕获】【桌面范围】只保留虚拟桌面内的部分，避免窗口贴边时捕获黑色未映射区域
    let desktop = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    };
    let left = rect.left.max(desktop.0);
    let top = rect.top.max(desktop.1);
    let right = rect.right.min(desktop.0.saturating_add(desktop.2));
    let bottom = rect.bottom.min(desktop.1.saturating_add(desktop.3));
    if right <= left || bottom <= top {
        return Err(io::Error::other(
            "the foreground window is outside the desktop",
        ));
    }
    Ok(Bounds {
        left,
        top,
        width: (right - left) as u32,
        height: (bottom - top) as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Graphics::Gdi::GdiFlush;

    /// 【Windows捕获测试】【私有像素对照】无参数，只在明确私有Wine/Xvfb中绘制原生样本，捕获完整区域必须逐字节相同，无返回值
    #[test]
    #[ignore = "requires the private Windows test runtime"]
    fn native_screen_capture_preserves_region_origin_rows_and_exact_pixels() {
        assert_eq!(
            std::env::var("MARK_SHOT_PRIVATE_WINDOWS_TEST").as_deref(),
            Ok("1")
        );
        let displays = super::super::monitors().unwrap();
        assert!(!displays.is_empty());
        let bounds = Bounds {
            left: displays[0].bounds.left + 64,
            top: displays[0].bounds.top + 96,
            width: 32,
            height: 24,
        };
        let mut source = Bitmap::new((bounds.width, bounds.height)).unwrap();
        for (index, pixel) in source
            .pixels_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
        {
            let x = index % bounds.width as usize;
            let y = index / bounds.width as usize;
            pixel.copy_from_slice(&[(x * 7) as u8, (y * 9) as u8, ((x + y) * 3) as u8, 255]);
        }
        let expected = source.pixels().to_vec();
        let desktop = DesktopDc(unsafe { GetDC(std::ptr::null_mut()) });
        assert!(!desktop.0.is_null());
        assert_ne!(
            unsafe {
                BitBlt(
                    desktop.0,
                    bounds.left,
                    bounds.top,
                    bounds.width as i32,
                    bounds.height as i32,
                    source.dc(),
                    0,
                    0,
                    SRCCOPY,
                )
            },
            0
        );
        unsafe {
            GdiFlush();
        }
        let actual = gdi(bounds, false).unwrap();
        assert!(
            actual == expected,
            "native region capture changed the painted sample pixels"
        );
        assert_eq!(capture(bounds, true).unwrap().len(), expected.len());
    }
}
