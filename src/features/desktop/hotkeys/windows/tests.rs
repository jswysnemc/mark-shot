//! 【Windows快捷键测试】【真实注册】覆盖系统占用、接管判定与取消后的注册资源回收

use super::*;
use crate::features::desktop::{Event, status::Registration};
use crate::keys::{Chord, Mods};

/// 【Windows快捷键测试】【接管判定】无参数，只有单独PrintScreen与Win+Shift+S使用低级钩子，普通Win组合仍先注册
#[test]
fn only_system_reserved_combinations_require_the_hook() {
    assert!(needs_hook(Chord {
        mods: Mods::default(),
        key: Key::PrintScreen,
    }));
    assert!(needs_hook(Chord {
        mods: Mods {
            shift: true,
            logo: true,
            ..Mods::default()
        },
        key: Key::Char('s'),
    }));
    assert!(!needs_hook(crate::keys::parse("Ctrl+Shift+A").unwrap()));
    assert!(!needs_hook(crate::keys::parse("Win+Shift+A").unwrap()));
    assert!(!needs_hook(crate::keys::parse("Ctrl+PrintScreen").unwrap()));
    assert_eq!(
        takeovers(true, false),
        vec![Chord {
            mods: Mods {
                shift: true,
                logo: true,
                ..Mods::default()
            },
            key: Key::Char('s'),
        }]
    );
    assert_eq!(
        takeovers(false, true),
        vec![Chord {
            mods: Mods::default(),
            key: Key::PrintScreen,
        }]
    );
    assert!(takeovers(false, false).is_empty());
}

/// 【Windows快捷键测试】【前台让位】无参数，只有截图工具占用的系统组合在其他程序全屏时交回系统
#[test]
fn only_system_reserved_bindings_yield_to_fullscreen_apps() {
    let (sender, _receiver) = tokio::sync::mpsc::unbounded_channel();
    let reporter = Reporter {
        sender,
        generation: 1,
        hotkey: true,
    };
    let binding =
        |chord| print_screen::Binding::new(chord, Action::Capture, reporter.clone()).unwrap();
    assert!(
        binding(Chord {
            mods: Mods::default(),
            key: Key::PrintScreen,
        })
        .passthrough
    );
    assert!(
        binding(Chord {
            mods: Mods {
                shift: true,
                logo: true,
                ..Mods::default()
            },
            key: Key::Char('s'),
        })
        .passthrough
    );
    assert!(
        !binding(Chord {
            mods: Mods {
                ctrl: true,
                alt: true,
                ..Mods::default()
            },
            key: Key::PrintScreen,
        })
        .passthrough
    );
    assert!(!binding(crate::keys::parse("Ctrl+Shift+A").unwrap()).passthrough);
}

/// 【Windows快捷键测试】【修饰键累计】无参数，Win、Shift 的按下与释放按事件顺序更新组合状态
#[test]
fn tracked_modifiers_follow_key_edges() {
    let mut mods = Mods::default();
    print_screen::track(&mut mods, u32::from(VK_LWIN), true);
    print_screen::track(&mut mods, u32::from(VK_SHIFT), true);
    assert!(mods.logo && mods.shift && !mods.ctrl && !mods.alt);
    print_screen::track(&mut mods, u32::from(VK_SHIFT), false);
    print_screen::track(&mut mods, u32::from(VK_CONTROL), true);
    assert!(mods.logo && !mods.shift && mods.ctrl);
    print_screen::track(&mut mods, u32::from(VK_LWIN), false);
    print_screen::track(&mut mods, u32::from(VK_CONTROL), false);
    assert_eq!(mods, Mods::default());
}

/// 【Windows快捷键测试】【钩子判定】无参数，匹配组合触发一次、重复只吞掉、错误修饰键不接管
#[test]
fn hook_binding_fires_once_and_ignores_other_modifiers() {
    let (sender, _receiver) = tokio::sync::mpsc::unbounded_channel();
    let reporter = Reporter {
        sender,
        generation: 1,
        hotkey: true,
    };
    let chord = Chord {
        mods: Mods::default(),
        key: Key::PrintScreen,
    };
    let mut bindings = vec![print_screen::Binding::new(chord, Action::Capture, reporter).unwrap()];
    let vk = u32::from(VK_SNAPSHOT);
    assert_eq!(
        print_screen::press(&mut bindings, vk, Mods::default()),
        print_screen::Press::Fire(0)
    );
    assert_eq!(
        print_screen::press(&mut bindings, vk, Mods::default()),
        print_screen::Press::Repeat
    );
    assert!(print_screen::release(&mut bindings, vk));
    assert!(!print_screen::release(&mut bindings, vk));
    assert_eq!(
        print_screen::press(
            &mut bindings,
            vk,
            Mods {
                ctrl: true,
                ..Mods::default()
            }
        ),
        print_screen::Press::Ignored
    );
    assert_eq!(
        print_screen::press(&mut bindings, u32::from(VK_F1), Mods::default()),
        print_screen::Press::Ignored
    );
}

/// 【Windows快捷键测试】【多组合】无参数，同一钩子选择与实时修饰键完全匹配的唯一接管项
#[test]
fn hook_selects_the_binding_with_matching_modifiers() {
    let (sender, _receiver) = tokio::sync::mpsc::unbounded_channel();
    let reporter = Reporter {
        sender,
        generation: 1,
        hotkey: true,
    };
    let mut bindings = vec![
        print_screen::Binding::new(
            Chord {
                mods: Mods::default(),
                key: Key::PrintScreen,
            },
            Action::Capture,
            reporter.clone(),
        )
        .unwrap(),
        print_screen::Binding::new(
            Chord {
                mods: Mods {
                    shift: true,
                    logo: true,
                    ..Mods::default()
                },
                key: Key::Char('s'),
            },
            Action::CaptureWindow,
            reporter,
        )
        .unwrap(),
    ];
    let vk = u32::from(VK_SNAPSHOT);
    assert_eq!(
        print_screen::press(&mut bindings, vk, Mods::default()),
        print_screen::Press::Fire(0)
    );
    assert!(print_screen::release(&mut bindings, vk));
    let (s, _) = virtual_key(Key::Char('s')).unwrap();
    assert_eq!(
        print_screen::press(
            &mut bindings,
            s,
            Mods {
                shift: true,
                logo: true,
                ..Mods::default()
            }
        ),
        print_screen::Press::Fire(1)
    );
}

/// 【Windows快捷键测试】【开始菜单】无参数，只有仅含 Win 的组合在吞掉触发键后需要注入其他按键防止开始菜单
#[test]
fn only_logo_only_combinations_need_the_start_menu_guard() {
    assert!(print_screen::needs_start_menu_guard(Mods {
        logo: true,
        ..Mods::default()
    }));
    assert!(!print_screen::needs_start_menu_guard(Mods {
        logo: true,
        shift: true,
        ..Mods::default()
    }));
    assert!(!print_screen::needs_start_menu_guard(Mods {
        logo: true,
        ctrl: true,
        ..Mods::default()
    }));
    assert!(!print_screen::needs_start_menu_guard(Mods {
        logo: true,
        alt: true,
        ..Mods::default()
    }));
    assert!(!print_screen::needs_start_menu_guard(Mods::default()));
}

/// 【Windows快捷键测试】【释放透传】无参数，截获 Win+Shift+S 后 Win 释放不被吞掉，系统不会留下按住的 Win 修饰键
#[test]
fn captured_win_combination_passes_the_win_release() {
    let (sender, _receiver) = tokio::sync::mpsc::unbounded_channel();
    let reporter = Reporter {
        sender,
        generation: 1,
        hotkey: true,
    };
    let chord = Chord {
        mods: Mods {
            shift: true,
            logo: true,
            ..Mods::default()
        },
        key: Key::Char('s'),
    };
    let mut bindings = vec![print_screen::Binding::new(chord, Action::Capture, reporter).unwrap()];
    let mut mods = Mods::default();
    print_screen::track(&mut mods, u32::from(VK_LWIN), true);
    print_screen::track(&mut mods, u32::from(VK_SHIFT), true);
    let (s, _) = virtual_key(Key::Char('s')).unwrap();
    assert_eq!(
        print_screen::press(&mut bindings, s, mods),
        print_screen::Press::Fire(0)
    );
    assert!(print_screen::release(&mut bindings, s));
    print_screen::track(&mut mods, u32::from(VK_LWIN), false);
    print_screen::track(&mut mods, u32::from(VK_SHIFT), false);
    assert_eq!(mods, Mods::default());
    assert!(!print_screen::release(&mut bindings, u32::from(VK_LWIN)));
}

/// 【Windows快捷键测试】【键盘布局】无参数，注册标点时保留系统映射所需修饰键，扩展Unicode不能截断成其他按键
#[test]
fn character_mapping_preserves_required_layout_modifiers() {
    for character in ['?', '+', '@'] {
        let mapped = unsafe { VkKeyScanW(character as u16) };
        if mapped == -1 {
            continue;
        }
        let (key, modifiers) = virtual_key(Key::Char(character)).unwrap();
        assert_eq!(key, u32::from(mapped as u16 & 255));
        for (bit, flag) in [(1, MOD_SHIFT), (2, MOD_CONTROL), (4, MOD_ALT)] {
            assert_eq!(modifiers & flag != 0, (mapped as u16 >> 8) & bit != 0);
        }
    }
    assert!(virtual_key(Key::Char('\u{1003f}')).is_err());
}

/// 【Windows快捷键测试】【占用回退】无参数，模拟系统占用PrintScreen，要求后台仍建立监听且取消可退出
#[test]
fn occupied_print_screen_still_registers_and_releases() {
    let (ready, started) = std::sync::mpsc::channel();
    let (stop, stopped) = std::sync::mpsc::channel();
    let owner = std::thread::spawn(move || unsafe {
        let registered =
            RegisterHotKey(std::ptr::null_mut(), 71, MOD_NOREPEAT, VK_SNAPSHOT.into()) != 0;
        ready.send(registered).unwrap();
        stopped.recv().unwrap();
        if registered {
            UnregisterHotKey(std::ptr::null_mut(), 71);
        }
    });
    let _owned = started.recv().unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let result = runtime.block_on(async {
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
        let reporter = Reporter {
            sender,
            generation: 1,
            hotkey: true,
        };
        let (cancel, cancelled) = tokio::sync::watch::channel(false);
        let task = tokio::spawn(super::super::run(
            super::super::Bindings {
                capture: "PrintScreen".into(),
                active_window: String::new(),
                pin: String::new(),
                record: String::new(),
                stop: String::new(),
                take_over_win_shift_s: false,
                take_over_print_screen: false,
            },
            reporter,
            cancelled,
        ));
        // 1. 【Windows快捷键测试】【注入边界】低级钩子忽略 SendInput 注入事件，这里只验证安装与释放
        let result = tokio::time::timeout(std::time::Duration::from_secs(3), receiver.recv()).await;
        cancel.send(true).ok();
        tokio::time::timeout(std::time::Duration::from_secs(3), task)
            .await
            .unwrap()
            .unwrap();
        result
    });
    stop.send(()).unwrap();
    owner.join().unwrap();
    assert!(
        matches!(
            result,
            Ok(Some(Event::Status(_, true, Registration::Registered(_))))
        ),
        "PrintScreen collision must use its dedicated hook fallback"
    );
}
