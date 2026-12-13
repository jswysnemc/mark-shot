//! 【Windows窗口识别】【可见快照】保留真实前后顺序，过滤隐藏与穿透窗口，优先使用可见边框

use crate::backend::window_detection::{Window, geometry};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, RECT},
    UI::WindowsAndMessaging::*,
};

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmGetWindowAttribute(
        hwnd: HWND,
        attribute: u32,
        value: *mut std::ffi::c_void,
        size: u32,
    ) -> i32;
}

/// 【Windows窗口识别】【可见边界】按hwnd返回排除隐形缩放边框的物理范围，DWM不可用时回退Win32矩形
fn bounds(hwnd: HWND) -> Option<tiny_skia::Rect> {
    let mut rect = RECT::default();
    let extended = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            9,
            (&mut rect as *mut RECT).cast(),
            size_of::<RECT>() as u32,
        )
    };
    if (extended < 0 || rect.right <= rect.left || rect.bottom <= rect.top)
        && unsafe { GetWindowRect(hwnd, &mut rect) } == 0
    {
        return None;
    }
    geometry::rect(
        rect.left.into(),
        rect.top.into(),
        f64::from(rect.right) - f64::from(rect.left),
        f64::from(rect.bottom) - f64::from(rect.top),
    )
}

/// 【Windows窗口识别】【系统外壳】无参数，判断窗口是否为桌面、任务栏等不可选择的系统外壳类
fn shell_class(hwnd: HWND) -> bool {
    let mut class = [0u16; 64];
    let length = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) }.max(0);
    matches!(
        String::from_utf16_lossy(&class[..length as usize]).as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    )
}

/// 【Windows窗口识别】【快照回调】按hwnd和data收集可选择窗口，返回继续枚举，句柄仅在当前截图会话使用
unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> i32 {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    if pid == std::process::id()
        || unsafe { IsWindowVisible(hwnd) } == 0
        || unsafe { IsIconic(hwnd) } != 0
        || shell_class(hwnd)
    {
        return 1;
    }
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    if style & (WS_EX_LAYERED | WS_EX_TRANSPARENT) == WS_EX_LAYERED | WS_EX_TRANSPARENT {
        return 1;
    }
    let Some(rect) = bounds(hwnd) else {
        return 1;
    };
    let mut cloaked = 0u32;
    if unsafe {
        DwmGetWindowAttribute(
            hwnd,
            14,
            (&mut cloaked as *mut u32).cast(),
            size_of::<u32>() as u32,
        )
    } >= 0
        && cloaked != 0
    {
        return 1;
    }
    let windows = unsafe { &mut *(data as *mut Vec<Window>) };
    if windows.len() < 4096 {
        windows.push(Window {
            rect,
            z_order: Some(-(windows.len() as i32)),
            native_id: hwnd as usize,
        });
    }
    1
}

/// 【Windows窗口识别】【逻辑换算】按窗口中心所在显示器比例把物理矩形转成全局逻辑坐标，与截图布局单位一致
fn logical(
    windows: Vec<Window>,
    monitors: &[crate::backend::windows::native::Monitor],
) -> Vec<Window> {
    let spaces: Vec<_> = monitors
        .iter()
        .map(|monitor| {
            // 1. 【Windows窗口识别】【布局来源】直接复用输出投影，逻辑位置与截图 placements 完全一致
            let output = crate::types::Output::new(monitor.clone());
            let bounds = monitor.bounds;
            let scale = f64::from(output.scale());
            let origin = output.info.logical_position.unwrap_or(output.info.location);
            (bounds, scale, (f64::from(origin.0), f64::from(origin.1)))
        })
        .collect();
    windows
        .into_iter()
        .map(|mut window| {
            let center = (
                f64::from(window.rect.x()) + f64::from(window.rect.width()) / 2.0,
                f64::from(window.rect.y()) + f64::from(window.rect.height()) / 2.0,
            );
            let Some((bounds, scale, origin)) = spaces.iter().find(|(bounds, ..)| {
                center.0 >= f64::from(bounds.left)
                    && center.0 < f64::from(bounds.left) + f64::from(bounds.width)
                    && center.1 >= f64::from(bounds.top)
                    && center.1 < f64::from(bounds.top) + f64::from(bounds.height)
            }) else {
                return window;
            };
            if let Some(rect) = geometry::rect(
                origin.0 + (f64::from(window.rect.x()) - f64::from(bounds.left)) / scale,
                origin.1 + (f64::from(window.rect.y()) - f64::from(bounds.top)) / scale,
                f64::from(window.rect.width()) / scale,
                f64::from(window.rect.height()) / scale,
            ) {
                window.rect = rect;
            }
            window
        })
        .collect()
}

/// 【Windows窗口识别】【冻结枚举】无参数，返回从前到后的全局逻辑窗口矩形，不读取其他进程控件或等待UIA
pub(crate) fn snapshot() -> Vec<Window> {
    let mut windows = Vec::new();
    if unsafe { EnumWindows(Some(collect), (&mut windows as *mut Vec<Window>) as LPARAM) } == 0 {
        log::error!(
            "【Windows窗口识别】【冻结枚举】{}",
            std::io::Error::last_os_error()
        );
    }
    match crate::backend::windows::native::monitors() {
        Ok(monitors) => logical(windows, &monitors),
        Err(error) => {
            log::info!("【Windows窗口识别】【显示器比例】{error}");
            windows
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::windows::native::{Bounds, Monitor};

    /// 【Windows窗口识别测试】【逻辑换算】无参数，150%显示器上的物理窗口转为全局逻辑矩形
    #[test]
    fn physical_rectangles_scale_into_global_logical_space() {
        let monitor = Monitor {
            handle: 1,
            name: "DISPLAY1".into(),
            bounds: Bounds {
                left: 1920,
                top: 0,
                width: 2880,
                height: 1620,
            },
            dpi: 144,
            primary: true,
        };
        let windows = vec![Window {
            rect: geometry::rect(2020.0, 100.0, 300.0, 150.0).unwrap(),
            z_order: Some(0),
            native_id: 1,
        }];
        let logical = logical(windows, &[monitor]);
        assert!((logical[0].rect.x() - (1280.0 + 100.0 / 1.5)).abs() < 1.0);
        assert!((logical[0].rect.width() - 200.0).abs() < 0.01);
        assert!((logical[0].rect.y() - 100.0 / 1.5).abs() < 1.0);
    }
}
