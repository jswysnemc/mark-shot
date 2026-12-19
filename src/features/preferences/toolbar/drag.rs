//! 【工具栏设置】【跨栏拖动】统一工具池、主栏和侧栏的拖动预览与一次性提交

use super::super::window::{Preferences, contains};
use super::{compact::Plan, input, layout::Layout};
use crate::{
    config::toolbar_layout::{Profile, ToolbarLayout, Variant},
    ui::toolbar::ToolbarItem,
};
use tiny_skia::Rect;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Source {
    Pool(ToolbarItem),
    Bar(Profile, usize),
    Unit(usize),
    Member(usize, usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Target {
    Bar(Profile, usize),
    Pool,
    Unit(usize),
    Member { unit: usize, index: usize },
}

pub(in crate::features::preferences) struct Drag {
    pub(super) source: Source,
    pub(super) start: (f64, f64),
    pub(super) target: Option<Target>,
    pub active: bool,
}

impl Drag {
    /// 【工具栏设置】【拖动项目】从 config 读取 source 对应项目，返回按钮或分隔线
    pub fn item(&self, config: &ToolbarLayout) -> ToolbarItem {
        match self.source {
            Source::Pool(item) => item,
            Source::Bar(profile, index) => profile
                .items(config)
                .get(index)
                .copied()
                .unwrap_or(ToolbarItem::Seperator),
            Source::Unit(unit) => Plan::from_config(config)
                .units
                .get(unit)
                .and_then(|unit| unit.buttons.first().copied())
                .map(ToolbarItem::Button)
                .unwrap_or(ToolbarItem::Seperator),
            Source::Member(unit, member) => Plan::from_config(config)
                .units
                .get(unit)
                .and_then(|unit| unit.buttons.get(member).copied())
                .map(ToolbarItem::Button)
                .unwrap_or(ToolbarItem::Seperator),
        }
    }
}

/// 【工具栏设置】【栏内编辑】按 profile 返回 config 的可修改项目，图片场景沿用主栏
pub(super) fn items(config: &mut ToolbarLayout, profile: Profile) -> &mut Vec<ToolbarItem> {
    if profile == Profile::Compact {
        if config
            .compact
            .as_ref()
            .is_none_or(|items| items.contains(&ToolbarItem::Seperator))
        {
            let items = config.compact_items();
            config.compact = Some(items);
        }
        return config.compact.as_mut().expect("compact items initialized");
    }
    match profile {
        Profile::Actions => &mut config.actions,
        _ => &mut config.main,
    }
}

/// 【工具栏设置】【避让位置】按 state 与 layout 返回各原始项目的目标矩形，拖动项目由浮动预览绘制
pub(super) fn positions(state: &Preferences, layout: &Layout) -> Vec<(Profile, usize, Rect)> {
    let drag = state.toolbar.drag.as_ref().filter(|drag| drag.active);
    let mut positions = Vec::new();
    for bar in &layout.bars {
        if bar.compact.is_some() {
            positions.extend(
                bar.cells
                    .iter()
                    .enumerate()
                    .map(|(index, cell)| (bar.profile, index, *cell)),
            );
            continue;
        }
        positions.extend((0..bar.cells.len()).map(|index| {
            let mut slot = index;
            if let Some(drag) = drag {
                if let Source::Bar(profile, source) = drag.source
                    && profile == bar.profile
                    && index > source
                {
                    slot -= 1;
                }
                if let Some(Target::Bar(profile, target)) = drag.target
                    && profile == bar.profile
                    && slot >= target
                {
                    slot += 1;
                }
            }
            (bar.profile, index, bar.slot(slot))
        }));
    }
    positions
}

/// 【工具栏设置】【拖动更新】按 position 更新 state 的目标位置并启动避让动画，无返回值
pub(super) fn update(state: &mut Preferences, position: (f64, f64)) {
    let old = positions(state, &Layout::new(state));
    let layout = Layout::new(state);
    let Some(drag) = &mut state.toolbar.drag else {
        return;
    };
    drag.active |= (position.0 - drag.start.0).hypot(position.1 - drag.start.1) >= 4.0;
    let pool = contains(layout.viewport, position) && contains(layout.pool, position);
    if layout.bars.iter().any(|bar| bar.compact.is_some()) {
        drag.target = match drag.source {
            Source::Member(unit, _) => {
                if pool {
                    Some(Target::Pool)
                } else {
                    layout
                        .compact_member_insertion(unit, position)
                        .map(|index| Target::Member { unit, index })
                }
            }
            Source::Unit(_) | Source::Pool(_) => {
                if pool && matches!(drag.source, Source::Unit(_)) {
                    Some(Target::Pool)
                } else {
                    layout.compact_unit_insertion(position).map(Target::Unit)
                }
            }
            Source::Bar(_, _) => None,
        };
    } else {
        drag.target = layout
            .bars
            .iter()
            .find_map(|bar| {
                let profile = bar.profile;
                layout.insertion(profile, position).map(|index| {
                    let index = if let Source::Bar(source, original) = drag.source {
                        index.saturating_sub(usize::from(source == profile && original < index))
                    } else {
                        index
                    };
                    Target::Bar(profile, index)
                })
            })
            .or_else(|| pool.then_some(Target::Pool));
    }
    state.pointer = position;
    let next = positions(state, &Layout::new(state));
    state.toolbar.animation.retarget(&old, next);
}

/// 【工具栏设置】【释放提交】完成 state 的当前拖动，返回是否实际拖动；范围外取消且不改写配置
pub(super) fn finish(state: &mut Preferences, position: (f64, f64)) -> bool {
    update(state, position);
    let Some(drag) = state.toolbar.drag.take() else {
        return false;
    };
    state.toolbar.animation = Default::default();
    if !drag.active {
        return false;
    }
    state.toolbar.pressed = None;
    let Some(target) = drag.target else {
        return true;
    };
    if state.toolbar.config.variant == Variant::Compact {
        return finish_compact(state, drag.source, target);
    }
    if matches!((drag.source, target), (Source::Pool(_), Target::Pool)) {
        return true;
    }
    let item = drag.item(&state.toolbar.config);
    let mut config = state.toolbar.config.clone();
    if let Source::Bar(profile, index) = drag.source {
        items(&mut config, profile).remove(index);
    }
    let previous_profile = state.toolbar.profile;
    let selected = match target {
        Target::Pool => None,
        Target::Bar(profile, index) => {
            let entries = items(&mut config, profile);
            if item != ToolbarItem::Seperator && entries.contains(&item) {
                return true;
            }
            let index = index.min(entries.len());
            entries.insert(index, item);
            state.toolbar.profile = profile;
            Some(index)
        }
        Target::Unit(_) | Target::Member { .. } => return true,
    };
    if !input::save_layout(state, config, selected) {
        state.toolbar.profile = previous_profile;
    }
    true
}

/// 【工具栏设置】【简洁提交】按拖放来源与目标一次性更新简洁分组计划，返回是否实际写入
fn finish_compact(state: &mut Preferences, source: Source, target: Target) -> bool {
    let plan = Plan::from_config(&state.toolbar.config);
    match (source, target) {
        (Source::Pool(_item), Target::Pool) => true,
        (Source::Pool(item), Target::Unit(index)) => {
            let ToolbarItem::Button(button) = item else {
                return true;
            };
            if plan.flat_buttons().contains(&button) {
                return true;
            }
            let new_plan = plan.add(button, index);
            let selected = new_plan.find_flat(button);
            input::save_compact(state, new_plan, selected, None);
            true
        }
        (Source::Unit(unit), Target::Pool) => {
            let Some(entry) = plan.units.get(unit) else {
                return true;
            };
            let group = entry.shows_group().then_some(entry.group).flatten();
            let button = entry.buttons.first().copied();
            let new_plan = plan.remove_unit(unit);
            let (selected, selected_group) = match group {
                Some(group) => (None, new_plan.find_group(group)),
                None => (button.and_then(|button| new_plan.find_flat(button)), None),
            };
            input::save_compact(state, new_plan, selected, selected_group);
            true
        }
        (Source::Unit(unit), Target::Unit(index)) => {
            let Some(entry) = plan.units.get(unit) else {
                return true;
            };
            let group = entry.shows_group().then_some(entry.group).flatten();
            let button = entry.buttons.first().copied();
            let target = if index > unit { index - 1 } else { index };
            let new_plan = plan.move_unit(unit, target);
            let (selected, selected_group) = match group {
                Some(group) => (None, new_plan.find_group(group)),
                None => (button.and_then(|button| new_plan.find_flat(button)), None),
            };
            input::save_compact(state, new_plan, selected, selected_group);
            true
        }
        (Source::Member(unit, member), Target::Pool) => {
            let Some(entry) = plan.units.get(unit) else {
                return true;
            };
            let Some(button) = entry.buttons.get(member).copied() else {
                return true;
            };
            let flat = plan.find_flat(button);
            let new_plan = plan.remove_flat(flat.unwrap_or(0));
            let selected = new_plan.find_flat(button);
            input::save_compact(state, new_plan, selected, None);
            true
        }
        (
            Source::Member(unit, member),
            Target::Member {
                unit: target_unit,
                index,
            },
        ) if unit == target_unit => {
            let Some(entry) = plan.units.get(unit) else {
                return true;
            };
            let Some(button) = entry.buttons.get(member).copied() else {
                return true;
            };
            let target = if index > member { index - 1 } else { index };
            let new_plan = plan.move_member(unit, member, target);
            let selected = new_plan.find_flat(button);
            input::save_compact(state, new_plan, selected, None);
            true
        }
        _ => true,
    }
}
