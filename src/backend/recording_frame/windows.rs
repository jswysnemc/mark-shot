//! 【录制边框】【Windows 窗口】顶层窄窗口不激活、不接收鼠标输入，生命周期独立于控制面板

use super::{COLOR, geometry};
use crate::backend::windows::native;
use std::{
    sync::mpsc::{Receiver, TryRecvError},
    time::Duration,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

/// 【录制边框】【窗口显示】按 name 匹配显示器，在物理帧 size 的选区 crop 外绘制边线，收到 stop 后返回并释放所有窗口
pub(super) fn run(
    name: &str,
    crop: [u32; 4],
    size: (u32, u32),
    stop: &Receiver<()>,
) -> crate::AppResult {
    let monitors = native::monitors()?;
    let monitor = if name.is_empty() {
        monitors
            .iter()
            .find(|monitor| monitor.primary)
            .or(monitors.first())
    } else {
        monitors.iter().find(|monitor| monitor.name == name)
    }
    .ok_or("recording display removed")?;
    let origin = monitor.bounds;
    let queue = native::EventQueue::default();
    let mut windows = Vec::new();
    for edge in geometry::edges(
        crop,
        size,
        (origin.width.try_into()?, origin.height.try_into()?),
    ) {
        let mut window = native::Window::new(
            native::WindowOptions {
                title: "Mark Shot - Recording Region".into(),
                bounds: native::Bounds {
                    left: origin.left + edge.x(),
                    top: origin.top + edge.y(),
                    width: edge.width(),
                    height: edge.height(),
                },
                minimum: (1, 1),
                topmost: true,
                activate: false,
                layered: true,
                owner: 0,
                tool_window: false,
            },
            queue.clone(),
        )?;
        // 1. 【录制边框】【输入穿透】在首帧显示前设置工具窗口标志和鼠标穿透，保持应用焦点
        unsafe {
            let hwnd = window.handle() as _;
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            SetWindowLongPtrW(
                hwnd,
                GWL_EXSTYLE,
                (style | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT) as isize,
            );
        }
        let _ = window.set_capture_excluded(true);
        window.set_rgba(
            (edge.width(), edge.height()),
            &COLOR.repeat((edge.width() * edge.height()) as usize),
        )?;
        windows.push(window);
    }
    while stop.try_recv() == Err(TryRecvError::Empty) {
        native::dispatch(&[], Some(Duration::from_millis(80)))?;
        while queue.pop().is_some() {}
    }
    Ok(())
}
