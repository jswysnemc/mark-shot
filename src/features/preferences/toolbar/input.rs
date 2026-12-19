//! 【工具栏设置】【交互事务】按下只选择、释放才排序，失败不替换预览或原配置

use super::super::window::{Preferences, contains};
use super::{
    compact::Plan,
    drag::{self, Drag, Source},
    layout::{Hit, Layout},
};
use crate::{
    backend::window::{LEFT_BUTTON, RIGHT_BUTTON, WindowAction, WindowEvent},
    config::toolbar_layout::{Profile, ToolbarLayout, Variant},
    keys::Key,
    ui::toolbar::{ToolbarItem, catalog},
};
use serde_json::Value;

/// 【工具栏设置】【联合提交】将 config 两栏一次写入 state 配置，成功后更新 selected，失败保留原布局
pub(super) fn save_layout(
    state: &mut Preferences,
    config: ToolbarLayout,
    selected: Option<usize>,
) -> bool {
    let value = serde_json::to_value(&config).unwrap();
    let fields = if config.variant == Variant::Compact {
        vec![("compact", value["compact"].clone())]
    } else {
        vec![
            ("main", value["main"].clone()),
            ("actions", value["actions"].clone()),
        ]
    };
    let result = crate::config::preferences::write_fields(&state.path, "toolbar_layout", &fields)
        .and_then(|()| crate::config::preferences::read(&state.path));
    match result {
        Ok(values) => {
            state.values = values;
            if let Err(error) = state.publish() {
                state.status = format!("已保存，应用失败 / Saved; unable to apply: {error}");
            } else {
                state.status = if state.chinese() {
                    "已保存，返回截图立即生效"
                } else {
                    "Saved. Applies on return."
                }
                .into();
            }
            state.toolbar.config = config;
            state.toolbar.selected = selected;
            state.toolbar.scroll = state.toolbar.scroll.min(Layout::new(state).maximum());
            true
        }
        Err(error) => {
            state.status = error.to_string();
            false
        }
    }
}

/// 【工具栏设置】【布局保存】把 items 保存到 state 当前场景，selected 指定完成后的选择，成功刷新配置并清理拖动
fn save(state: &mut Preferences, items: Vec<ToolbarItem>, selected: Option<usize>) -> bool {
    let value = items
        .iter()
        .map(|item| Value::from(catalog::id(*item)))
        .collect::<Vec<_>>();
    if state.save_field("toolbar_layout", state.toolbar.profile.key(), value.into()) {
        state.toolbar.config =
            serde_json::from_value(state.values["toolbar_layout"].clone()).unwrap();
        state.toolbar.selected = selected;
        state.toolbar.scroll = state.toolbar.scroll.min(Layout::new(state).maximum());
        state.status = if state.chinese() {
            "已保存，返回截图立即生效"
        } else {
            "Saved. Applies when returning to the editor."
        }
        .into();
        true
    } else {
        false
    }
}

/// 【工具栏设置】【简洁保存】把分组计划展开为简洁按钮并保存，成功后恢复指定的组或成员选择
pub(super) fn save_compact(
    state: &mut Preferences,
    plan: Plan,
    selected: Option<usize>,
    selected_group: Option<usize>,
) -> bool {
    state.toolbar.profile = Profile::Compact;
    let saved = save(state, plan.flat_items(), selected);
    if saved {
        state.toolbar.selected_group = selected_group;
        if selected_group.is_some() {
            state.toolbar.selected = None;
        }
    }
    saved
}

/// 【工具栏设置】【简洁动作】在简洁模式下处理选择、分组移动、增删和快捷键，未处理返回 false
fn activate_compact(state: &mut Preferences, hit: Hit) -> bool {
    if state.toolbar.config.variant != Variant::Compact {
        return false;
    }
    match hit {
        Hit::Item(Profile::Compact, index) => {
            state.toolbar.profile = Profile::Compact;
            state.toolbar.selected = Some(index);
            state.toolbar.selected_group = None;
        }
        Hit::CompactGroup(unit) => {
            state.toolbar.profile = Profile::Compact;
            state.toolbar.selected = None;
            state.toolbar.selected_group = Some(unit);
        }
        Hit::Profile(profile) => {
            state.toolbar.profile = profile;
            state.toolbar.selected = None;
            state.toolbar.selected_group = None;
            state.toolbar.scroll = state.toolbar.scroll.min(Layout::new(state).maximum());
        }
        Hit::Orientation(profile) => {
            let vertical = !profile.vertical(&state.toolbar.config);
            if state.save_field("toolbar_layout", "main_vertical", vertical.into()) {
                state.toolbar.config =
                    serde_json::from_value(state.values["toolbar_layout"].clone()).unwrap();
            }
        }
        Hit::Reset(Profile::Compact) => {
            let plan = Plan::from_config(&ToolbarLayout::default());
            save_compact(state, plan, None, None);
        }
        Hit::Add(item) => {
            let ToolbarItem::Button(button) = item else {
                return true;
            };
            let plan = Plan::from_config(&state.toolbar.config);
            if plan.flat_buttons().contains(&button) {
                return true;
            }
            let hint = if let Some(unit) = state.toolbar.selected_group {
                unit + 1
            } else if let Some(flat) = state.toolbar.selected {
                plan.locate(flat)
                    .map_or(plan.units.len(), |(unit, _)| unit + 1)
            } else {
                plan.units.len()
            };
            let new_plan = plan.add(button, hint);
            let selected = new_plan.find_flat(button);
            save_compact(state, new_plan, selected, None);
        }
        Hit::Left | Hit::Right => {
            let left = hit == Hit::Left;
            let plan = Plan::from_config(&state.toolbar.config);
            if let Some(unit) = state.toolbar.selected_group {
                let Some(entry) = plan.units.get(unit) else {
                    return true;
                };
                let target = if left {
                    unit.saturating_sub(1)
                } else {
                    (unit + 1).min(plan.units.len().saturating_sub(1))
                };
                if target != unit {
                    let group = entry.shows_group().then_some(entry.group).flatten();
                    let button = entry.buttons.first().copied();
                    let new_plan = plan.move_unit(unit, target);
                    let (selected, selected_group) = match group {
                        Some(group) => (None, new_plan.find_group(group)),
                        None => (button.and_then(|button| new_plan.find_flat(button)), None),
                    };
                    save_compact(state, new_plan, selected, selected_group);
                }
            } else if let Some(flat) = state.toolbar.selected {
                let Some((unit, member)) = plan.locate(flat) else {
                    return true;
                };
                let entry = &plan.units[unit];
                if entry.shows_group() && entry.buttons.len() > 1 {
                    let target = if left {
                        member.saturating_sub(1)
                    } else {
                        (member + 1).min(entry.buttons.len() - 1)
                    };
                    if target != member {
                        let button = entry.buttons[member];
                        let new_plan = plan.move_member(unit, member, target);
                        let selected = new_plan.find_flat(button);
                        save_compact(state, new_plan, selected, None);
                    }
                } else {
                    let target = if left {
                        unit.saturating_sub(1)
                    } else {
                        (unit + 1).min(plan.units.len().saturating_sub(1))
                    };
                    if target != unit {
                        let button = entry.buttons.first().copied();
                        let new_plan = plan.move_unit(unit, target);
                        let selected = button.and_then(|button| new_plan.find_flat(button));
                        save_compact(state, new_plan, selected, None);
                    }
                }
            }
        }
        Hit::Remove => {
            let plan = Plan::from_config(&state.toolbar.config);
            if let Some(unit) = state.toolbar.selected_group {
                let new_plan = plan.remove_unit(unit);
                save_compact(state, new_plan, None, None);
            } else if let Some(flat) = state.toolbar.selected {
                let new_plan = plan.remove_flat(flat);
                save_compact(state, new_plan, None, None);
            }
        }
        Hit::Shortcut => {
            state.toolbar.recording = super::shortcuts::key(state);
            state.status = if state.chinese() {
                "录入以添加绑定 · Delete 清除 · Backspace 恢复默认 · Esc 取消"
            } else {
                "Record to add · Delete clears · Backspace resets · Esc cancels"
            }
            .into();
        }
        _ => return false,
    }
    true
}

/// 【工具栏设置】【按钮执行】在 state 中执行 hit，所有动作保存到实际配置，无占位按钮
pub(super) fn activate(state: &mut Preferences, hit: Hit) {
    if activate_compact(state, hit) {
        return;
    }
    let mut items = state.toolbar.profile.items(&state.toolbar.config).to_vec();
    match hit {
        Hit::Orientation(profile) => {
            let key = if profile == crate::config::toolbar_layout::Profile::Actions {
                "actions_vertical"
            } else {
                "main_vertical"
            };
            let vertical = !profile.vertical(&state.toolbar.config);
            if state.save_field("toolbar_layout", key, vertical.into()) {
                state.toolbar.config =
                    serde_json::from_value(state.values["toolbar_layout"].clone()).unwrap();
            }
        }
        Hit::Profile(profile) => {
            state.toolbar.profile = profile;
            state.toolbar.selected = None;
            state.toolbar.selected_group = None;
            state.toolbar.scroll = state.toolbar.scroll.min(Layout::new(state).maximum());
        }
        Hit::Item(profile, index) => {
            state.toolbar.profile = profile;
            state.toolbar.selected = Some(index);
            state.toolbar.selected_group = None;
        }
        Hit::Add(item) => {
            let duplicate = item != ToolbarItem::Seperator
                && (state.toolbar.config.main.contains(&item)
                    || state.toolbar.config.actions.contains(&item));
            if duplicate {
                return;
            }
            let index = state
                .toolbar
                .selected
                .map_or(items.len(), |index| index + 1)
                .min(items.len());
            items.insert(index, item);
            save(state, items, Some(index));
        }
        Hit::Reset(profile) => {
            state.toolbar.profile = profile;
            state.toolbar.selected = None;
            state.toolbar.selected_group = None;
            let mut config = state.toolbar.config.clone();
            let restored = profile.items(&ToolbarLayout::default()).to_vec();
            let other = if profile == crate::config::toolbar_layout::Profile::Main {
                crate::config::toolbar_layout::Profile::Actions
            } else {
                crate::config::toolbar_layout::Profile::Main
            };
            super::drag::items(&mut config, other)
                .retain(|item| *item == ToolbarItem::Seperator || !restored.contains(item));
            *super::drag::items(&mut config, profile) = restored;
            save_layout(state, config, None);
        }
        Hit::Left | Hit::Right | Hit::Remove => {
            if let Some(index) = state.toolbar.selected.filter(|index| *index < items.len()) {
                if hit == Hit::Remove {
                    items.remove(index);
                    save(state, items, None);
                } else {
                    let next = if hit == Hit::Left {
                        index.saturating_sub(1)
                    } else {
                        (index + 1).min(items.len() - 1)
                    };
                    items.swap(index, next);
                    save(state, items, Some(next));
                }
            }
        }
        Hit::Shortcut => {
            state.toolbar.recording = super::shortcuts::key(state);
            state.status = if state.chinese() {
                "录入以添加绑定 · Delete 清除 · Backspace 恢复默认 · Esc 取消"
            } else {
                "Record to add · Delete clears · Backspace resets · Esc cancels"
            }
            .into();
        }
        Hit::CompactGroup(_) => {}
    }
}

/// 【工具栏设置】【简洁拖动源】按 layout 和扁平索引返回组内成员或整组单元拖动来源
fn compact_source(layout: &Layout, flat: usize) -> Source {
    layout
        .bars
        .iter()
        .find_map(|bar| {
            bar.compact.as_ref().and_then(|compact| {
                compact.plan.locate(flat).map(|(unit, member)| {
                    let entry = &compact.plan.units[unit];
                    if entry.shows_group() && entry.buttons.len() > 1 {
                        Source::Member(unit, member)
                    } else {
                        Source::Unit(unit)
                    }
                })
            })
        })
        .unwrap_or(Source::Bar(Profile::Compact, flat))
}

/// 【工具栏设置】【原生事件】按 event 更新 state 页面手势，返回消费结果；导航和窗口控件仍交给父窗口
pub(in crate::features::preferences) fn event(
    state: &mut Preferences,
    event: &WindowEvent,
) -> Option<WindowAction> {
    if let WindowEvent::Key(input) = event
        && super::shortcuts::input(state, input)
    {
        return Some(WindowAction::Redraw);
    }
    let layout = Layout::new(state);
    match event {
        WindowEvent::Resize { .. } | WindowEvent::Focused(false) => {
            state.toolbar.cancel();
            return None;
        }
        WindowEvent::PointerMove { position } => {
            state.toolbar.keyboard = None;
            if let Some(drag) = state.toolbar.scrollbar_drag
                && let Some(bar) = layout.scrollbar
            {
                state.toolbar.scroll = drag.value(*position, &bar);
                return Some(WindowAction::Redraw);
            }
            if state.toolbar.drag.is_some() {
                drag::update(state, *position);
                return Some(WindowAction::Redraw);
            }
            if contains(layout.viewport, *position) || contains(layout.viewport, state.pointer) {
                let changed = layout.hit(state.pointer) != layout.hit(*position);
                state.pointer = *position;
                return Some(if changed {
                    WindowAction::Redraw
                } else {
                    WindowAction::None
                });
            }
            return None;
        }
        WindowEvent::PointerButton {
            position,
            button: LEFT_BUTTON,
            pressed,
        } => {
            state.pointer = *position;
            if !pressed && state.toolbar.scrollbar_drag.take().is_some() {
                return Some(WindowAction::Redraw);
            }
            if !pressed && state.toolbar.drag.is_some() && drag::finish(state, *position) {
                return Some(WindowAction::Redraw);
            }
            if *pressed
                && let Some(bar) = &layout.scrollbar
                && contains(bar.track, *position)
            {
                if contains(bar.handle, *position) {
                    state.toolbar.scrollbar_drag =
                        Some(crate::ui::scrollbar::Drag::new(*position, bar));
                } else if position.1 < f64::from(bar.handle.top()) {
                    state.toolbar.scroll = state.toolbar.scroll.saturating_sub(bar.page);
                } else {
                    state.toolbar.scroll = (state.toolbar.scroll + bar.page).min(bar.maximum);
                }
                return Some(WindowAction::Redraw);
            }
            if *pressed {
                state.toolbar.pressed = layout.hit(*position);
                if contains(layout.viewport, *position) {
                    state.search_focus = false;
                }
                if let Some(Hit::Item(profile, index)) = state.toolbar.pressed {
                    state.toolbar.profile = profile;
                    state.toolbar.selected = Some(index);
                    state.toolbar.selected_group = None;
                    let source = if profile == Profile::Compact {
                        compact_source(&layout, index)
                    } else {
                        Source::Bar(profile, index)
                    };
                    state.toolbar.drag = Some(Drag {
                        source,
                        start: *position,
                        target: None,
                        active: false,
                    });
                } else if let Some(Hit::CompactGroup(unit)) = state.toolbar.pressed {
                    state.toolbar.profile = Profile::Compact;
                    state.toolbar.selected = None;
                    state.toolbar.selected_group = Some(unit);
                    state.toolbar.drag = Some(Drag {
                        source: Source::Unit(unit),
                        start: *position,
                        target: None,
                        active: false,
                    });
                } else if let Some(Hit::Add(item)) = state.toolbar.pressed {
                    state.toolbar.drag = Some(Drag {
                        source: Source::Pool(item),
                        start: *position,
                        target: None,
                        active: false,
                    });
                }
            } else if let Some(hit) = state
                .toolbar
                .pressed
                .take()
                .filter(|hit| Some(*hit) == layout.hit(*position))
            {
                activate(state, hit);
            }
            if !contains(layout.viewport, *position) {
                return None;
            }
        }
        WindowEvent::PointerButton {
            position,
            button: RIGHT_BUTTON,
            pressed: true,
        } => {
            state.pointer = *position;
            state.toolbar.keyboard = None;
            match layout.hit(*position) {
                Some(Hit::Item(profile, index)) => {
                    state.toolbar.profile = profile;
                    state.toolbar.selected = Some(index);
                    state.toolbar.selected_group = None;
                }
                Some(Hit::CompactGroup(unit)) => {
                    state.toolbar.profile = Profile::Compact;
                    state.toolbar.selected = None;
                    state.toolbar.selected_group = Some(unit);
                }
                _ => {}
            }
            if !contains(layout.viewport, *position) {
                return None;
            }
        }
        WindowEvent::Scroll { position, delta } if contains(layout.viewport, *position) => {
            state.toolbar.scroll = state
                .toolbar
                .scroll
                .saturating_add_signed((delta.1 * 4.0).round() as isize)
                .min(layout.maximum());
        }
        WindowEvent::Key(input) if !state.search_focus => {
            if input.key == Some(Key::Escape) && state.toolbar.drag.is_some() {
                state.toolbar.cancel();
            } else {
                match input.key {
                    Some(Key::Tab) => {
                        let controls: Vec<_> = layout
                            .controls
                            .iter()
                            .copied()
                            .chain(layout.bars.iter().flat_map(|bar| {
                                bar.cells
                                    .iter()
                                    .enumerate()
                                    .map(|(index, area)| (Hit::Item(bar.profile, index), *area))
                            }))
                            .chain(
                                layout
                                    .available
                                    .iter()
                                    .map(|(item, area)| (Hit::Add(*item), *area)),
                            )
                            .collect();
                        if !controls.is_empty() {
                            let current = state
                                .toolbar
                                .keyboard
                                .and_then(|hit| controls.iter().position(|entry| entry.0 == hit));
                            let next = current.map_or(
                                if input.mods.shift {
                                    controls.len() - 1
                                } else {
                                    0
                                },
                                |index| {
                                    (index
                                        + if input.mods.shift {
                                            controls.len() - 1
                                        } else {
                                            1
                                        })
                                        % controls.len()
                                },
                            );
                            state.toolbar.keyboard = Some(controls[next].0);
                            let area = controls[next].1;
                            let delta = if area.top() < layout.viewport.top() {
                                area.top() - layout.viewport.top()
                            } else {
                                (area.bottom() - layout.viewport.bottom()).max(0.0)
                            };
                            state.toolbar.scroll = state
                                .toolbar
                                .scroll
                                .saturating_add_signed(delta as isize)
                                .min(layout.maximum());
                        }
                    }
                    Some(Key::Enter) if state.toolbar.keyboard.is_some() => {
                        activate(state, state.toolbar.keyboard.unwrap())
                    }
                    Some(Key::Delete) => activate(state, Hit::Remove),
                    Some(Key::Left) if input.mods.alt => activate(state, Hit::Left),
                    Some(Key::Right) if input.mods.alt => activate(state, Hit::Right),
                    Some(Key::PageDown) => {
                        state.toolbar.scroll = (state.toolbar.scroll
                            + layout.viewport.height() as usize)
                            .min(layout.maximum())
                    }
                    Some(Key::PageUp) => {
                        state.toolbar.scroll = state
                            .toolbar
                            .scroll
                            .saturating_sub(layout.viewport.height() as usize)
                    }
                    Some(Key::Home) => state.toolbar.scroll = 0,
                    Some(Key::End) => state.toolbar.scroll = layout.maximum(),
                    _ => return None,
                }
            }
        }
        _ => return None,
    }
    Some(WindowAction::Redraw)
}
