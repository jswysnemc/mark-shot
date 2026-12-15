use super::super::{Action, status::Registration};
use super::{Bindings, Reporter};
use crate::keys::{Chord, Key};
use std::ffi::c_void;
use tokio::sync::watch;

#[cfg(test)]
mod tests;

const ACTIONS: [Action; 5] = [
    Action::Capture,
    Action::CaptureWindow,
    Action::RecordSelect,
    Action::StopRecording,
    Action::Pin,
];
const CONFLICT: i32 = -9878;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Binding {
    symbol: u16,
    ctrl: bool,
    shift: bool,
    alt: bool,
    logo: bool,
    result: i32,
}

unsafe extern "C" {
    fn ms_hotkeys_install(context: *const c_void, keys: *mut Binding, count: usize) -> i32;
    fn ms_hotkeys_remove();
}

impl From<Chord> for Binding {
    fn from(chord: Chord) -> Self {
        let symbol = match chord.key {
            Key::Char(value) => value as u16,
            Key::Escape => 0x1b,
            Key::Enter => 0x0d,
            Key::Space => 0x20,
            Key::Tab => 0x09,
            Key::Backspace => 0x7f,
            Key::Delete => 0xf728,
            Key::Insert => 0xf727,
            Key::PrintScreen => 0xf72e,
            Key::Home => 0xf729,
            Key::End => 0xf72b,
            Key::PageUp => 0xf72c,
            Key::PageDown => 0xf72d,
            Key::Left => 0xf702,
            Key::Right => 0xf703,
            Key::Up => 0xf700,
            Key::Down => 0xf701,
            Key::F(n) => 0xf704 + u16::from(n) - 1,
        };
        let mods = chord.mods;
        Self {
            symbol,
            ctrl: mods.ctrl,
            shift: mods.shift,
            alt: mods.alt,
            logo: mods.logo,
            result: 0,
        }
    }
}

fn register(bindings: &Bindings, install: impl FnOnce(&mut [Binding]) -> i32) -> Registration {
    let bindings = [
        &bindings.capture,
        &bindings.active_window,
        &bindings.record,
        &bindings.stop,
        &bindings.pin,
    ];
    let mut keys = [Binding::default(); ACTIONS.len()];
    let mut failures = Vec::new();
    let mut labels = [const { String::new() }; ACTIONS.len()];
    for ((key, label), text) in keys.iter_mut().zip(&mut labels).zip(bindings) {
        if !text.trim().is_empty() {
            match crate::keys::parse(text) {
                Ok(chord) => {
                    *key = chord.into();
                    *label = crate::keys::physical_label(chord);
                }
                Err(error) => failures.push(format!("{text} ({error})")),
            }
        }
    }
    if keys.iter().any(|key| key.symbol != 0) {
        let status = install(&mut keys);
        if status != 0 {
            return Registration::Failed(format!("InstallEventHandler ({status})"));
        }
    }
    let mut conflicts = Vec::new();
    let mut registered = Vec::new();
    for (key, label) in keys.iter().zip(labels) {
        if key.symbol == 0 {
            continue;
        }
        match key.result {
            0 => registered.push(label),
            CONFLICT => conflicts.push(label),
            code => failures.push(format!("{label} (OSStatus {code})")),
        }
    }
    if !conflicts.is_empty() {
        Registration::Conflict(conflicts.join(" / "))
    } else if !failures.is_empty() {
        Registration::Failed(failures.join(" / "))
    } else if registered.is_empty() {
        Registration::Disabled
    } else {
        Registration::Registered(registered.join(" / "))
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ms_hotkey_pressed(context: *const c_void, index: u32) {
    if let Some(action) = ACTIONS.get(index as usize) {
        unsafe { &*context.cast::<Reporter>() }.action(*action);
    }
}

struct Hotkeys(Box<Reporter>);

impl Drop for Hotkeys {
    fn drop(&mut self) {
        unsafe { ms_hotkeys_remove() }
    }
}

pub(super) async fn run(
    bindings: Bindings,
    reporter: Reporter,
    mut cancelled: watch::Receiver<bool>,
) {
    let registration = Hotkeys(Box::new(reporter));
    let status = register(&bindings, |keys| unsafe {
        ms_hotkeys_install(
            std::ptr::from_ref(&*registration.0).cast(),
            keys.as_mut_ptr(),
            keys.len(),
        )
    });
    registration.0.status(status);
    let _ = cancelled.changed().await;
}
