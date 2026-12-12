//! 【X11光标】【共享资源】十字形状使用透明掩码，其他指针沿用核心字体

use super::connection::Display;
use crate::{backend::crosshair, types::CursorIcon};
use x11rb::{connection::Connection, protocol::xproto::*};

/// 【X11光标】【资源交付】按 display、windows 和 icon 设置光标，返回协议结果并回收临时资源
pub(super) fn set(
    display: &Display,
    windows: impl IntoIterator<Item = Window>,
    icon: CursorIcon,
) -> crate::AppResult {
    let cursor = display.connection.generate_id()?;
    if icon == CursorIcon::Crosshair {
        create_crosshair(display, cursor)?;
    } else {
        let glyph = match icon {
            CursorIcon::Default | CursorIcon::Crosshair => 68,
            CursorIcon::Pointer => 60,
            CursorIcon::Progress => 150,
            CursorIcon::Text => 152,
            CursorIcon::Grab | CursorIcon::Grabbing => 52,
            CursorIcon::NsResize => 116,
            CursorIcon::EwResize => 108,
            CursorIcon::NeswResize => 136,
            CursorIcon::NwseResize => 134,
        };
        let font = display.connection.generate_id()?;
        display.connection.open_font(font, b"cursor")?.check()?;
        let result = display
            .connection
            .create_glyph_cursor(
                cursor,
                font,
                font,
                glyph,
                glyph + 1,
                0,
                0,
                0,
                65535,
                65535,
                65535,
            )?
            .check();
        display.connection.close_font(font)?;
        result?;
    }
    let result = (|| {
        for window in windows {
            display
                .connection
                .change_window_attributes(window, &ChangeWindowAttributesAux::new().cursor(cursor))?
                .check()?;
        }
        Ok(())
    })();
    display.connection.free_cursor(cursor)?;
    result
}

/// 【X11光标】【十字掩码】按 display 和 cursor 创建单色透明十字，返回服务端绘制结果
fn create_crosshair(display: &Display, cursor: Cursor) -> crate::AppResult {
    let conn = &display.connection;
    let size = crosshair::SIZE as u16;
    let hot = crosshair::HOT as u16;
    let mask = conn.generate_id()?;
    let gc = conn.generate_id()?;
    // 1. 【X11光标】【掩码绘制】用服务端矩形填充一位位图，避免依赖本机与显示服务的位序
    conn.create_pixmap(1, mask, display.screen().root, size, size)?;
    conn.create_gc(gc, mask, &CreateGCAux::new().foreground(0))?;
    conn.poly_fill_rectangle(
        mask,
        gc,
        &[Rectangle {
            x: 0,
            y: 0,
            width: size,
            height: size,
        }],
    )?;
    conn.change_gc(gc, &ChangeGCAux::new().foreground(1))?;
    let strokes = crosshair::STROKES.map(|(x, y, w, h)| Rectangle {
        x: x as i16,
        y: y as i16,
        width: w as u16,
        height: h as u16,
    });
    conn.poly_fill_rectangle(mask, gc, &strokes)?;
    conn.free_gc(gc)?;
    // 2. 【X11光标】【透明背景】图案和掩码使用同一位图，仅笔画区域可见
    let [r, g, b] = crosshair::RED.map(|v| u16::from(v) * 257);
    let result = conn
        .create_cursor(cursor, mask, mask, r, g, b, 0, 0, 0, hot, hot)?
        .check();
    conn.free_pixmap(mask)?;
    result?;
    Ok(())
}
