//! 【工具栏设置】【快捷键编辑】选中工具后展示并录入绑定，复用全局冲突检查

use super::super::{shortcuts, window::Preferences};
use crate::{
    backend::window::KeyInput,
    config::toolbar_layout::Profile,
    keys::Key,
    ui::toolbar::{ToolbarItem, catalog},
};

/// 【工具栏设置】【快捷键字段】从 state 的当前项目返回动作键，分隔线返回空值
pub(super) fn key(state: &Preferences) -> Option<&'static str> {
    let selected = state.toolbar.selected?;
    let item = if state.toolbar.profile == Profile::Compact {
        let plan = super::compact::Plan::from_config(&state.toolbar.config);
        ToolbarItem::Button(plan.button_at(selected)?)
    } else {
        *state
            .toolbar
            .profile
            .items(&state.toolbar.config)
            .get(selected)?
    };
    catalog::entry(item)?.shortcut()
}

/// 【工具栏设置】【快捷键文字】按 state 返回当前绑定或录入提示，无副作用
pub(super) fn label(state: &Preferences) -> String {
    if state.toolbar.recording.is_some() {
        return if state.chinese() {
            "按下快捷键…"
        } else {
            "Press shortcut…"
        }
        .into();
    }
    let text = key(state)
        .map(|key| shortcuts::text(&state.values, key))
        .unwrap_or_default();
    if text.is_empty() {
        if state.chinese() {
            "设置快捷键"
        } else {
            "Set shortcut"
        }
        .into()
    } else {
        text
    }
}

/// 【工具栏设置】【快捷键输入】按 input 追加 state 绑定，返回是否消费；Esc 取消录入
pub(super) fn input(state: &mut Preferences, input: &KeyInput) -> bool {
    let Some(key) = state.toolbar.recording else {
        return false;
    };
    if input.key == Some(Key::Escape) {
        state.toolbar.recording = None;
        return true;
    }
    let Some(chord) = shortcuts::chord(input) else {
        return true;
    };
    let value = shortcuts::append(&state.values, key, chord);
    if state.save_field("keys", key, value) {
        state.toolbar.recording = None;
    }
    true
}
