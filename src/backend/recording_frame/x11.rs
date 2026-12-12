//! 【录制边框】【X11 窗口】使用纯色背景窄窗口，不创建覆盖桌面的像素缓冲

use super::{COLOR, geometry, output};
use crate::backend::x11::connection::Display;
use std::{
    sync::mpsc::{Receiver, RecvTimeoutError},
    time::Duration,
};
use x11rb::{
    connection::Connection,
    protocol::{
        shape::{ConnectionExt as _, SK, SO},
        xproto::*,
    },
};

/// 【录制边框】【X11 显示】借助独立连接 server 在 name 输出外侧显示 crop，size 为物理尺寸，收到 stop 后断开连接并释放窗口
pub(super) fn run(
    server: Display,
    name: &str,
    crop: [u32; 4],
    size: (u32, u32),
    stop: &Receiver<()>,
) -> crate::AppResult {
    let outputs = server.outputs()?;
    let monitor = output(&outputs, name)?;
    let (x, y) = monitor.info.location;
    let conn = &server.connection;
    let root = server.screen();
    let pixel = conn
        .alloc_color(
            root.default_colormap,
            u16::from(COLOR[0]) * 257,
            u16::from(COLOR[1]) * 257,
            u16::from(COLOR[2]) * 257,
        )?
        .reply()?
        .pixel;
    let mut windows = Vec::new();
    for edge in geometry::edges(crop, size, (size.0.try_into()?, size.1.try_into()?)) {
        let id = conn.generate_id()?;
        conn.create_window(
            root.root_depth,
            id,
            root.root,
            (x + edge.x()).try_into()?,
            (y + edge.y()).try_into()?,
            edge.width().try_into()?,
            edge.height().try_into()?,
            0,
            WindowClass::INPUT_OUTPUT,
            root.root_visual,
            &CreateWindowAux::new()
                .override_redirect(1)
                .background_pixel(pixel),
        )?
        .check()?;
        // 1. 【录制边框】【输入穿透】空输入区域生效后再显示，避免拦截底层窗口的拖动
        conn.shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, id, 0, 0, &[])?
            .check()?;
        conn.map_window(id)?.check()?;
        windows.push(id);
    }
    conn.flush()?;
    // 2. 【录制边框】【层级保持】应用窗口切换时恢复边线层级，纯色背景由显示服务自动重绘
    while stop.recv_timeout(Duration::from_millis(400)) == Err(RecvTimeoutError::Timeout) {
        for id in &windows {
            conn.configure_window(*id, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE))?;
        }
        conn.flush()?;
    }
    Ok(())
}
