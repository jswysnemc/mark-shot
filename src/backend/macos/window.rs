mod menus;

use super::{
    appkit::{
        Rect, Role, Window,
        events::{self, Event, Kind},
        popup::Popup,
    },
    display,
};
use crate::{
    AppResult,
    backend::{
        capture_visibility, task_wake,
        window::{WindowAction, WindowContent, WindowCursor, WindowEdge, WindowEvent, WindowSpec},
    },
    keys::{Chord, Key},
    theme::config_watch,
    types::{
        CursorIcon,
        image_window::Action,
        text_input::{ChangeCause, Edit, Focus, Snapshot},
    },
};
pub use task_wake::Wake as WindowWake;
use tiny_skia::Pixmap;

struct Surface {
    id: u64,
    menus: Vec<Popup>,
    window: Window,
    content: Box<dyn WindowContent>,
    canvas: Option<Pixmap>,
    focus: Option<Focus>,
    text: Option<Snapshot>,
    dirty: bool,
    close: bool,
    mapped: bool,
    pin: bool,
}

fn focus() -> Focus {
    Focus {
        id: crate::features::text::input_method::focus::identity(),
        monitor_idx: 0,
    }
}

impl Surface {
    fn new(
        id: u64,
        spec: WindowSpec,
        mut content: Box<dyn WindowContent>,
        parent: Option<&Window>,
        wake: &task_wake::Source,
    ) -> AppResult<Self> {
        content.stacking_supported(true);
        let frame = if let Some(origin) = content.initial_position() {
            Rect::new(origin, spec.size)
        } else if let Some(parent) = parent {
            parent.frame().center(spec.size)
        } else {
            let outputs = display::outputs()?;
            let screen = &outputs[display::active(&outputs).unwrap_or_default()];
            Rect::output(screen)?.center(spec.size)
        };
        let window = Window::new(&spec.title, Role::Window, frame, spec.minimum, parent)?;
        let bounds = window.frame();
        content.event(WindowEvent::Resize {
            size: (bounds.w, bounds.h),
        });
        content.connected(wake.wake());
        Ok(Self {
            id,
            window,
            content,
            canvas: None,
            focus: None,
            text: None,
            menus: Vec::new(),
            dirty: true,
            close: false,
            mapped: false,
            pin: spec.app_id == "mark-shot-pin",
        })
    }

    fn sync_text(&mut self, cause: ChangeCause) {
        let target = self
            .content
            .text_input_target()
            .filter(|_| self.menus.is_empty());
        if let (Some(focus), Some(target)) = (self.focus, target) {
            if let Some(snapshot) =
                self.content
                    .text_input_snapshot(focus, target, self.text.as_ref(), cause)
            {
                self.window.input(Some(&snapshot));
                self.text = Some(snapshot);
            }
        } else {
            self.clear_text();
        }
    }

    fn clear_text(&mut self) {
        if self.text.take().is_some() {
            self.window.input(None);
            self.dirty |= self.content.suspend_text_input();
        }
    }

    fn lose_focus(&mut self) {
        self.focus = None;
        self.clear_text();
    }

    fn paint(&mut self) -> AppResult {
        if !self.dirty {
            return Ok(());
        }
        let mut bounds = self.window.frame();
        if let Some((dx, dy)) = self
            .content
            .take_position_offset()
            .filter(|(x, y)| x.is_finite() && y.is_finite())
        {
            bounds.x = bounds.x.saturating_add(dx.round() as i32);
            bounds.y = bounds.y.saturating_add(dy.round() as i32);
        }
        if let Some(size) = self.content.preferred_size() {
            (bounds.w, bounds.h) = size;
        }
        self.window.set_frame(bounds);
        let size = self.window.pixel_size();
        if self
            .canvas
            .as_ref()
            .is_none_or(|canvas| (canvas.width(), canvas.height()) != size)
        {
            if u64::from(size.0) * u64::from(size.1) > 64 * 1024 * 1024 {
                return Err("macOS window exceeds the pixel limit".into());
            }
            self.canvas =
                Some(Pixmap::new(size.0, size.1).ok_or("cannot allocate macOS content frame")?);
        }
        let canvas = self.canvas.as_mut().unwrap();
        let scale = self.window.scale();
        canvas.fill(tiny_skia::Color::TRANSPARENT);
        self.content.draw(canvas, scale);
        if self.content.rounded_corners() {
            crate::ui::window_frame::clip_rounded_surface(canvas, scale);
        }
        self.window.level(
            self.content.always_on_top(),
            self.content.above_pinned_windows(),
        );
        self.window.stage(canvas.data(), size, None)?;
        self.window.flush(!self.mapped);
        self.dirty = false;
        if !self.mapped {
            self.mapped = true;
            self.content.mapped();
        }
        Ok(())
    }

    fn apply(&mut self, action: WindowAction) {
        match action {
            WindowAction::Close => self.close = true,
            WindowAction::Redraw => self.dirty = true,
            WindowAction::Move => self.window.action(Action::Move, false),
            WindowAction::Resize => self
                .window
                .action(Action::Resize(WindowEdge::BottomRight), self.pin),
            WindowAction::ResizeEdge(edge) => self.window.action(Action::Resize(edge), self.pin),
            WindowAction::None => (),
        }
    }

    fn send(&mut self, event: WindowEvent) {
        let action = match event {
            WindowEvent::Wheel(input) => self.content.scroll(input),
            event => self.content.event(event),
        };
        self.apply(action);
    }

    fn pin_edge(&self, point: (f64, f64)) -> Option<(WindowEdge, CursorIcon)> {
        use crate::features::pinned_image::resize::Edge;
        if !self.pin {
            return None;
        }
        let frame = self.window.frame();
        Some(match Edge::at((frame.w, frame.h), point, 5.0)? {
            Edge::Left => (WindowEdge::Left, CursorIcon::EwResize),
            Edge::Right => (WindowEdge::Right, CursorIcon::EwResize),
            Edge::Top => (WindowEdge::Top, CursorIcon::NsResize),
            Edge::Bottom => (WindowEdge::Bottom, CursorIcon::NsResize),
            Edge::TopLeft => (WindowEdge::TopLeft, CursorIcon::NwseResize),
            Edge::BottomRight => (WindowEdge::BottomRight, CursorIcon::NwseResize),
            Edge::TopRight => (WindowEdge::TopRight, CursorIcon::NeswResize),
            Edge::BottomLeft => (WindowEdge::BottomLeft, CursorIcon::NeswResize),
        })
    }

    fn event(&mut self, event: Event) -> AppResult {
        if event.window == self.window.id
            && self.content.recording_global_shortcut()
            && let Kind::Input(input @ WindowEvent::Key(_)) = event.kind
        {
            self.send(input);
            return Ok(());
        }
        let event = event.normalized();
        if event.window == self.window.id
            && let Kind::Input(WindowEvent::Key(input)) = &event.kind
            && let Some(key) = input.key
            && crate::theme::is_toggle(Chord {
                key,
                mods: input.mods,
            })
        {
            crate::theme::toggle()?;
            self.dirty = true;
            return Ok(());
        }
        if event.window != self.window.id {
            if let Kind::Input(input) = event.kind
                && let Some(index) = self
                    .menus
                    .iter()
                    .position(|menu| menu.window.id == event.window)
            {
                self.menu_event(index, input);
            }
            return Ok(());
        }
        let input = match event.kind {
            Kind::Resize => {
                let frame = self.window.frame();
                self.dirty = true;
                WindowEvent::Resize {
                    size: (frame.w, frame.h),
                }
            }
            Kind::Text(target, batch)
                if self
                    .text
                    .as_ref()
                    .is_some_and(|text| text.target_id == target) =>
            {
                let edit = Edit::from_batch(batch).ok_or("invalid IME replacement range")?;
                self.send(WindowEvent::TextInput(edit));
                self.sync_text(ChangeCause::InputMethod);
                return Ok(());
            }
            Kind::Close => {
                self.close = self.content.close_requested();
                self.dirty = true;
                return Ok(());
            }
            Kind::Input(input) => input,
            _ => return Ok(()),
        };
        if !self.menus.is_empty() {
            match input {
                WindowEvent::PointerButton { pressed: true, .. } => {
                    self.finish_menu(0, None);
                    return Ok(());
                }
                WindowEvent::Focused(false) => self.finish_menu(0, None),
                WindowEvent::Key(_) => {
                    self.menu_event(self.menus.len() - 1, input);
                    return Ok(());
                }
                WindowEvent::PointerButton { pressed: false, .. } => (),
                _ if input.is_interaction() => return Ok(()),
                _ => (),
            }
        }
        if let WindowEvent::PointerButton {
            position,
            button: crate::backend::window::LEFT_BUTTON,
            pressed: true,
        } = input
            && let Some((edge, _)) = self.pin_edge(position)
        {
            self.apply(WindowAction::ResizeEdge(edge));
            return Ok(());
        }
        match &input {
            WindowEvent::Focused(true) => self.focus = Some(focus()),
            WindowEvent::Focused(false) => self.lose_focus(),
            WindowEvent::PointerMove { position } => {
                let cursor = match self.content.cursor(*position) {
                    WindowCursor::Default => CursorIcon::Default,
                    WindowCursor::Text => CursorIcon::Text,
                    WindowCursor::Pointer => CursorIcon::Pointer,
                    WindowCursor::Grab => CursorIcon::Grab,
                    WindowCursor::Grabbing => CursorIcon::Grabbing,
                    WindowCursor::Resize => CursorIcon::NwseResize,
                    WindowCursor::HorizontalResize => CursorIcon::EwResize,
                    WindowCursor::VerticalResize => CursorIcon::NsResize,
                };
                self.window
                    .cursor(self.pin_edge(*position).map_or(cursor, |(_, icon)| icon));
            }
            WindowEvent::Key(input) if input.mods.ctrl && input.key == Some(Key::Char('w')) => {
                self.close = self.content.close_requested();
                self.dirty = true;
                return Ok(());
            }
            _ => (),
        }
        self.send(input);
        Ok(())
    }
}

pub fn run(spec: WindowSpec, content: impl WindowContent + 'static) -> AppResult {
    let wake = task_wake::Source::new()?;
    let mut stack = vec![Surface::new(0, spec, Box::new(content), None, &wake)?];
    let theme = config_watch::Watch::current();
    let signal = wake.wake();
    let mut visibility = capture_visibility::Watch::new(move || signal.notify())?;
    let mut hidden = false;
    let mut check_visibility = true;
    loop {
        if check_visibility {
            check_visibility = false;
            if visibility.close_requested()? {
                return Ok(());
            }
            let requested = visibility.requested()?;
            if requested != hidden {
                for surface in &mut stack {
                    if requested {
                        if !surface.menus.is_empty() {
                            surface.finish_menu(0, None);
                        }
                        surface.lose_focus();
                        surface.window.hide();
                    }
                    surface.dirty = true;
                }
                hidden = requested;
            }
            visibility.applied()?;
        }
        if stack[0].close {
            return Ok(());
        }
        if stack.last().unwrap().close {
            let child = stack.pop().unwrap();
            let (id, accepted) = (child.id, child.content.dialog_accepted());
            drop(child);
            let parent = stack.last_mut().unwrap();
            parent.window.block(false);
            let action = parent.content.dialog_closed(id, accepted);
            parent.apply(action);
            continue;
        }
        if !hidden {
            for surface in &mut stack {
                surface.paint()?;
            }
            let active = stack.last_mut().unwrap();
            active.sync_menus()?;
            active.sync_text(ChangeCause::Other);
            if let Some(dialog) = active.content.take_dialog() {
                if !active.menus.is_empty() {
                    active.finish_menu(0, None);
                }
                active.lose_focus();
                active.window.block(true);
                let child = Surface::new(
                    dialog.id,
                    dialog.spec,
                    dialog.content,
                    Some(&active.window),
                    &wake,
                )?;
                stack.push(child);
                continue;
            }
        }
        let deadline = stack
            .iter()
            .filter_map(|surface| surface.content.next_deadline())
            .chain(visibility.deadline())
            .min();
        let event = events::next(deadline, theme.as_ref());
        match event.kind {
            Kind::Wake | Kind::Theme => {
                check_visibility = true;
                for surface in &mut stack {
                    surface.dirty |= matches!(event.kind, Kind::Theme);
                    surface.send(WindowEvent::Wake);
                }
            }
            _ if !hidden => stack.last_mut().unwrap().event(event)?,
            _ => (),
        }
    }
}
