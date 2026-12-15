//! 【截图光标】【Wayland 指针】十字光标使用独立表面，其他光标由合成器或系统主题提供

use super::OverlayState;
use crate::{
    backend::{
        crosshair,
        wayland::utils::shm::{ShmBuffer, create_shm_buffer},
    },
    types::CursorIcon,
};
use smithay_client_toolkit::seat::pointer::{CursorIcon as Shape, ThemedPointer};
use wayland_client::{
    Connection, QueueHandle,
    protocol::{wl_seat::WlSeat, wl_surface::WlSurface},
};

pub struct Pointer {
    theme: ThemedPointer,
    connection: Connection,
    crosshair: Option<(WlSurface, ShmBuffer)>,
}

impl Pointer {
    /// 【截图光标】【指针创建】按 state、连接 connection、队列 qh 和设备 seat 创建主题指针，无法绑定设备时返回空值
    pub(super) fn new(
        state: &mut OverlayState,
        connection: &Connection,
        qh: &QueueHandle<OverlayState>,
        seat: &WlSeat,
    ) -> Option<Self> {
        let theme = state
            .seat
            .get_pointer_with_theme::<_, ()>(
                qh,
                seat,
                state.shm.wl_shm(),
                state.compositor_state.create_surface(qh),
                Default::default(),
            )
            .ok()?;
        // 1. 【截图光标】【像素缓存】静态表面只提交一次，分配失败时仍可使用主题十字
        let crosshair = create_shm_buffer(&mut state.pool, crosshair::SIZE, crosshair::SIZE)
            .ok()
            .and_then(|mut buffer| {
                buffer.write_pixels(&mut state.pool, &crosshair::pixels());
                let surface = state.compositor_state.create_surface(qh);
                buffer.buffer.attach_to(&surface).ok()?;
                surface.damage(0, 0, crosshair::SIZE as i32, crosshair::SIZE as i32);
                Some((surface, buffer))
            });
        Some(Self {
            theme,
            connection: connection.clone(),
            crosshair,
        })
    }

    /// 【截图光标】【图标切换】按进入序列号 serial 为当前指针设置 icon，返回协议请求是否成功
    fn apply(&self, serial: u32, icon: CursorIcon) -> bool {
        if icon == CursorIcon::Crosshair
            && let Some((surface, _)) = &self.crosshair
        {
            let hot = crosshair::HOT as i32;
            self.theme
                .pointer()
                .set_cursor(serial, Some(surface), hot, hot);
            surface.commit();
            true
        } else {
            self.theme
                .set_cursor(&self.connection, map_cursor_icon(icon))
                .is_ok()
        }
    }
}

impl Drop for Pointer {
    /// 【截图光标】【表面释放】设备移除时销毁专用十字表面，无参数及返回值
    fn drop(&mut self) {
        if let Some((surface, _)) = &self.crosshair {
            surface.destroy();
        }
    }
}

/// 【截图光标】【主题映射】按 icon 返回系统指针名称
fn map_cursor_icon(icon: CursorIcon) -> Shape {
    match icon {
        CursorIcon::Default => Shape::Default,
        CursorIcon::Crosshair => Shape::Crosshair,
        CursorIcon::Pointer => Shape::Pointer,
        CursorIcon::Progress => Shape::Progress,
        CursorIcon::Text => Shape::Text,
        CursorIcon::Grab => Shape::Grab,
        CursorIcon::Grabbing => Shape::Grabbing,
        CursorIcon::NsResize => Shape::NsResize,
        CursorIcon::EwResize => Shape::EwResize,
        CursorIcon::NeswResize => Shape::NeswResize,
        CursorIcon::NwseResize => Shape::NwseResize,
    }
}

impl OverlayState {
    /// 【截图光标】【状态同步】按 icon 更新当前设备并请求刷新，无返回值
    pub fn apply_cursor(&mut self, icon: CursorIcon) {
        if icon == self.current_cursor_icon && self.cursor_applied_since_enter {
            return;
        }
        self.current_cursor_icon = icon;
        if self.pointer_enter_serial != 0
            && let Some(seat) = &self.pointer_seat
            && let Some(pointer) = self.cursors.get(seat)
            && pointer.apply(self.pointer_enter_serial, icon)
        {
            self.cursor_applied_since_enter = true;
            self.pending_flush = true;
        }
    }
}
