use super::*;

#[test]
fn defaults_dispatch_distinct_keys_and_report_per_key_conflicts() {
    let config = crate::config::Config::default();
    let bindings = Bindings {
        capture: config.desktop.screenshot_shortcut.clone(),
        active_window: config.desktop.active_window_shortcut.clone(),
        pin: config.desktop.pin_clipboard_shortcut.clone(),
        record: crate::features::desktop::action_shortcut(&config, "record_video"),
        stop: crate::features::desktop::action_shortcut(&config, "record_stop"),
    };
    let result = register(&bindings, |keys| {
        let commands = keys
            .iter()
            .zip(ACTIONS)
            .filter(|(key, _)| key.symbol != 0)
            .map(|(key, action)| {
                assert!(key.ctrl && key.shift && !key.alt && !key.logo);
                (
                    char::from_u32(key.symbol.into()).unwrap(),
                    action.arguments().unwrap()[0],
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            commands,
            [
                ('4', "--capture"),
                ('3', "--window"),
                ('r', "--record-select"),
                ('e', "--stop-recording")
            ]
        );
        keys[1].result = CONFLICT;
        keys[3].result = CONFLICT;
        0
    });
    for chinese in [false, true] {
        let message = result.label(chinese);
        assert!(message.contains(if chinese { "冲突" } else { "conflict" }));
        assert!(message.contains("⌃⇧3") && message.contains("⌃⇧E"));
        assert!(!message.contains("⌃⇧4"));
    }
}

#[test]
fn omitted_or_invalid_shortcuts_do_not_shift_other_actions() {
    let bindings = Bindings {
        capture: "Ctrl+NoSuchKey".into(),
        active_window: String::new(),
        pin: "Ctrl+Shift+V".into(),
        record: String::new(),
        stop: "Super+Alt+Q".into(),
    };
    let result = register(&bindings, |keys| {
        assert!(keys[..3].iter().all(|key| key.symbol == 0));
        assert_eq!(keys[3].symbol, u16::from(b'q'));
        assert_eq!(keys[4].symbol, u16::from(b'v'));
        assert_eq!(ACTIONS[4], Action::Pin);
        assert!(keys[3].alt && keys[3].logo && !keys[3].ctrl);
        0
    });
    assert!(matches!(result, Registration::Failed(detail) if detail.contains("Ctrl+NoSuchKey")));
}
