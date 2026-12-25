use crate::{
    backend::window::{KeyInput, ScrollInput, ScrollSource, WindowEvent},
    keys::{Chord, Key, Mods},
    theme::config_watch::Watch,
    types::{
        MouseButton,
        popup::PopupEvent,
        text_input::{Batch, Preedit},
    },
};
use std::{cell::RefCell, collections::VecDeque, time::Instant};

pub(crate) enum Kind {
    Input(WindowEvent),
    Text(u64, Batch),
    Modifiers(Mods),
    Resize,
    Close,
    Theme,
    Wake,
}

pub(crate) struct Event {
    pub window: u64,
    pub kind: Kind,
    pub time: u32,
}

thread_local! {
    static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
}

#[repr(C)]
#[derive(Default)]
struct Raw {
    window: u64,
    target: u64,
    kind: u32,
    code: u32,
    flags: u32,
    time: u32,
    start: u32,
    end: u32,
    before: u32,
    after: u32,
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
    bytes: *const u8,
    length: usize,
}

unsafe extern "C" {
    fn ms_ui_dispatch(seconds: f64) -> i32;
}

fn key(code: u32) -> Option<Key> {
    Some(match code {
        0x1b => Key::Escape,
        0x03 | 0x0d => Key::Enter,
        0x20 => Key::Space,
        0x09 | 0x19 => Key::Tab,
        0x7f | 0x08 => Key::Backspace,
        0xf728 => Key::Delete,
        0xf727 => Key::Insert,
        0xf72e => Key::PrintScreen,
        0xf729 => Key::Home,
        0xf72b => Key::End,
        0xf72c => Key::PageUp,
        0xf72d => Key::PageDown,
        0xf702 => Key::Left,
        0xf703 => Key::Right,
        0xf700 => Key::Up,
        0xf701 => Key::Down,
        0xf704..=0xf71b => Key::F((code - 0xf704 + 1) as u8),
        0xf700..=0xf8ff | 0..=0x1f => return None,
        _ => Key::Char(char::from_u32(code)?.to_ascii_lowercase()),
    })
}

impl Raw {
    fn decode(&self, text: String) -> Option<Kind> {
        let mods = Mods {
            shift: self.flags & (1 << 17) != 0,
            ctrl: self.flags & (1 << 18) != 0,
            alt: self.flags & (1 << 19) != 0,
            logo: self.flags & (1 << 20) != 0,
        };
        let pressed = self.flags & 1 != 0;
        let position = (self.x, self.y);
        let input = match self.kind {
            1 => WindowEvent::PointerMove { position },
            2 if self.code <= 2 => WindowEvent::PointerButton {
                position,
                button: 0x110 + self.code,
                pressed,
            },
            3 => WindowEvent::PointerLeave,
            4 => {
                let precise = self.code != 0;
                let unit = if precise { 1.0 } else { 10.0 };
                WindowEvent::Wheel(ScrollInput {
                    position,
                    delta: (-self.dx * unit, -self.dy * unit),
                    angle: if precise {
                        (0.0, 0.0)
                    } else {
                        (self.dx * 120.0, self.dy * 120.0)
                    },
                    source: if precise {
                        ScrollSource::Finger
                    } else {
                        ScrollSource::Wheel
                    },
                    mods,
                })
            }
            5 => {
                let key = match (key(self.code), mods.logo || mods.ctrl) {
                    (Some(Key::Char('，')), true) => Some(Key::Char(',')),
                    (key, _) => key,
                };
                let printable = pressed
                    && !mods.ctrl
                    && !mods.logo
                    && matches!(key, None | Some(Key::Char(_) | Key::Space))
                    && !text
                        .chars()
                        .any(|c| c.is_control() || ('\u{f700}'..='\u{f8ff}').contains(&c));
                let input = KeyInput {
                    key,
                    mods,
                    text: if printable { text } else { String::new() },
                };
                if pressed {
                    WindowEvent::Key(input)
                } else {
                    WindowEvent::KeyRelease(input)
                }
            }
            6 => return Some(Kind::Modifiers(mods)),
            7 => WindowEvent::Focused(self.code != 0),
            8 => return Some(Kind::Resize),
            9 => return Some(Kind::Close),
            10 => return Some(Kind::Theme),
            11 | 12 => {
                let mut batch = Batch {
                    delete_before: self.before,
                    delete_after: self.after,
                    ..Default::default()
                };
                if self.kind == 11 {
                    batch.preedit =
                        Preedit::from_protocol(text, self.start as i32, self.end as i32)?;
                } else {
                    batch.commit = text;
                }
                return Some(Kind::Text(self.target, batch));
            }
            _ => return None,
        };
        Some(Kind::Input(input))
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ms_ui_receive(raw: &Raw) {
    let text = if raw.length == 0 || raw.bytes.is_null() {
        String::new()
    } else {
        String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(raw.bytes, raw.length) })
            .into_owned()
    };
    if let Some(kind) = raw.decode(text) {
        EVENTS.with_borrow_mut(|events| {
            events.push_back(Event {
                window: raw.window,
                kind,
                time: raw.time,
            })
        });
    }
}

impl Event {
    pub fn normalized(mut self) -> Self {
        if let Kind::Input(WindowEvent::Key(input) | WindowEvent::KeyRelease(input)) =
            &mut self.kind
        {
            normalize(input);
        }
        self
    }
}

fn normalize(input: &mut KeyInput) {
    if input.mods.logo
        && !input.mods.ctrl
        && !input.key.is_some_and(|key| {
            crate::keys::map()
                .lookup(Chord {
                    key,
                    mods: input.mods,
                })
                .is_some()
        })
    {
        input.mods.logo = false;
        input.mods.ctrl = true;
    }
}

pub(crate) fn next(deadline: Option<Instant>, watch: Option<&Watch>) -> Event {
    loop {
        if let Some(event) = EVENTS.with_borrow_mut(VecDeque::pop_front) {
            if matches!(event.kind, Kind::Theme) && !crate::theme::refresh_system() {
                continue;
            }
            return event;
        }
        let seconds = deadline.map_or(-1.0, |at| {
            at.saturating_duration_since(Instant::now()).as_secs_f64()
        });
        if unsafe { ms_ui_dispatch(seconds) } == 1 {
            continue;
        }
        let mut kind = Kind::Wake;
        if let Some(watch) = watch {
            match watch.changed() {
                Ok(Some(saved)) => {
                    crate::theme::apply_saved(saved);
                    kind = Kind::Theme;
                }
                Ok(None) => (),
                Err(error) => log::error!("【macOS 窗口】【主题通知】{error}"),
            }
        }
        return Event {
            window: 0,
            kind,
            time: 0,
        };
    }
}

pub(crate) fn button(code: u32) -> Option<MouseButton> {
    match code {
        0x110 => Some(MouseButton::Left),
        0x111 => Some(MouseButton::Right),
        0x112 => Some(MouseButton::Middle),
        _ => None,
    }
}

pub(crate) fn popup(event: WindowEvent) -> Option<PopupEvent> {
    Some(match event {
        WindowEvent::PointerMove { position: (x, y) } => PopupEvent::Pointer { x, y },
        WindowEvent::PointerLeave => PopupEvent::Leave,
        WindowEvent::PointerButton {
            position: (x, y),
            button: code,
            pressed,
        } => PopupEvent::Button {
            x,
            y,
            button: button(code)?,
            pressed,
        },
        WindowEvent::Wheel(input) => PopupEvent::Scroll {
            delta: (-input.delta.0, -input.delta.1),
        },
        WindowEvent::Key(input) => PopupEvent::Key {
            chord: input.key.map(|key| Chord {
                key,
                mods: input.mods,
            }),
            text: (!input.text.is_empty()).then_some(input.text),
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_comma_resolves_settings_with_ime_punctuation() {
        for ch in [',', '，'] {
            let raw = Raw {
                kind: 5,
                code: ch as u32,
                flags: 1 | (1 << 20),
                ..Default::default()
            };
            unsafe { ms_ui_receive(&raw) };
            let event = next(Some(Instant::now()), None).normalized();
            let Kind::Input(WindowEvent::Key(input)) = event.kind else {
                panic!()
            };
            assert!(input.text.is_empty());
            assert_eq!(
                crate::keys::map().lookup(Chord {
                    key: input.key.unwrap(),
                    mods: input.mods,
                }),
                Some(crate::keys::Action::Settings)
            );
        }
    }

    #[test]
    fn unmodified_fullwidth_comma_stays_text() {
        let raw = Raw {
            kind: 5,
            code: '，' as u32,
            flags: 1,
            ..Default::default()
        };
        let Some(Kind::Input(WindowEvent::Key(input))) = raw.decode("，".into()) else {
            panic!()
        };
        assert_eq!(input.key, Some(Key::Char('，')));
        assert_eq!(input.text, "，");
    }

    #[test]
    fn shortcut_recorder_receives_physical_command() {
        let raw = Raw {
            kind: 5,
            code: 'w' as u32,
            flags: 1 | (1 << 20),
            ..Default::default()
        };
        unsafe { ms_ui_receive(&raw) };
        let event = next(Some(Instant::now()), None);
        let Kind::Input(WindowEvent::Key(input)) = event.kind else {
            panic!()
        };
        assert!(input.mods.logo && !input.mods.ctrl);
    }

    #[test]
    fn trackpad_is_not_discretized_as_a_wheel() {
        for (code, delta, angle) in [(1, -0.25, 0.0), (0, -2.5, 30.0)] {
            let raw = Raw {
                kind: 4,
                code,
                dy: 0.25,
                ..Default::default()
            };
            let Some(Kind::Input(WindowEvent::Wheel(input))) = raw.decode(String::new()) else {
                panic!()
            };
            assert_eq!((input.delta.1, input.angle.1), (delta, angle));
        }
    }

    #[test]
    fn preedit_preserves_unicode_boundaries_and_target() {
        let mut raw = Raw {
            kind: 11,
            target: 5,
            start: 3,
            end: 7,
            ..Default::default()
        };
        let Some(Kind::Text(5, batch)) = raw.decode("中🎨".into()) else {
            panic!()
        };
        assert_eq!(batch.preedit.cursor, Some((3, 7)));
        raw.end = 4;
        assert!(raw.decode("中🎨".into()).is_none());
    }
}
