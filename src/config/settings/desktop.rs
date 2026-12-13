//! 【桌面设置】【字段目录】公开托盘开关和全局截图绑定，区分内部编辑快捷键

use super::{Entry, Kind, Page};

pub(super) const ENTRIES: &[Entry] = &[
    Entry {
        page: Page::Appearance,
        section: "desktop",
        key: "autostart",
        labels: ("开机启动", "Launch at login"),
        kind: Kind::Toggle,
    },
    Entry {
        page: Page::Appearance,
        section: "desktop",
        key: "tray_enabled",
        labels: ("显示系统托盘图标", "Show system tray icon"),
        kind: Kind::Toggle,
    },
    Entry {
        page: Page::Keys,
        section: "desktop",
        key: "shortcuts_enabled",
        labels: ("启用全局截图快捷键", "Enable global screenshot shortcut"),
        kind: Kind::Toggle,
    },
    Entry {
        page: Page::Keys,
        section: "desktop",
        key: "screenshot_shortcut",
        labels: ("全局截图快捷键", "Global screenshot shortcut"),
        kind: Kind::Shortcut,
    },
    Entry {
        page: Page::Keys,
        section: "desktop",
        key: "active_window_shortcut",
        labels: (
            "活动窗口截图快捷键（KDE、Windows）",
            "Active window screenshot shortcut (KDE, Windows)",
        ),
        kind: Kind::Shortcut,
    },
    Entry {
        page: Page::Keys,
        section: "desktop",
        key: "take_over_win_shift_s",
        labels: ("接管 Win+Shift+S 截图", "Use Mark Shot for Win+Shift+S"),
        kind: Kind::Toggle,
    },
    Entry {
        page: Page::Keys,
        section: "desktop",
        key: "take_over_print_screen",
        labels: ("接管 PrintScreen 截图", "Use Mark Shot for Print Screen"),
        kind: Kind::Toggle,
    },
];
