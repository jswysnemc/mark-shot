//! 【全局快捷键】【Windows注册】RegisterHotKey冲突直接报告，退出前注销按键

use super::super::{Action, Reporter, native_thread};
use crate::keys::Key;
use windows_sys::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

#[path = "windows/print_screen.rs"]
mod print_screen;

#[cfg(test)]
#[path = "windows/tests.rs"]
mod tests;

/// 【全局快捷键】【虚拟按键】按key返回系统虚拟键，字符使用当前键盘布局转换
fn virtual_key(key: Key) -> Result<(u32, u32), String> {
    let mut layout = 0;
    let code = match key {
        Key::Char(character) => {
            if u32::from(character) > u32::from(u16::MAX) {
                return Err("key unavailable in current layout".into());
            }
            let code = unsafe { VkKeyScanW(character as u16) };
            if code == -1 {
                return Err("key unavailable in current layout".into());
            }
            for (bit, modifier) in [(1, MOD_SHIFT), (2, MOD_CONTROL), (4, MOD_ALT)] {
                if (code as u16 >> 8) & bit != 0 {
                    layout |= modifier;
                }
            }
            code as u16 & 0xff
        }
        Key::F(number) => VK_F1 + u16::from(number) - 1,
        Key::PrintScreen => VK_SNAPSHOT,
        Key::Escape => VK_ESCAPE,
        Key::Enter => VK_RETURN,
        Key::Space => VK_SPACE,
        Key::Tab => VK_TAB,
        Key::Backspace => VK_BACK,
        Key::Delete => VK_DELETE,
        Key::Insert => VK_INSERT,
        Key::Home => VK_HOME,
        Key::End => VK_END,
        Key::PageUp => VK_PRIOR,
        Key::PageDown => VK_NEXT,
        Key::Left => VK_LEFT,
        Key::Right => VK_RIGHT,
        Key::Up => VK_UP,
        Key::Down => VK_DOWN,
    };
    Ok((u32::from(code), layout))
}

/// 【全局快捷键】【按键参数】按 shortcut 返回解析结果、虚拟键与修饰位，无法注册时返回错误
fn binding(shortcut: &str) -> Result<(crate::keys::Chord, u32, u32), String> {
    let chord = crate::keys::parse(shortcut)?;
    let (key, layout) = virtual_key(chord.key)?;
    let mut modifiers = MOD_NOREPEAT | layout;
    for (enabled, mask) in [
        (chord.mods.ctrl, MOD_CONTROL),
        (chord.mods.alt, MOD_ALT),
        (chord.mods.shift, MOD_SHIFT),
        (chord.mods.logo, MOD_WIN),
    ] {
        if enabled {
            modifiers |= mask;
        }
    }
    Ok((chord, key, modifiers))
}

/// 【Windows快捷键】【附加解析】尝试解析可选快捷键 text，无效时仅记错返回空值，不影响主截图热键
fn parse_optional(label: &str, text: String) -> Option<(String, u32, u32)> {
    if text.trim().is_empty() {
        return None;
    }
    match binding(&text) {
        Ok((_, key, modifiers)) => Some((text, key, modifiers)),
        Err(error) => {
            log::error!(
                "【Windows快捷键】【{label}】快捷键 {text} 无效，保持其余热键生效: {error}"
            );
            None
        }
    }
}

/// 【Windows快捷键】【附加注册】尝试为 id 注册可选热键 entry，冲突时仅记错返回 false，不影响已注册热键
unsafe fn register_optional(id: i32, label: &str, entry: &Option<(String, u32, u32)>) -> bool {
    let Some((text, key, modifiers)) = entry else {
        return false;
    };
    if unsafe { RegisterHotKey(std::ptr::null_mut(), id, *modifiers, *key) } != 0 {
        return true;
    }
    let error = std::io::Error::last_os_error();
    log::error!("【Windows快捷键】【{label}】注册 {text} 失败，保持其余热键生效: {error}");
    false
}

/// 【全局快捷键】【注册线程】按 bindings 运行系统按键消息循环，返回主热键注册错误
pub(super) async fn run(
    bindings: super::Bindings,
    reporter: Reporter,
    cancelled: tokio::sync::watch::Receiver<bool>,
) -> Result<(), String> {
    let shortcut = bindings.capture;
    let (chord, key, modifiers) = binding(&shortcut)?;
    let record = parse_optional("录屏入口", bindings.record);
    let stop = parse_optional("停止录制", bindings.stop);
    let clipboard_pin = parse_optional("剪贴板贴图", bindings.clipboard_pin);
    native_thread::run(cancelled, move |ready| unsafe {
        let registered = RegisterHotKey(std::ptr::null_mut(), 1, modifiers, key) != 0;
        let hook = if !registered {
            let error = std::io::Error::last_os_error();
            if chord.key != Key::PrintScreen || error.raw_os_error() != Some(1409) {
                return Err(format!(
                    "{shortcut}: {error}; choose another shortcut / 请更换快捷键"
                ));
            }
            log::info!("【Windows快捷键】【截图键回退】{shortcut}已被系统占用，启用专用监听");
            Some(print_screen::Hook::new(chord.mods, reporter.clone())?)
        } else {
            None
        };
        // 1. 【Windows快捷键】【可选注册】录屏、停止与剪贴板贴图热键各自独立尝试，冲突时不回滚已生效的截图热键
        let record_registered = register_optional(2, "录屏入口", &record);
        let stop_registered = register_optional(3, "停止录制", &stop);
        let pin_registered = register_optional(4, "剪贴板贴图", &clipboard_pin);
        let result = if native_thread::ready(ready) {
            let mut status = shortcut.to_owned();
            for (active, entry) in [
                (record_registered, &record),
                (stop_registered, &stop),
                (pin_registered, &clipboard_pin),
            ] {
                if active && let Some((text, ..)) = entry {
                    status.push_str(" / ");
                    status.push_str(text);
                }
            }
            reporter.status(super::super::status::Registration::Registered(status));
            let mut message = std::mem::zeroed();
            loop {
                let result = GetMessageW(&mut message, std::ptr::null_mut(), 0, 0);
                if result <= 0 {
                    break if result == 0 {
                        Ok(())
                    } else {
                        Err(std::io::Error::last_os_error().to_string())
                    };
                }
                if message.message == WM_HOTKEY {
                    match message.wParam {
                        1 => reporter.action(Action::Capture),
                        2 => reporter.action(Action::RecordSelect),
                        3 => reporter.action(Action::StopRecording),
                        4 => reporter.action(Action::Pin),
                        _ => {}
                    }
                }
            }
        } else {
            Ok(())
        };
        if registered {
            UnregisterHotKey(std::ptr::null_mut(), 1);
        }
        if record_registered {
            UnregisterHotKey(std::ptr::null_mut(), 2);
        }
        if stop_registered {
            UnregisterHotKey(std::ptr::null_mut(), 3);
        }
        if pin_registered {
            UnregisterHotKey(std::ptr::null_mut(), 4);
        }
        drop(hook);
        result
    })
    .await
}
