//! 【全局快捷键】【Windows注册】系统保留组合改用低级钩子，其余使用 RegisterHotKey，退出前注销

use super::super::{Action, Reporter, native_thread};
use crate::keys::{Chord, Key, Mods};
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
fn binding(shortcut: &str) -> Result<(Chord, u32, u32), String> {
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

/// 【全局快捷键】【接管需求】只有系统保留的单独 PrintScreen 与 Win+Shift+S 直接使用低级钩子
fn needs_hook(chord: Chord) -> bool {
    (chord.key == Key::PrintScreen && chord.mods == Mods::default())
        || (chord.key == Key::Char('s')
            && chord.mods.logo
            && chord.mods.shift
            && !chord.mods.ctrl
            && !chord.mods.alt)
}

/// 【全局快捷键】【额外组合】按设置返回需要接管的系统组合，Win+Shift+S 与单独 PrintScreen 互相独立
fn takeovers(win_shift_s: bool, print_screen: bool) -> Vec<Chord> {
    let mut chords = Vec::new();
    if win_shift_s {
        chords.push(Chord {
            mods: Mods {
                shift: true,
                logo: true,
                ..Mods::default()
            },
            key: Key::Char('s'),
        });
    }
    if print_screen {
        chords.push(Chord {
            mods: Mods::default(),
            key: Key::PrintScreen,
        });
    }
    chords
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

/// 【Windows快捷键】【注销】按已注册 id 列表释放全局热键，无返回值
unsafe fn release(ids: &[i32]) {
    for id in ids {
        unsafe {
            UnregisterHotKey(std::ptr::null_mut(), *id);
        }
    }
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
    let pin = parse_optional("剪贴板贴图", bindings.pin);
    let mut seen = vec![chord];
    let mut hook_bindings = Vec::new();
    let mut hotkeys: Vec<(i32, Chord, u32, u32)> = Vec::new();
    // 1. 【Windows快捷键】【截图组合】系统保留组合直接交给低级钩子，避免 RegisterHotKey 静默失效
    if needs_hook(chord) {
        hook_bindings.push(print_screen::Binding::new(
            chord,
            Action::Capture,
            reporter.clone(),
        )?);
    } else {
        hotkeys.push((1, chord, modifiers, key));
    }
    // 2. 【Windows快捷键】【活动窗口】非空且与截图键不同时增加第二个组合
    if !bindings.active_window.trim().is_empty() {
        match crate::keys::parse(&bindings.active_window) {
            Ok(active) if !seen.contains(&active) => {
                seen.push(active);
                if needs_hook(active) {
                    hook_bindings.push(print_screen::Binding::new(
                        active,
                        Action::CaptureWindow,
                        reporter.clone(),
                    )?);
                } else {
                    match binding(&bindings.active_window) {
                        Ok((_, key, modifiers)) => hotkeys.push((4, active, modifiers, key)),
                        Err(error) => log::info!(
                            "【Windows快捷键】【活动窗口】{} 不可用，可能已被其他程序占用: {error}",
                            bindings.active_window
                        ),
                    }
                }
            }
            Ok(_) => {}
            Err(error) => log::info!(
                "【Windows快捷键】【活动窗口】{} 无效: {error}",
                bindings.active_window
            ),
        }
    }
    // 3. 【Windows快捷键】【设置接管】打开的系统组合叠加到用户组合上，与已注册组合去重
    for chord in takeovers(
        bindings.take_over_win_shift_s,
        bindings.take_over_print_screen,
    ) {
        if seen.contains(&chord) {
            continue;
        }
        match print_screen::Binding::new(chord, Action::Capture, reporter.clone()) {
            Ok(item) => {
                hook_bindings.push(item);
                seen.push(chord);
            }
            Err(error) => log::error!("【Windows快捷键】【接管组合】{chord:?}: {error}"),
        }
    }
    native_thread::run(cancelled, move |ready| unsafe {
        // 1. 【Windows快捷键】【消息队列】注册前建立当前线程的队列，保证更新退出时能按原线程注销热键
        let mut message = std::mem::zeroed();
        PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
        let mut registered: Vec<i32> = Vec::new();
        let mut hook_bindings = hook_bindings;
        for (id, chord, modifiers, key) in hotkeys {
            if RegisterHotKey(std::ptr::null_mut(), id, modifiers, key) != 0 {
                registered.push(id);
                continue;
            }
            let error = std::io::Error::last_os_error();
            // 4. 【Windows快捷键】【占用回退】系统保留被 RegisterHotKey 拒绝时改用低级钩子，其他错误仍报告
            if error.raw_os_error() == Some(1409) {
                let action = if id == 1 {
                    Action::Capture
                } else {
                    Action::CaptureWindow
                };
                match print_screen::Binding::new(chord, action, reporter.clone()) {
                    Ok(item) => {
                        log::info!("【Windows快捷键】【系统占用】{chord:?} 改用低级键盘钩子");
                        hook_bindings.push(item);
                        continue;
                    }
                    Err(error) if id == 1 => {
                        release(&registered);
                        return Err(format!("{shortcut}: {error}"));
                    }
                    Err(_) => {}
                }
            }
            if id == 1 {
                release(&registered);
                return Err(format!(
                    "{shortcut}: {error}; choose another shortcut / 请更换快捷键"
                ));
            }
            log::info!(
                "【Windows快捷键】【活动窗口】{} 不可用，可能已被其他程序占用",
                bindings.active_window
            );
        }
        // 5. 【Windows快捷键】【可选注册】录屏与停止热键各自独立尝试，冲突时不回滚已生效的截图热键
        if register_optional(2, "录屏入口", &record) {
            registered.push(2);
        }
        if register_optional(3, "停止录制", &stop) {
            registered.push(3);
        }
        if register_optional(5, "剪贴板贴图", &pin) {
            registered.push(5);
        }
        let hook = if hook_bindings.is_empty() {
            None
        } else {
            match print_screen::Hook::new(hook_bindings) {
                Ok(hook) => Some(hook),
                Err(error) => {
                    release(&registered);
                    return Err(format!("{shortcut}: {error}"));
                }
            }
        };
        let result = if native_thread::ready(ready) {
            let mut status = shortcut.to_owned();
            for (active, entry) in [
                (registered.contains(&2), &record),
                (registered.contains(&3), &stop),
                (registered.contains(&5), &pin),
            ] {
                if active && let Some((text, ..)) = entry {
                    status.push_str(" / ");
                    status.push_str(text);
                }
            }
            reporter.status(super::super::status::Registration::Registered(status));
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
                        4 => reporter.action(Action::CaptureWindow),
                        5 => reporter.action(Action::Pin),
                        _ => {}
                    }
                }
            }
        } else {
            Ok(())
        };
        release(&registered);
        drop(hook);
        result
    })
    .await
}
