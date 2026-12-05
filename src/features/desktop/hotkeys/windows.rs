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

/// 【全局快捷键】【按键参数】按 shortcut 返回虚拟键与修饰位，无法注册时返回错误
fn binding(shortcut: &str) -> Result<(u32, u32), String> {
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
    Ok((key, modifiers))
}

/// 【全局快捷键】【注册线程】按截图、录屏入口与停止键运行系统按键消息循环，返回错误
pub(super) async fn run(
    shortcut: String,
    record_shortcut: String,
    stop_shortcut: String,
    reporter: Reporter,
    cancelled: tokio::sync::watch::Receiver<bool>,
) -> Result<(), String> {
    let (key, modifiers) = binding(&shortcut)?;
    let record = if record_shortcut.trim().is_empty() {
        None
    } else {
        let (key, modifiers) = binding(&record_shortcut)?;
        Some((record_shortcut, key, modifiers))
    };
    let stop = if stop_shortcut.trim().is_empty() {
        None
    } else {
        let (key, modifiers) = binding(&stop_shortcut)?;
        Some((stop_shortcut, key, modifiers))
    };
    native_thread::run(cancelled, move |ready| unsafe {
        let chord = crate::keys::parse(&shortcut)?;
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
        // 1. 【Windows快捷键】【录屏入口】截图键注册完成后再登记录屏键，失败时释放截图键避免半注册状态
        let record_registered = match &record {
            Some((text, key, modifiers)) => {
                if RegisterHotKey(std::ptr::null_mut(), 2, *modifiers, *key) != 0 {
                    true
                } else {
                    let error = std::io::Error::last_os_error();
                    if registered {
                        UnregisterHotKey(std::ptr::null_mut(), 1);
                    }
                    drop(hook);
                    return Err(format!(
                        "{text}: {error}; choose another shortcut / 请更换快捷键"
                    ));
                }
            }
            None => false,
        };
        // 2. 【Windows快捷键】【停止入口】停止键最后注册，失败时释放已完成的截图和录屏按键
        let stop_registered = match &stop {
            Some((text, key, modifiers)) => {
                if RegisterHotKey(std::ptr::null_mut(), 3, *modifiers, *key) != 0 {
                    true
                } else {
                    let error = std::io::Error::last_os_error();
                    if registered {
                        UnregisterHotKey(std::ptr::null_mut(), 1);
                    }
                    if record_registered {
                        UnregisterHotKey(std::ptr::null_mut(), 2);
                    }
                    drop(hook);
                    return Err(format!(
                        "{text}: {error}; choose another shortcut / 请更换快捷键"
                    ));
                }
            }
            None => false,
        };
        let result = if native_thread::ready(ready) {
            let mut status = shortcut.to_owned();
            for text in [&record, &stop]
                .into_iter()
                .flatten()
                .map(|(text, ..)| text)
            {
                status.push_str(" / ");
                status.push_str(text);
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
        drop(hook);
        result
    })
    .await
}
