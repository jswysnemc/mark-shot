//! 【贴图】【输入职责】左键拖动或选择文字，右键只打开菜单，滚轮只改变显示比例

use super::runtime::Pin;
use crate::{
    features::pinned_image::menu::PinAction,
    keys::{Key, Mods},
};
use smithay_client_toolkit::seat::{
    Capability, SeatHandler, SeatState,
    keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers, RepeatInfo},
    pointer::{PointerData, PointerEvent, PointerEventKind, PointerHandler},
    touch::TouchHandler,
};
use wayland_client::{
    Connection, Proxy, QueueHandle,
    protocol::{wl_keyboard, wl_pointer, wl_seat, wl_surface, wl_touch::WlTouch},
};
const LEFT: u32 = 0x110;
const RIGHT: u32 = 0x111;

impl Pin {
    /// 【贴图】【快捷键】转换 event 为菜单导航或贴图快捷键；不把菜单 Escape 传给主窗口
    fn key(&mut self, event: KeyEvent, qh: &QueueHandle<Self>) {
        let chord = crate::backend::wayland::keysym::chord(event.keysym, event.raw_code, self.mods);
        if chord.is_some_and(crate::theme::is_toggle) {
            if let Err(error) = crate::theme::toggle() {
                log::error!("【贴图】【主题切换】无法保存主题: {error}");
            } else {
                self.refresh_theme();
            }
            return;
        }
        let key = chord.map(|chord| chord.key);
        if self.menu_key(key, qh) {
            return;
        }
        match key {
            Some(Key::Escape) => self.exit = true,
            Some(Key::Char('c')) if self.mods.ctrl => {
                self.action(
                    if self.text_selection && self.text.has_selection() {
                        PinAction::CopySelectedText
                    } else {
                        PinAction::Copy
                    },
                    qh,
                );
            }
            Some(Key::Char('s')) if self.mods.ctrl => self.action(PinAction::SaveAs, qh),
            Some(Key::Char('v')) if self.mods.ctrl => {
                let result = crate::utils::spawn_self(&["--pin-clipboard"], &[]);
                self.report(result);
            }
            _ => {}
        }
    }
}

impl Pin {
    /// 【贴图】【主题刷新】无参数，刷新主窗口和存活菜单，保留图像、菜单身份与译文选择，无返回值
    pub(super) fn refresh_theme(&mut self) {
        self.dirty = true;
        if self.popup.is_some() {
            let result = self.draw_menu();
            self.report(result);
        }
    }
}

impl Pin {
    /// 【贴图】【统一指针】处理鼠标或触摸合成事件，from_touch 保留触摸手势并跳过指针光标协议
    fn pointer_event(
        &mut self,
        qh: &QueueHandle<Self>,
        seat: Option<&wl_seat::WlSeat>,
        event: &PointerEvent,
        from_touch: bool,
    ) {
        if let PointerEventKind::Press { serial, .. } | PointerEventKind::Release { serial, .. } =
            event.kind
            && serial != 0
            && let Some(core) = &self.clipboard
            && let Some(seat) = seat
        {
            let mut core = core.borrow_mut();
            core.input(seat.clone(), serial, false);
            core.advance(None);
        }
        let position = event.position;
        if &event.surface == self.shell.surface() {
            self.last_position = position;
        }
        if self.menu_pointer(event, qh) {
            return;
        }
        if &event.surface != self.shell.surface() {
            return;
        }
        match event.kind {
            PointerEventKind::Enter { serial } => {
                self.serial = serial;
                // 1. 【贴图】【系统移动结束】合成器交还普通窗口指针后清除移动状态，原生缩放仍等待最终尺寸配置
                if !from_touch
                    && matches!(self.shell, super::runtime::Shell::Window(_))
                    && self
                        .drag
                        .is_some_and(|drag| matches!(drag.kind, super::gesture::Kind::Move))
                {
                    self.finish_gesture(qh);
                }
                if !from_touch {
                    self.cursor(position);
                }
            }
            PointerEventKind::Press {
                button: RIGHT,
                serial,
                ..
            } => {
                let result = self.open_menu(qh, position, serial);
                self.report(result);
            }
            PointerEventKind::Press {
                button: LEFT,
                serial,
                ..
            } => {
                self.begin_gesture(position, serial);
            }
            PointerEventKind::Motion { .. } => self.continue_gesture(position, qh),
            PointerEventKind::Release { button: LEFT, .. } => {
                self.finish_gesture(qh);
                if !from_touch {
                    self.cursor(position);
                }
            }
            PointerEventKind::Axis { vertical, .. } if self.popup.is_none() && !from_touch => {
                let old_size = self.size;
                let point = self.local_point(position);
                let factor = 1.08_f32.powf(-vertical.absolute as f32 / 15.0);
                if self.image.scale(self.image.zoom * factor) {
                    self.position.0 += (point.0
                        * (1.0 - self.image.size().0 as f64 / old_size.0 as f64))
                        .round() as i32;
                    self.position.1 += (point.1
                        * (1.0 - self.image.size().1 as f64 / old_size.1 as f64))
                        .round() as i32;
                    // 1. 【贴图】【滚轮锚点】已有移动从新大小继续，避免下一次指针事件恢复旧倍率
                    if let Some(drag) = &mut self.drag {
                        drag.start = crate::features::pinned_image::placement::Geometry::new(
                            self.position,
                            self.image.size(),
                        );
                        drag.pointer = drag.global(position);
                    }
                    self.resize(false, qh);
                    self.feedback.zoom(self.image.zoom);
                }
            }
            _ => {}
        }
    }
}

impl PointerHandler for Pin {
    /// 【贴图】【指针事件】按 events 顺序区分主表面和菜单表面；右键不能选择菜单动作
    fn pointer_frame(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        pointer: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        let Some(data) = Proxy::data::<PointerData<()>>(pointer) else {
            return;
        };
        let seat = data.seat().clone();
        for event in events {
            self.pointer_event(qh, Some(&seat), event, false);
        }
    }
}

impl TouchHandler for Pin {
    /// 【贴图】【触摸按下】首指映射为左键按下，第二指忽略
    fn down(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        _: &WlTouch,
        serial: u32,
        time: u32,
        surface: wl_surface::WlSurface,
        id: i32,
        position: (f64, f64),
    ) {
        if self.touch_active {
            // 【贴图】【双指菜单】第一指未移动时第二指按下把当前触摸转换为右键菜单，触摸屏也可使用贴图菜单
            if !self.touch_moved
                && !self.touch_consumed
                && self.popup.is_none()
                && let Some(surface) = self.touch_surface.clone()
            {
                self.touch_consumed = true;
                let position = self.touch_position;
                let seat = self.touch_seat.clone();
                let release = PointerEvent {
                    surface,
                    position,
                    kind: PointerEventKind::Release {
                        time,
                        button: LEFT,
                        serial: 0,
                    },
                };
                self.pointer_event(qh, seat.as_ref(), &release, true);
                if let Err(error) = self.open_menu(qh, position, serial) {
                    log::error!("【贴图】【触摸菜单】无法打开菜单: {error}");
                }
            }
            return;
        }
        self.touch_active = true;
        self.touch_id = id;
        self.touch_position = position;
        self.touch_origin = position;
        self.touch_press_serial = serial;
        self.touch_moved = false;
        self.touch_consumed = false;
        self.touch_surface = Some(surface.clone());
        let seat = self.touch_seat.clone();
        let press = PointerEvent {
            surface,
            position,
            kind: PointerEventKind::Press {
                time,
                button: LEFT,
                serial,
            },
        };
        self.pointer_event(qh, seat.as_ref(), &press, true);
    }

    /// 【贴图】【触摸移动】同一触点移动时继续拖动、缩放或选字
    fn motion(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        _: &WlTouch,
        time: u32,
        id: i32,
        position: (f64, f64),
    ) {
        if !self.touch_active || self.touch_id != id || self.touch_consumed {
            return;
        }
        self.touch_position = position;
        let dx = position.0 - self.touch_origin.0;
        let dy = position.1 - self.touch_origin.1;
        if dx * dx + dy * dy > 144.0 {
            self.touch_moved = true;
        }
        if let Some(surface) = self.touch_surface.clone() {
            let seat = self.touch_seat.clone();
            let event = PointerEvent {
                surface,
                position,
                kind: PointerEventKind::Motion { time },
            };
            self.pointer_event(qh, seat.as_ref(), &event, true);
        }
    }

    /// 【贴图】【触摸抬起】释放左键并完成手势
    fn up(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        _: &WlTouch,
        serial: u32,
        time: u32,
        id: i32,
    ) {
        if !self.touch_active || self.touch_id != id {
            return;
        }
        self.touch_id = -1;
        if !self.touch_consumed
            && let Some(surface) = self.touch_surface.take()
        {
            let position = self.touch_position;
            let seat = self.touch_seat.clone();
            let event = PointerEvent {
                surface,
                position,
                kind: PointerEventKind::Release {
                    time,
                    button: LEFT,
                    serial,
                },
            };
            self.pointer_event(qh, seat.as_ref(), &event, true);
        } else {
            self.touch_surface = None;
        }
        self.touch_active = false;
        self.touch_consumed = false;
    }

    /// 【贴图】【触摸取消】取消手势并结束当前抓取状态
    fn cancel(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &WlTouch) {
        if !self.touch_active {
            return;
        }
        self.touch_id = -1;
        if !self.touch_consumed
            && let Some(surface) = self.touch_surface.take()
        {
            let position = self.touch_position;
            let seat = self.touch_seat.clone();
            let event = PointerEvent {
                surface,
                position,
                kind: PointerEventKind::Release {
                    time: 0,
                    button: LEFT,
                    serial: 0,
                },
            };
            self.pointer_event(qh, seat.as_ref(), &event, true);
        } else {
            self.touch_surface = None;
        }
        self.touch_active = false;
        self.touch_consumed = false;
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

impl KeyboardHandler for Pin {
    /// 【贴图】【按键按下】将 event 交给上下文快捷键处理
    fn press_key(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        keyboard: &wl_keyboard::WlKeyboard,
        serial: u32,
        event: KeyEvent,
    ) {
        if let Some(core) = &self.clipboard
            && let Some(data) = wayland_client::Proxy::data::<
                smithay_client_toolkit::seat::keyboard::KeyboardData<Self, ()>,
            >(keyboard)
        {
            let mut core = core.borrow_mut();
            core.input(data.seat().clone(), serial, true);
            core.advance(Some(serial));
        }
        self.key(event, qh);
    }
    /// 【贴图】【重复按键】贴图动作不重复执行，菜单导航等待下一次按下
    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
    /// 【贴图】【修饰键同步】保存 modifiers 供复制、保存和粘贴判断
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        modifiers: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.mods = crate::backend::wayland::keysym::mods(&modifiers);
    }
    /// 【贴图】【键盘进入】进入表面不修改选区或图像
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        keyboard: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        if let Some(core) = &self.clipboard
            && let Some(data) = wayland_client::Proxy::data::<
                smithay_client_toolkit::seat::keyboard::KeyboardData<Self, ()>,
            >(keyboard)
        {
            core.borrow_mut().focus(data.seat().clone(), true);
        }
    }
    /// 【贴图】【键盘离开】清除修饰键及未完成拖动，保持已经选择的文字
    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        keyboard: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
    ) {
        if let Some(core) = &self.clipboard
            && let Some(data) = wayland_client::Proxy::data::<
                smithay_client_toolkit::seat::keyboard::KeyboardData<Self, ()>,
            >(keyboard)
        {
            core.borrow_mut().focus(data.seat().clone(), false);
        }
        self.mods = Mods::default();
        self.selecting = false;
    }
    /// 【贴图】【按键释放】释放键不重复触发窗口动作
    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
    /// 【贴图】【重复设置】当前贴图不使用定时按键重复
    fn update_repeat_info(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: RepeatInfo,
    ) {
    }
}

impl SeatHandler for Pin {
    /// 【贴图】【座席状态】返回当前输入座席状态
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    /// 【贴图】【输入绑定】为 seat 的 capability 创建设备，不重复绑定同类设备
    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if let Some(core) = &self.clipboard {
            core.borrow_mut().seat(&seat, qh);
        }
        match capability {
            Capability::Pointer if self.pointer.is_none() => {
                if let Ok(pointer) = self.seats.get_pointer(qh, &seat) {
                    self.cursor = self
                        .cursor_shapes
                        .as_ref()
                        .map(|manager| manager.get_shape_device(&pointer, qh));
                    self.pointer = Some(pointer);
                    self.pointer_seat = Some(seat);
                }
            }
            Capability::Keyboard if self.keyboard.is_none() => {
                self.keyboard = self.seats.get_keyboard(qh, &seat, None).ok();
            }
            Capability::Touch if self.touch.is_none() => {
                if let Ok(touch) = self.seats.get_touch(qh, &seat) {
                    self.touch = Some(touch);
                    self.touch_seat = Some(seat);
                }
            }
            _ => {}
        }
    }
    /// 【贴图】【座席新增】等待能力通知后绑定设备
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    /// 【贴图】【能力移除】释放 seat 对应设备，并清理未完成拖动
    fn remove_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        use wayland_client::Proxy;
        match capability {
            Capability::Pointer if self.pointer_seat.as_ref() == Some(&seat) => {
                if let Some(cursor) = self.cursor.take() {
                    cursor.destroy();
                }
                if let Some(pointer) = self.pointer.take()
                    && pointer.version() >= 3
                {
                    pointer.release();
                }
                self.pointer_seat = None;
                self.finish_gesture(qh);
            }
            Capability::Keyboard => {
                if let Some(keyboard) = self.keyboard.take()
                    && keyboard.version() >= 3
                {
                    keyboard.release();
                }
                self.mods = Mods::default();
            }
            Capability::Touch if self.touch_seat.as_ref() == Some(&seat) => {
                if let Some(touch) = self.touch.take()
                    && touch.version() >= 3
                {
                    touch.release();
                }
                self.touch_seat = None;
                self.touch_active = false;
                self.touch_id = -1;
                self.touch_surface = None;
                self.finish_gesture(qh);
            }
            _ => {}
        }
    }
    /// 【贴图】【座席移除】释放 seat 的指针、键盘与触摸
    fn remove_seat(&mut self, conn: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        self.remove_capability(conn, qh, seat.clone(), Capability::Pointer);
        self.remove_capability(conn, qh, seat.clone(), Capability::Touch);
        self.remove_capability(conn, qh, seat, Capability::Keyboard);
    }
}
