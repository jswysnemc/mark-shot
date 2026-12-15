use super::{Overlay, OverlayEvent, Rect, Surface};
use crate::{
    AppResult,
    backend::{
        macos::appkit::events::{self, Event, Kind},
        window::{ScrollSource, WindowEvent},
    },
    keys::{Chord, Mods},
    types::{
        ScrollEvent,
        popup::PopupEvent,
        text_input::{Focus, Update},
    },
};
use std::time::{Duration, Instant};

fn locate(surfaces: &[Surface], origin: usize, (x, y): (f64, f64)) -> (usize, f64, f64) {
    let source = surfaces[origin].bounds;
    let global = (x + f64::from(source.x), y + f64::from(source.y));
    for (index, surface) in surfaces.iter().enumerate() {
        let Rect {
            x: left,
            y: top,
            w,
            h,
        } = surface.bounds;
        let local = (global.0 - f64::from(left), global.1 - f64::from(top));
        if local.0 >= 0.0 && local.0 < f64::from(w) && local.1 >= 0.0 && local.1 < f64::from(h) {
            return (index, local.0, local.1);
        }
    }
    (origin, x, y)
}

impl Overlay {
    fn motion(&mut self, index: usize, point: (f64, f64)) {
        let (monitor_idx, x, y) = if self.image.is_some() {
            (index, point.0, point.1)
        } else if let Some(panel) = self.scroll.rect
            && self.scroll.monitor == Some(index)
        {
            (
                index,
                point.0 + f64::from(panel.x()),
                point.1 + f64::from(panel.y()),
            )
        } else {
            locate(&self.surfaces, index, point)
        };
        self.active = monitor_idx;
        self.pending.push_back(OverlayEvent::PointerMove {
            monitor_idx,
            x,
            y,
            history: Vec::new(),
        });
    }

    fn modifiers(&mut self, mods: Mods) {
        self.pending.push_back(OverlayEvent::ModifiersChanged {
            ctrl: mods.ctrl || mods.logo,
            shift: mods.shift,
        });
    }

    fn focus(&mut self, monitor_idx: usize, focused: bool) {
        if focused {
            let focus = Focus {
                id: crate::features::text::input_method::focus::identity(),
                monitor_idx,
            };
            self.focus = Some(focus);
            self.pending.push_back(OverlayEvent::Focus { monitor_idx });
            self.pending.push_back(OverlayEvent::TextInputFocus(focus));
        } else {
            if let Some(focus) = self.focus.filter(|f| f.monitor_idx == monitor_idx) {
                self.focus = None;
                self.pending
                    .push_back(OverlayEvent::TextInputLeave { focus_id: focus.id });
            }
            self.pending
                .push_back(OverlayEvent::FocusLost { monitor_idx });
        }
    }

    fn handle_input(&mut self, index: usize, input: WindowEvent, time: u32) {
        if let Some(menu) = &self.popup {
            let id = menu.id;
            match input {
                WindowEvent::Key(_) => {
                    if let Some(event) = events::popup(input) {
                        self.pending.push_back(OverlayEvent::Popup { id, event });
                    }
                    return;
                }
                WindowEvent::PointerButton { pressed: true, .. } | WindowEvent::Focused(false) => {
                    self.popup = None;
                    self.pending.push_back(OverlayEvent::Popup {
                        id,
                        event: PopupEvent::Closed,
                    });
                    if !matches!(input, WindowEvent::Focused(false)) {
                        return;
                    }
                }
                WindowEvent::PointerButton { pressed: false, .. } => (),
                _ if input.is_interaction() => return,
                _ => (),
            }
        }
        match input {
            WindowEvent::PointerMove { position } => self.motion(index, position),
            WindowEvent::PointerButton {
                position,
                button,
                pressed,
            } => {
                if let Some(button) = events::button(button) {
                    self.motion(index, position);
                    self.pending.push_back(OverlayEvent::PointerButton {
                        button,
                        pressed,
                        serial: None,
                        timestamp: Some(time),
                    });
                }
            }
            WindowEvent::Wheel(input) => {
                self.motion(index, input.position);
                self.modifiers(input.mods);
                let scroll = if input.source == ScrollSource::Finger {
                    ScrollEvent::pixels(-input.delta.0, -input.delta.1)
                } else {
                    let mut event = ScrollEvent::wheel(input.angle.1.round() as i32);
                    event.horizontal.value120 = input.angle.0.round() as i32;
                    event
                };
                self.pending.push_back(OverlayEvent::Scroll(scroll));
            }
            WindowEvent::Focused(focused) => self.focus(index, focused),
            WindowEvent::Key(input) => {
                self.modifiers(input.mods);
                self.pending.push_back(OverlayEvent::Key {
                    chord: input.key.map(|key| Chord {
                        key,
                        mods: input.mods,
                    }),
                    text: (!input.text.is_empty()).then_some(input.text),
                });
            }
            _ => (),
        }
    }

    fn collect(&mut self, event: Event) {
        match event.kind {
            Kind::Wake => self.pending.push_back(OverlayEvent::Tick),
            Kind::Theme => self.pending.push_back(OverlayEvent::ThemeChanged),
            Kind::Input(input)
                if self
                    .popup
                    .as_ref()
                    .is_some_and(|menu| menu.window.id == event.window) =>
            {
                if let Some(event) = events::popup(input) {
                    self.pending.push_back(OverlayEvent::Popup {
                        id: self.popup.as_ref().unwrap().id,
                        event,
                    });
                }
            }
            kind => {
                let Some(index) = self.surfaces.iter().position(|surface| {
                    surface
                        .window
                        .as_ref()
                        .is_some_and(|window| window.id == event.window)
                }) else {
                    return;
                };
                match kind {
                    Kind::Close => self.pending.push_back(OverlayEvent::EscapePressed),
                    Kind::Modifiers(mods) => self.modifiers(mods),
                    Kind::Input(input) => self.handle_input(index, input, event.time),
                    Kind::Text(target_id, batch)
                        if self.target == Some(target_id)
                            && self.focus.is_some_and(|focus| focus.monitor_idx == index) =>
                    {
                        self.pending.push_back(OverlayEvent::TextInput(Update {
                            target_id,
                            serial: 0,
                            sync_allowed: true,
                            batch,
                        }));
                    }
                    Kind::Resize => {
                        if let Some(image) = &mut self.image {
                            let surface = &mut self.surfaces[index];
                            let window = surface.window.as_ref().unwrap();
                            let frame = window.frame();
                            image.size = (frame.w, frame.h);
                            surface.pixels = window.pixel_size();
                            self.pending
                                .push_back(OverlayEvent::CanvasResized { size: image.size });
                        }
                    }
                    _ => (),
                }
            }
        }
    }

    pub(super) fn wait(&mut self, timeout: Option<Duration>) -> AppResult<OverlayEvent> {
        let deadline = timeout.and_then(|duration| Instant::now().checked_add(duration));
        loop {
            if let Some(event) = self.pending.pop_front() {
                return Ok(crate::backend::pointer_coalescing::coalesce(
                    event,
                    &mut self.pending,
                ));
            }
            let event = events::next(deadline, self.theme.as_ref());
            self.collect(event.normalized());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captured_drag_tracks_the_screen_under_the_pointer() {
        let screens = [
            Surface {
                output: 0,
                bounds: Rect::new((0, 0), (1512, 982)),
                pixels: (3024, 1964),
                window: None,
            },
            Surface {
                output: 1,
                bounds: Rect::new((-1920, -160), (1920, 1080)),
                pixels: (1920, 1080),
                window: None,
            },
        ];
        assert_eq!(locate(&screens, 0, (-0.5, 15.0)), (1, 1919.5, 175.0));
        assert_eq!(locate(&screens, 1, (1920.0, 160.0)), (0, 0.0, 0.0));
        assert_eq!(locate(&screens, 0, (-9.0, 975.0)), (0, -9.0, 975.0));
    }
}
