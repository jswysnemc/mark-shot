//! 【快捷键】【当前提示】从已解析且去除冲突的映射生成可见快捷键

use super::{Action, Chord, Key, Keymap};

pub(crate) fn shortcut(text: &str) -> std::borrow::Cow<'_, str> {
    #[cfg(target_os = "macos")]
    if let Ok(chord) = super::parse(text) {
        return label(&super::map(), chord).into();
    }
    text.into()
}

impl Keymap {
    /// 【快捷键】【动作提示】按 action 返回最短有效绑定，未绑定返回空值，不重新解释配置
    pub(crate) fn label(&self, action: Action) -> Option<String> {
        let mut labels: Vec<_> = self
            .binds
            .iter()
            .filter(|(_, value)| **value == action)
            .map(|(chord, _)| label(self, *chord))
            .collect();
        labels.sort_by_key(|label| (label.chars().count(), label.clone()));
        labels.into_iter().next()
    }
}

#[cfg(target_os = "macos")]
fn label(map: &Keymap, chord: Chord) -> String {
    let mut mods = chord.mods;
    if mods.ctrl && !mods.logo {
        let mut command = chord;
        command.mods.ctrl = false;
        command.mods.logo = true;
        if map.lookup(command).is_none() {
            mods = command.mods;
        }
    }
    physical_label(Chord { mods, ..chord })
}

#[cfg(target_os = "macos")]
pub(crate) fn physical_label(chord: Chord) -> String {
    let mods = chord.mods;
    let mut name = String::new();
    for (enabled, symbol) in [
        (mods.ctrl, '⌃'),
        (mods.alt, '⌥'),
        (mods.shift, '⇧'),
        (mods.logo, '⌘'),
    ] {
        if enabled {
            name.push(symbol);
        }
    }
    match chord.key {
        Key::Char(c) => name.push(c.to_ascii_uppercase()),
        Key::Escape => name.push('⎋'),
        Key::Enter => name.push('↩'),
        Key::Tab => name.push('⇥'),
        Key::Backspace => name.push('⌫'),
        Key::Delete => name.push('⌦'),
        Key::Left => name.push('←'),
        Key::Right => name.push('→'),
        Key::Up => name.push('↑'),
        Key::Down => name.push('↓'),
        Key::F(n) => name.push_str(&format!("F{n}")),
        other => name.push_str(&format!("{other:?}")),
    }
    name
}

/// 【快捷键】【按键名称】按 chord 返回包含修饰键的紧凑显示文本
#[cfg(not(target_os = "macos"))]
fn label(_: &Keymap, chord: Chord) -> String {
    let mut parts = Vec::new();
    for (enabled, name) in [
        (chord.mods.ctrl, "Ctrl"),
        (chord.mods.alt, "Alt"),
        (chord.mods.shift, "Shift"),
        (chord.mods.logo, "Super"),
    ] {
        if enabled {
            parts.push(name.to_owned());
        }
    }
    parts.push(match chord.key {
        Key::Char(value) => value.to_ascii_uppercase().to_string(),
        Key::F(value) => format!("F{value}"),
        Key::Escape => "Esc".into(),
        Key::Enter => "Enter".into(),
        other => format!("{other:?}"),
    });
    parts.join("+")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_labels_respect_explicit_command_bindings() {
        let map = Keymap::build(&Default::default());
        assert_eq!(map.label(Action::SelectAll).as_deref(), Some("⌘A"));
        assert_eq!(map.label(Action::RecordVideo).as_deref(), Some("⇧⌘R"));
        assert_eq!(map.label(Action::Settings).as_deref(), Some("⌘,"));
        let map = Keymap::build(&std::collections::BTreeMap::from([
            (
                "settings".into(),
                crate::config::Binding::One("Super+A".into()),
            ),
            (
                "history".into(),
                crate::config::Binding::One("Alt+Shift+H".into()),
            ),
        ]));
        assert_eq!(map.label(Action::SelectAll).as_deref(), Some("⌃A"));
        assert_eq!(map.label(Action::Settings).as_deref(), Some("⌘A"));
        assert_eq!(map.label(Action::History).as_deref(), Some("⌥⇧H"));
    }

    /// 【快捷键测试】【有效提示】自定义、禁用和冲突后的提示必须与实际分派一致
    #[test]
    fn labels_follow_resolved_bindings() {
        let overrides = std::collections::BTreeMap::from([
            ("cancel".into(), crate::config::Binding::One("F8".into())),
            ("copy".into(), crate::config::Binding::One("".into())),
            ("save".into(), crate::config::Binding::One("Return".into())),
        ]);
        let map = Keymap::build(&overrides);
        assert_eq!(map.label(Action::Cancel).as_deref(), Some("F8"));
        assert_eq!(map.label(Action::Finish(crate::types::Finish::Copy)), None);
        assert_eq!(map.label(Action::Finish(crate::types::Finish::Save)), None);
    }
}
