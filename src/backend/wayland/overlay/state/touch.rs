// ── touch input handling ─────────────────────────────────────────────
// The capture overlay only asks the seat for pointer input, so a touchscreen
// would otherwise be ignored. Map the first finger onto the same OverlayEvent
// stream as the pointer: down = left press, motion = PointerMove, up = release.
// Coordinates arrive surface-local, exactly like wl_pointer positions, so the
// existing canvas conversion and toolbar hit-testing are reused unchanged.
// 1. 【触摸屏】【事件映射】第一根手指 down/motion/up 映射成覆盖层左键按下/移动/抬起，
//    第二根手指忽略，cancel 释放按下状态；不改写 pointer 焦点状态，避免 niri 触摸时
//    隐藏鼠标产生的 wl_pointer.leave 取消隐式抓取。

use smithay_client_toolkit::seat::pointer::{PointerEvent, PointerEventKind};
use smithay_client_toolkit::seat::touch::TouchHandler;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::protocol::wl_touch::WlTouch;
use wayland_client::{Connection, QueueHandle};

use crate::backend::wayland::overlay::state::OverlayState;
use crate::types::{MouseButton, OverlayEvent};

impl TouchHandler for OverlayState {
    /// 【触摸屏】【按下】第一根手指按下时更新画布坐标并派发左键按下，其他手指忽略
    fn down(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        touch: &WlTouch,
        serial: u32,
        time: u32,
        surface: WlSurface,
        id: i32,
        position: (f64, f64),
    ) {
        if self.touch.as_ref() != Some(touch) || self.touch_active {
            return;
        }
        self.touch_active = true;
        self.touch_id = id;
        self.touch_position = position;
        self.touch_surface = Some(surface.clone());
        self.touch_pointer(&surface, position, PointerEventKind::Motion { time });
        self.touch_pointer(
            &surface,
            position,
            PointerEventKind::Press {
                time,
                button: 0x110,
                serial,
            },
        );
    }

    /// 【触摸屏】【移动】同一触点移动时继续派发指针移动，拖动因此与鼠标一致
    fn motion(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        touch: &WlTouch,
        time: u32,
        id: i32,
        position: (f64, f64),
    ) {
        if self.touch.as_ref() != Some(touch) || !self.touch_active || self.touch_id != id {
            return;
        }
        self.touch_position = position;
        if let Some(surface) = self.touch_surface.clone() {
            self.touch_pointer(&surface, position, PointerEventKind::Motion { time });
        }
    }

    /// 【触摸屏】【抬起】抬起时派发左键释放并结束本触点
    fn up(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        touch: &WlTouch,
        serial: u32,
        time: u32,
        id: i32,
    ) {
        if self.touch.as_ref() != Some(touch) || !self.touch_active || self.touch_id != id {
            return;
        }
        self.touch_active = false;
        self.touch_id = -1;
        if let Some(surface) = self.touch_surface.take() {
            let position = self.touch_position;
            self.touch_pointer(
                &surface,
                position,
                PointerEventKind::Release {
                    time,
                    button: 0x110,
                    serial,
                },
            );
        }
    }

    /// 【触摸屏】【取消】合成器取消手势时释放按下状态，不携带序列号以免授权无效
    fn cancel(&mut self, _: &Connection, _: &QueueHandle<Self>, touch: &WlTouch) {
        if self.touch.as_ref() == Some(touch) {
            self.cancel_touch();
        }
    }

    fn shape(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlTouch,
        _: i32,
        _: f64,
        _: f64,
    ) {
    }

    fn orientation(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlTouch, _: i32, _: f64) {}
}

impl OverlayState {
    /// 【触摸屏】【手势清理】无参数，仅为画布上的活动手势清除按下状态，无返回值
    pub(super) fn cancel_touch(&mut self) {
        self.touch_active = false;
        self.touch_id = -1;
        if let Some(surface) = self.touch_surface.take()
            && self.surfaces.values().any(|item| item.surface == surface)
        {
            self.events.push_back(OverlayEvent::PointerButton {
                button: MouseButton::Left,
                pressed: false,
                serial: None,
                timestamp: None,
            });
        }
    }

    /// 【触摸屏】【指针转换】把触点事件还原为与 wl_pointer 相同的坐标、菜单抓取和授权流程
    fn touch_pointer(&mut self, surface: &WlSurface, position: (f64, f64), kind: PointerEventKind) {
        let seat = self.touch_seat.clone();
        let event = PointerEvent {
            surface: surface.clone(),
            position,
            kind: kind.clone(),
        };
        if self
            .popup
            .as_ref()
            .is_some_and(|popup| popup.popup.wl_surface() == surface)
            && let PointerEventKind::Press {
                serial,
                button: 0x110..=0x112,
                ..
            }
            | PointerEventKind::Release {
                serial,
                button: 0x110..=0x112,
                ..
            } = kind
            && let Some(core) = &self.clipboard
            && let Some(seat) = seat.clone()
        {
            core.borrow_mut().input(seat, serial, false);
        }
        if self.popup_pointer(&event) {
            return;
        }
        let monitor_idx = self
            .surfaces
            .iter()
            .find(|(_, sd)| sd.surface == *surface)
            .map(|(id, _)| *id);
        let panel = monitor_idx.and_then(|index| self.surfaces.get(&index));
        let position = panel.map_or(position, |surface| surface.canvas_point(position));
        let scroll_window = panel.is_some_and(|surface| surface.canvas_rect.is_some());
        match kind {
            PointerEventKind::Motion { .. } => {
                if let Some(idx) = monitor_idx {
                    self.events.push_back(OverlayEvent::PointerMove {
                        monitor_idx: idx,
                        x: position.0,
                        y: position.1,
                        history: Vec::new(),
                    });
                }
            }
            PointerEventKind::Press { button, time, .. }
            | PointerEventKind::Release { button, time, .. } => {
                let (pressed, event_serial) = match kind {
                    PointerEventKind::Press { serial, .. } => (true, serial),
                    PointerEventKind::Release { serial, .. } => (false, serial),
                    _ => unreachable!(),
                };
                if scroll_window && let Some(index) = monitor_idx {
                    self.events.push_back(OverlayEvent::PointerMove {
                        monitor_idx: index,
                        x: position.0,
                        y: position.1,
                        history: Vec::new(),
                    });
                }
                let button = match button {
                    0x110 => MouseButton::Left,
                    _ => return,
                };
                if let Some(seat) = seat {
                    if pressed {
                        self.popup_grabs.push_back((event_serial, seat.clone()));
                    }
                    self.primary_selection.button(seat.clone(), event_serial);
                    if let Some(core) = &self.clipboard {
                        core.borrow_mut().input(seat, event_serial, false);
                    }
                }
                self.events.push_back(OverlayEvent::PointerButton {
                    button,
                    pressed,
                    serial: pressed.then_some(event_serial),
                    timestamp: Some(time),
                });
            }
            _ => {}
        }
    }
}
