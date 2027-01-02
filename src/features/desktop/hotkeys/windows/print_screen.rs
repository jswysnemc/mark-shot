//! 【Windows快捷键】【系统按键接管】低级键盘钩子处理系统保留的 Win 组合与 PrintScreen，注销时移除钩子

use super::{Action, Reporter};
use crate::keys::{Chord, Key, Mods};
use std::cell::RefCell;
use windows_sys::Win32::{
    Foundation::{LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

/// 【Windows快捷键】【注入标记】低级钩子事件来源位，忽略其他工具模拟的按键
const LLKHF_INJECTED: u32 = 0x10;

/// 【Windows快捷键】【接管组合】记录触发键、所需修饰键、动作、按下状态与前台全屏让位标记
pub(super) struct Binding {
    pub action: Action,
    pub reporter: Reporter,
    vk: u32,
    mods: Mods,
    pressed: bool,
    pub(super) passthrough: bool,
}

/// 【Windows快捷键】【系统保留】按虚拟键与修饰键判断是否为截图工具占用的系统组合，这类组合在全屏应用前让位
fn reserved(key: Key, mods: Mods) -> bool {
    if key == Key::PrintScreen {
        return mods == Mods::default();
    }
    key == Key::Char('s') && mods.logo && mods.shift && !mods.ctrl && !mods.alt
}

impl Binding {
    /// 【Windows快捷键】【组合解析】按 chord、action 和 reporter 计算系统触发键，返回可安装的绑定或布局错误
    pub fn new(chord: Chord, action: Action, reporter: Reporter) -> Result<Self, String> {
        let (vk, layout) = super::virtual_key(chord.key)?;
        let mut mods = chord.mods;
        if layout & MOD_SHIFT != 0 {
            mods.shift = true;
        }
        if layout & MOD_CONTROL != 0 {
            mods.ctrl = true;
        }
        if layout & MOD_ALT != 0 {
            mods.alt = true;
        }
        Ok(Self {
            action,
            reporter,
            vk,
            mods,
            pressed: false,
            passthrough: reserved(chord.key, mods),
        })
    }
}

/// 【Windows快捷键】【按键结论】按下匹配后的处理结果，供回调和纯逻辑测试共用
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Press {
    Ignored,
    Fire(usize),
    Repeat,
}

/// 【Windows快捷键】【按下判定】按绑定、虚拟键和当前修饰键选择唯一绑定，返回是否需要触发或只吞掉重复
pub(super) fn press(bindings: &mut [Binding], vk: u32, mods: Mods) -> Press {
    let Some(index) = bindings
        .iter()
        .position(|binding| binding.vk == vk && binding.mods == mods)
    else {
        return Press::Ignored;
    };
    if bindings[index].pressed {
        return Press::Repeat;
    }
    bindings[index].pressed = true;
    Press::Fire(index)
}

/// 【Windows快捷键】【释放判定】按绑定和虚拟键清除按下状态，返回是否吞掉本次释放
pub(super) fn release(bindings: &mut [Binding], vk: u32) -> bool {
    let Some(binding) = bindings
        .iter_mut()
        .find(|binding| binding.vk == vk && binding.pressed)
    else {
        return false;
    };
    binding.pressed = false;
    true
}

/// 【Windows快捷键】【开始菜单】按组合判断被吞掉触发键后是否只剩 Win，需要注入一次其他按键防止释放 Win 打开开始菜单
pub(super) fn needs_start_menu_guard(mods: Mods) -> bool {
    mods.logo && !mods.ctrl && !mods.alt && !mods.shift
}

/// 【Windows快捷键】【开始菜单防护】无参数，注入一次 Shift 按下和释放，系统记录 Win 按住期间有其他按键且不留下卡住的修饰键
fn guard_start_menu() {
    unsafe {
        keybd_event(VK_SHIFT as u8, 0, 0, 0);
        keybd_event(VK_SHIFT as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

/// 【Windows快捷键】【钩子状态】绑定列表与按事件顺序累计的修饰键
struct State {
    bindings: Vec<Binding>,
    mods: Mods,
}

thread_local! {
    static STATE: RefCell<State> = const {
        RefCell::new(State {
            bindings: Vec::new(),
            mods: Mods {
                ctrl: false,
                shift: false,
                alt: false,
                logo: false,
            },
        })
    };
}

/// 【Windows快捷键】【钩子句柄】持有系统回调并负责完整注销
pub(super) struct Hook(HHOOK);

impl Hook {
    /// 【Windows快捷键】【安装接管】按 bindings 安装当前线程键盘钩子，返回负责注销的句柄或系统错误
    pub fn new(bindings: Vec<Binding>) -> Result<Self, String> {
        let hook = unsafe {
            SetWindowsHookExW(
                WH_KEYBOARD_LL,
                Some(keyboard),
                GetModuleHandleW(std::ptr::null()),
                0,
            )
        };
        if hook.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        // 1. 【Windows快捷键】【初始状态】线程启动时按键已经按住的情况用系统状态补齐，之后完全按事件顺序累计
        let mods = modifiers();
        STATE.with(|state| {
            let mut state = state.borrow_mut();
            state.bindings = bindings;
            state.mods = mods;
        });
        Ok(Self(hook))
    }
}

impl Drop for Hook {
    /// 【Windows快捷键】【接管释放】无参数，先移除系统回调再清空当前线程绑定
    fn drop(&mut self) {
        unsafe {
            UnhookWindowsHookEx(self.0);
        }
        STATE.with(|state| {
            let mut state = state.borrow_mut();
            state.bindings.clear();
        });
    }
}

/// 【Windows快捷键】【系统修饰键】无参数，读取当前按住状态，用于钩子安装时的初始值
fn modifiers() -> Mods {
    let down = |key| unsafe { GetAsyncKeyState(key) < 0 };
    Mods {
        ctrl: down(VK_CONTROL.into()),
        alt: down(VK_MENU.into()),
        shift: down(VK_SHIFT.into()),
        logo: down(VK_LWIN.into()) || down(VK_RWIN.into()),
    }
}

/// 【Windows快捷键】【修饰键累计】按虚拟键和按下状态更新累计修饰键，避免依赖异步键状态的竞态
pub(super) fn track(mods: &mut Mods, vk: u32, down: bool) {
    match vk as u16 {
        VK_CONTROL | VK_LCONTROL | VK_RCONTROL => mods.ctrl = down,
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT => mods.shift = down,
        VK_MENU | VK_LMENU | VK_RMENU => mods.alt = down,
        VK_LWIN | VK_RWIN => mods.logo = down,
        _ => {}
    }
}

/// 【Windows快捷键】【前台全屏】无参数，前台为其他进程的全屏窗口时返回真，让系统组合交回系统与远程桌面工具
fn foreign_fullscreen() -> bool {
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.is_null() || foreground == GetShellWindow() {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(foreground, &mut pid);
        if pid == std::process::id()
            || IsWindowVisible(foreground) == 0
            || IsIconic(foreground) != 0
        {
            return false;
        }
        // 1. 【Windows快捷键】【最大化窗口】带标题栏的最大化窗口矩形会超出显示器边界，不能当作全屏让位
        if IsZoomed(foreground) != 0
            && GetWindowLongPtrW(foreground, GWL_STYLE) as u32 & WS_CAPTION != 0
        {
            return false;
        }
        let mut class = [0u16; 64];
        let length = GetClassNameW(foreground, class.as_mut_ptr(), class.len() as i32).max(0);
        let class = String::from_utf16_lossy(&class[..length as usize]);
        if matches!(
            class.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return false;
        }
        let monitor = MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return false;
        }
        let mut rect: RECT = std::mem::zeroed();
        GetWindowRect(foreground, &mut rect) != 0
            && rect.left <= info.rcMonitor.left
            && rect.top <= info.rcMonitor.top
            && rect.right >= info.rcMonitor.right
            && rect.bottom >= info.rcMonitor.bottom
    }
}

/// 【Windows快捷键】【回调结论】把绑定判定搬出借用范围，回调只保留投递动作这一副作用
enum Outcome {
    Pass,
    Swallow,
    Fire(Action, Reporter, bool),
}

/// 【Windows快捷键】【按键回调】按系统code、message和data处理接管组合，返回吞掉已处理按键或继续系统钩子链
unsafe extern "system" fn keyboard(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && data != 0 {
        let event = unsafe { &*(data as *const KBDLLHOOKSTRUCT) };
        if event.flags & LLKHF_INJECTED == 0 {
            let message = message as u32;
            let down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
            let up = message == WM_KEYUP || message == WM_SYSKEYUP;
            if down || up {
                let outcome = STATE.with(|slot| {
                    let mut state = slot.borrow_mut();
                    // 1. 【Windows快捷键】【事件顺序】先更新累计修饰键，再按本次按键匹配组合
                    track(&mut state.mods, event.vkCode, down);
                    let mods = state.mods;
                    if down {
                        match press(&mut state.bindings, event.vkCode, mods) {
                            Press::Fire(index)
                                if state.bindings[index].passthrough && foreign_fullscreen() =>
                            {
                                // 2. 【Windows快捷键】【前台让位】其他程序全屏时把系统组合交回系统，远程桌面等工具可继续转发
                                state.bindings[index].pressed = false;
                                Outcome::Pass
                            }
                            Press::Fire(index) => {
                                // 3. 【Windows快捷键】【开始菜单】不吞掉 Win 释放，避免系统认为 Win 一直按住；仅含 Win 的组合注入一次 Shift 防止开始菜单
                                let binding = &state.bindings[index];
                                Outcome::Fire(
                                    binding.action,
                                    binding.reporter.clone(),
                                    needs_start_menu_guard(binding.mods),
                                )
                            }
                            // 4. 【Windows快捷键】【重复】自动重复只吞掉，不再触发截图
                            Press::Repeat => Outcome::Swallow,
                            Press::Ignored => Outcome::Pass,
                        }
                    } else if release(&mut state.bindings, event.vkCode) {
                        Outcome::Swallow
                    } else {
                        Outcome::Pass
                    }
                });
                match outcome {
                    Outcome::Fire(action, reporter, guard) => {
                        if guard {
                            guard_start_menu();
                        }
                        reporter.action(action);
                        return 1;
                    }
                    Outcome::Swallow => return 1,
                    Outcome::Pass => {}
                }
            }
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, message, data) }
}
