//! 【全局快捷键】【X11注册】独立连接持有根窗口按键抓取，连接释放时自动注销

use super::super::{Action, Reporter};
use crate::{
    backend::x11::connection::Display,
    keys::{Chord, Key},
};
use std::os::fd::AsFd;
use x11rb::{
    connection::Connection,
    protocol::{Event, xproto::*},
};

/// 【全局快捷键】【符号映射】按key返回X11按键符号，无法跨布局表示的按键返回错误
fn keysym(key: Key) -> u32 {
    match key {
        Key::Char(character) => character as u32,
        Key::F(number) => 0xffbe + u32::from(number) - 1,
        Key::PrintScreen => 0xff61,
        Key::Escape => 0xff1b,
        Key::Enter => 0xff0d,
        Key::Space => 0x20,
        Key::Tab => 0xff09,
        Key::Backspace => 0xff08,
        Key::Delete => 0xffff,
        Key::Insert => 0xff63,
        Key::Home => 0xff50,
        Key::End => 0xff57,
        Key::PageUp => 0xff55,
        Key::PageDown => 0xff56,
        Key::Left => 0xff51,
        Key::Right => 0xff53,
        Key::Up => 0xff52,
        Key::Down => 0xff54,
    }
}

struct Grabbed {
    codes: Vec<u8>,
    modifiers: u16,
    ignored: u16,
}

impl Grabbed {
    /// 【全局快捷键】【按键判定】按 detail 和 state 比较键码与非锁定修饰位，防止同键不同修饰组合串扰
    fn matches(&self, detail: u8, state: u16) -> bool {
        self.codes.contains(&detail) && (state & !self.ignored) == self.modifiers
    }
}

/// 【全局快捷键】【按键抓取】按display和chord注册所有锁定修饰组合，返回绑定的键码和修饰描述；冲突不抢占已有绑定
fn bind(display: &Display, chord: Chord) -> crate::AppResult<Grabbed> {
    let setup = display.connection.setup();
    let count = setup.max_keycode - setup.min_keycode + 1;
    let mapping = display
        .connection
        .get_keyboard_mapping(setup.min_keycode, count)?
        .reply()?;
    let codes: Vec<_> = mapping
        .keysyms
        .chunks(usize::from(mapping.keysyms_per_keycode))
        .enumerate()
        .filter(|(_, symbols)| symbols.contains(&keysym(chord.key)))
        .map(|(index, _)| setup.min_keycode + index as u8)
        .collect();
    if codes.is_empty() {
        return Err("shortcut key is unavailable in this keyboard layout".into());
    }
    let mut modifiers = ModMask::default();
    for (enabled, mask) in [
        (chord.mods.ctrl, ModMask::CONTROL),
        (chord.mods.shift, ModMask::SHIFT),
        (chord.mods.alt, ModMask::M1),
        (chord.mods.logo, ModMask::M4),
    ] {
        if enabled {
            modifiers |= mask;
        }
    }
    let map = display.connection.get_modifier_mapping()?.reply()?;
    let mut ignored = u16::from(ModMask::LOCK);
    for (index, keycodes) in map
        .keycodes
        .chunks(usize::from(map.keycodes_per_modifier()))
        .enumerate()
    {
        if keycodes.iter().any(|code| {
            *code >= setup.min_keycode
                && mapping
                    .keysyms
                    .chunks(usize::from(mapping.keysyms_per_keycode))
                    .nth(usize::from(*code - setup.min_keycode))
                    .is_some_and(|symbols| symbols.contains(&0xff7f) || symbols.contains(&0xff14))
        }) {
            ignored |= 1 << index;
        }
    }
    for locks in 0u16..=255 {
        if locks & !ignored != 0 {
            continue;
        }
        for code in &codes {
            display
                .connection
                .grab_key(
                    false,
                    display.screen().root,
                    modifiers | ModMask::from(locks),
                    *code,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                )?
                .check()?;
        }
    }
    display.connection.flush()?;
    Ok(Grabbed {
        codes,
        modifiers: modifiers.bits(),
        ignored,
    })
}

/// 【全局快捷键】【附加绑定】尝试在 display 上解析并抓取可选快捷键 text，失败仅记错返回空值，不影响主截图热键
fn bind_optional(
    display: &Display,
    label: &str,
    text: &str,
) -> Option<(crate::keys::Chord, Grabbed)> {
    if text.trim().is_empty() {
        return None;
    }
    let chord = match crate::keys::parse(text) {
        Ok(chord) => chord,
        Err(error) => {
            log::error!("【X11快捷键】【{label}】快捷键 {text} 无效，保持其余热键生效: {error}");
            return None;
        }
    };
    match bind(display, chord) {
        Ok(grabbed) => Some((chord, grabbed)),
        Err(error) => {
            log::error!("【X11快捷键】【{label}】注册 {text} 失败，保持其余热键生效: {error}");
            None
        }
    }
}

/// 【全局快捷键】【原生等待】按 display 与 bindings 注册全局按键，通过 reporter 发送触发与状态，返回主热键协议错误
pub(super) async fn run(
    display: Display,
    bindings: &super::Bindings,
    reporter: &Reporter,
) -> Result<(), String> {
    let chord = crate::keys::parse(&bindings.capture)?;
    let mut main_grab = bind(&display, chord).map_err(|error| error.to_string())?;
    let mut record = bind_optional(&display, "录屏入口", &bindings.record);
    let mut stop = bind_optional(&display, "停止录制", &bindings.stop);
    let mut clipboard_pin = bind_optional(&display, "剪贴板贴图", &bindings.clipboard_pin);
    let descriptor = display
        .connection
        .as_fd()
        .try_clone_to_owned()
        .map_err(|error| error.to_string())?;
    // 1. 【全局快捷键】【描述符所有权】独立副本由AsyncFd持有，注册期间不会被外部关闭或替换
    let ready = unsafe { tokio::io::unix::AsyncFd::register(descriptor) }
        .map_err(|error| error.to_string())?;
    let mut status = bindings.capture.clone();
    for (active, text) in [
        (record.is_some(), bindings.record.as_str()),
        (stop.is_some(), bindings.stop.as_str()),
        (clipboard_pin.is_some(), bindings.clipboard_pin.as_str()),
    ] {
        if active {
            status.push_str(" / ");
            status.push_str(text);
        }
    }
    reporter.status(super::super::status::Registration::Registered(status));
    let mut last = std::time::Instant::now() - std::time::Duration::from_secs(1);
    loop {
        while let Some(event) = display
            .connection
            .poll_for_event()
            .map_err(|error| error.to_string())?
        {
            match event {
                Event::KeyPress(event) => {
                    let state = event.state.bits();
                    let action = if main_grab.matches(event.detail, state) {
                        Some(Action::Capture)
                    } else if record
                        .as_ref()
                        .is_some_and(|(_, grabbed)| grabbed.matches(event.detail, state))
                    {
                        Some(Action::RecordSelect)
                    } else if stop
                        .as_ref()
                        .is_some_and(|(_, grabbed)| grabbed.matches(event.detail, state))
                    {
                        Some(Action::StopRecording)
                    } else if clipboard_pin
                        .as_ref()
                        .is_some_and(|(_, grabbed)| grabbed.matches(event.detail, state))
                    {
                        Some(Action::Pin)
                    } else {
                        None
                    };
                    if let Some(action) = action
                        && last.elapsed() >= std::time::Duration::from_millis(400)
                    {
                        last = std::time::Instant::now();
                        reporter.action(action);
                    }
                }
                Event::MappingNotify(_) => {
                    display
                        .connection
                        .ungrab_key(0, display.screen().root, ModMask::ANY)
                        .map_err(|error| error.to_string())?;
                    main_grab = bind(&display, chord).map_err(|error| error.to_string())?;
                    record = record
                        .take()
                        .and_then(|(chord, _)| match bind(&display, chord) {
                            Ok(grabbed) => Some((chord, grabbed)),
                            Err(error) => {
                                log::error!(
                                    "【X11快捷键】【录屏入口】键盘映射变化后重绑失败: {error}"
                                );
                                None
                            }
                        });
                    stop = stop
                        .take()
                        .and_then(|(chord, _)| match bind(&display, chord) {
                            Ok(grabbed) => Some((chord, grabbed)),
                            Err(error) => {
                                log::error!(
                                    "【X11快捷键】【停止录制】键盘映射变化后重绑失败: {error}"
                                );
                                None
                            }
                        });
                    clipboard_pin =
                        clipboard_pin
                            .take()
                            .and_then(|(chord, _)| match bind(&display, chord) {
                                Ok(grabbed) => Some((chord, grabbed)),
                                Err(error) => {
                                    log::error!(
                                        "【X11快捷键】【剪贴板贴图】键盘映射变化后重绑失败: {error}"
                                    );
                                    None
                                }
                            });
                }
                _ => {}
            }
        }
        ready
            .readable()
            .await
            .map_err(|error| error.to_string())?
            .clear_ready();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【X11快捷键测试】【修饰匹配】同键码不同修饰组合互不串扰，忽略锁定修饰位
    #[test]
    fn grabbed_binding_distinguishes_modifiers_while_ignoring_locks() {
        let ctrl_r = Grabbed {
            codes: vec![27],
            modifiers: ModMask::CONTROL.bits(),
            ignored: ModMask::LOCK.bits() | ModMask::M2.bits(),
        };
        let ctrl_shift_r = Grabbed {
            codes: vec![27],
            modifiers: (ModMask::CONTROL | ModMask::SHIFT).bits(),
            ignored: ModMask::LOCK.bits() | ModMask::M2.bits(),
        };
        assert!(ctrl_r.matches(27, (ModMask::CONTROL | ModMask::M2).bits()));
        assert!(!ctrl_r.matches(27, (ModMask::CONTROL | ModMask::SHIFT).bits()));
        assert!(ctrl_shift_r.matches(
            27,
            (ModMask::CONTROL | ModMask::SHIFT | ModMask::LOCK).bits()
        ));
    }
}
