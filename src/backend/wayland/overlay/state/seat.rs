// ── Seat Management ──────────────────────────────────────────────────────────
// reminder: wl_seat represents a logical input device that bundles together
// stuff like mouse (pointer), keyboard
//
// We monitor for new capabilities (keyboard & mouse) to initialize input handlers
use smithay_client_toolkit::seat::{Capability, SeatHandler};
use wayland_client::protocol::wl_seat;
use wayland_client::{Connection, Proxy, QueueHandle};

use crate::backend::wayland::overlay::state::OverlayState;

impl OverlayState {
    /// 【触摸屏】【设备释放】按 seat 取消当前手势并释放对应协议对象，无返回值
    fn remove_touch(&mut self, seat: &wl_seat::WlSeat) {
        if self.touch_seat.as_ref() != Some(seat) {
            return;
        }
        self.cancel_touch();
        self.touch_seat = None;
        if let Some(touch) = self.touch.take()
            && touch.version() >= 3
        {
            touch.release();
            self.pending_flush = true;
        }
    }

    /// 【Wayland输入】【指针移除】释放 seat 的指针，仅在它持有焦点时重置光标，无返回值
    fn remove_pointer(&mut self, seat: &wl_seat::WlSeat) {
        if self.cursors.remove(seat).is_some() {
            self.pending_flush = true;
        }
        if self.pointer_seat.as_ref() == Some(seat) {
            self.pointer_seat = None;
            self.pointer_enter_serial = 0;
            self.pointer_surface_idx = None;
            self.cursor_applied_since_enter = false;
        }
    }
}

impl SeatHandler for OverlayState {
    fn seat_state(&mut self) -> &mut smithay_client_toolkit::seat::SeatState {
        &mut self.seat
    }
    /// 【Wayland输入】【设备绑定】按 seat 的 capability 通过 qh 创建输入设备，完成后刷新连接；空闲时也能收到键盘映射，无返回值
    fn new_capability(
        &mut self,
        connection: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: smithay_client_toolkit::seat::Capability,
    ) {
        match capability {
            Capability::Pointer => {
                if !self.cursors.contains_key(&seat)
                    && let Some(pointer) = super::cursor::Pointer::new(self, connection, qh, &seat)
                {
                    self.cursors.insert(seat.clone(), pointer);
                }
            }
            Capability::Keyboard => {
                // Initialize keyboard
                let _ = self.seat.get_keyboard(qh, &seat, None);
                self.text_input.bind(&seat, qh);
            }
            // 【触摸屏】【事件绑定】与指针共用 OverlayEvent；触摸事件在 state/touch.rs 中转换为指针事件
            Capability::Touch if self.touch.is_none() => {
                if let Ok(touch) = self.seat.get_touch(qh, &seat) {
                    self.touch = Some(touch);
                    self.touch_seat = Some(seat.clone());
                }
            }
            _ => {}
        }
        self.primary_selection.seat(&seat, qh);
        if let Some(core) = &self.clipboard {
            core.borrow_mut().seat(&seat, qh);
        }
        // 1. 【Wayland输入】【绑定交付】能力通知本身不产生画布事件，不能等待下一次重绘才提交设备请求
        self.pending_flush = true;
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    /// 【输入法】【能力移除】按 seat、capability 移除键盘输入法对象并通知失焦，其他参数来自协议，无返回值
    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: smithay_client_toolkit::seat::Capability,
    ) {
        if capability == Capability::Pointer {
            self.remove_pointer(&seat);
        }
        if capability == Capability::Touch {
            self.remove_touch(&seat);
        }
        if capability == Capability::Keyboard {
            if let Some(focus) = self.text_input.remove(&seat) {
                self.events
                    .push_back(crate::types::OverlayEvent::TextInputLeave { focus_id: focus.id });
            }
            self.pending_flush = true;
        }
    }
    /// 【输入法】【设备释放】移除 seat 的输入法对象并交付失焦，其他参数来自协议，无返回值
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        self.remove_pointer(&seat);
        self.remove_touch(&seat);
        self.primary_selection.remove(&seat);
        if let Some(focus) = self.text_input.remove(&seat) {
            self.events
                .push_back(crate::types::OverlayEvent::TextInputLeave { focus_id: focus.id });
        }
        self.pending_flush = true;
    }
}
