//! 【工具栏设置】【内容绘制】同时展示主栏与侧栏，仅为选中项目显示移除操作

use super::super::{shortcuts, widgets, window::Preferences};
use super::layout::{Bar, Hit, Layout, rect};
use crate::{
    renderer::{Painter, text::TextStyle},
    theme::window::Palette,
    ui::{
        controls,
        toolbar::{ToolbarItem, catalog, compact::Group, icons},
    },
};
use tiny_skia::{Pixmap, Rect};

/// 【工具栏设置】【项目图标】把 item 绘入 painter 的 area，palette 决定图标与分隔线颜色，无返回值
fn icon(painter: &mut Painter<'_>, item: ToolbarItem, area: Rect, palette: Palette) {
    match item {
        ToolbarItem::Button(button) => painter.icon(
            icons::icon(button),
            18.0,
            area.left() + (area.width() - 18.0) / 2.0,
            area.top() + (area.height() - 18.0) / 2.0,
            palette.text,
        ),
        ToolbarItem::Seperator => painter.fill_rounded(
            rect(
                area.left() + area.width() / 2.0,
                area.top() + 8.0,
                1.0,
                area.height() - 16.0,
            ),
            0.5,
            palette.muted,
        ),
    }
}

/// 【工具栏设置】【项目详情】按 state、bar 和扁平索引返回分组、名称和快捷键，越界返回空值
fn item_detail(state: &Preferences, bar: &Bar, index: usize, chinese: bool) -> Option<String> {
    let item = *bar.items.get(index)?;
    let entry = catalog::entry(item);
    let mut name = entry.map_or_else(
        || if chinese { "分隔线" } else { "Separator" }.to_owned(),
        |entry| entry.label(chinese).to_owned(),
    );
    if let Some(layout) = &bar.compact
        && let Some((unit, _)) = layout.plan.locate(index)
        && let Some(group) = layout.plan.units[unit].title(chinese)
    {
        name = format!("{group} · {name}");
    }
    let shortcut = entry
        .and_then(|entry| entry.shortcut())
        .map(|key| shortcuts::text(&state.values, key))
        .filter(|text| !text.is_empty());
    Some(shortcut.map_or_else(|| name.clone(), |shortcut| format!("{name} · {shortcut}")))
}

/// 【工具栏设置】【分组详情】按分组单元和 chinese 返回名称、工具数量与整组移动提示
fn group_detail(entry: &super::compact::Unit, chinese: bool) -> String {
    let title = entry
        .group
        .map(|group| group.label(chinese))
        .unwrap_or(if chinese { "分组" } else { "Group" });
    if chinese {
        format!(
            "{title} · {} 个工具 · 拖动标题调整分组顺序",
            entry.buttons.len()
        )
    } else {
        format!(
            "{title} · {} tools · Drag title to move group",
            entry.buttons.len()
        )
    }
}

/// 【工具栏设置】【工具说明】按 state 和 bar 的悬停或选择项目返回名称及快捷键，否则返回操作提示
pub(super) fn caption(state: &Preferences, bar: &Bar, hover: Option<Hit>) -> String {
    let chinese = state.chinese();
    let compact = bar.compact.is_some();
    let active_profile = state.toolbar.profile == bar.profile;
    // 1. 悬停优先展示目标详情，选中状态不遮挡悬停信息
    if compact
        && active_profile
        && let Some(Hit::CompactGroup(unit)) = hover
        && let Some(entry) = bar
            .compact
            .as_ref()
            .and_then(|layout| layout.plan.units.get(unit))
    {
        return group_detail(entry, chinese);
    }
    if let Some(Hit::Item(profile, index)) = hover
        && profile == bar.profile
        && let Some(detail) = item_detail(state, bar, index, chinese)
    {
        return detail;
    }
    if active_profile && let Some(Hit::Add(ToolbarItem::Button(button))) = hover {
        let entry = catalog::entry(ToolbarItem::Button(button));
        let mut name = entry.map_or_else(String::new, |entry| entry.label(chinese).to_owned());
        if compact && let Some(group) = Group::of(button) {
            name = format!("{} · {name}", group.label(chinese));
        }
        let shortcut = entry
            .and_then(|entry| entry.shortcut())
            .map(|key| shortcuts::text(&state.values, key))
            .filter(|text| !text.is_empty());
        return shortcut.map_or_else(|| name.clone(), |shortcut| format!("{name} · {shortcut}"));
    }
    // 2. 无悬停目标时显示当前选择项或分组详情
    if compact
        && active_profile
        && let Some(unit) = state.toolbar.selected_group
        && let Some(entry) = bar
            .compact
            .as_ref()
            .and_then(|layout| layout.plan.units.get(unit))
    {
        return group_detail(entry, chinese);
    }
    if state.toolbar.profile == bar.profile
        && let Some(index) = state.toolbar.selected
        && let Some(detail) = item_detail(state, bar, index, chinese)
    {
        return detail;
    }
    if compact {
        return match (chinese, active_profile) {
            (true, true) => "拖动组标题调整分组顺序 · 组内拖动排序 · Alt+方向键移动 · Delete 移除",
            (false, true) => {
                "Drag group titles · Drag within group · Alt+arrows · Delete to remove"
            }
            (true, false) => "点击此栏，选择要添加的工具",
            (false, false) => "Select this toolbar to add tools",
        }
        .into();
    }
    match (chinese, active_profile) {
        (true, true) if cfg!(target_os = "macos") => "拖动排序 · ⌥← / ⌥→ 移动 · ⌦ 移除",
        (false, true) if cfg!(target_os = "macos") => {
            "Drag to reorder · ⌥← / ⌥→ to move · ⌦ to remove"
        }
        (true, true) => "拖动排序 · Alt+方向键移动 · Delete 移除",
        (true, false) => "点击此栏，选择要添加的工具",
        (false, true) => "Drag to reorder · Alt+arrows · Delete to remove",
        (false, false) => "Select this toolbar to add tools",
    }
    .into()
}

/// 【工具栏设置】【预览绘制】按 bar、items、selected 和 hover 绘制 painter 中的按钮，palette 提供颜色，无返回值
fn preview(
    painter: &mut Painter<'_>,
    bar: &Bar,
    items: &[ToolbarItem],
    selected: Option<usize>,
    hover: Option<Hit>,
    palette: Palette,
    chinese: bool,
    editor: &super::Editor,
    positions: &[(crate::config::toolbar_layout::Profile, usize, Rect)],
) {
    controls::frame(painter, bar.preview, palette.base, palette.border, 8.0);
    if let Some(layout) = &bar.compact {
        for placement in &layout.units {
            let Some(title) = placement.title else {
                continue;
            };
            let selected =
                editor.profile == bar.profile && editor.selected_group == Some(placement.unit);
            let hovered = hover == Some(Hit::CompactGroup(placement.unit));
            let active = selected || hovered;
            controls::frame(
                painter,
                placement.frame,
                if selected {
                    palette.pressed
                } else {
                    palette.alternate
                },
                if active {
                    palette.accent
                } else {
                    palette.border
                },
                6.0,
            );
            if let Some(text) = layout.plan.units[placement.unit].title(chinese) {
                painter.text(
                    title,
                    text,
                    TextStyle::new(
                        10.0,
                        if active {
                            palette.accent
                        } else {
                            palette.muted
                        },
                    ),
                );
            }
        }
    }
    for (index, item) in items.iter().enumerate() {
        if editor.drag.as_ref().is_some_and(|drag| {
            if !drag.active {
                return false;
            }
            match drag.source {
                super::drag::Source::Bar(profile, source) => {
                    profile == bar.profile && source == index
                }
                super::drag::Source::Member(unit, member) => bar
                    .compact
                    .as_ref()
                    .is_some_and(|layout| layout.plan.locate(index) == Some((unit, member))),
                super::drag::Source::Unit(unit) => bar.compact.as_ref().is_some_and(|layout| {
                    layout
                        .plan
                        .locate(index)
                        .is_some_and(|(candidate, _)| candidate == unit)
                }),
                super::drag::Source::Pool(_) => false,
            }
        }) {
            continue;
        }
        let target = positions
            .iter()
            .find(|entry| entry.0 == bar.profile && entry.1 == index)
            .map_or(bar.cells[index], |entry| entry.2);
        let area = editor.animation.position(bar.profile, index, target);
        let active = selected == Some(index);
        if active || hover == Some(Hit::Item(bar.profile, index)) {
            controls::frame(
                painter,
                area,
                if active {
                    palette.pressed
                } else {
                    palette.alternate
                },
                if active {
                    palette.accent
                } else {
                    palette.border
                },
                5.0,
            );
        }
        icon(painter, *item, area, palette);
    }
}

/// 【工具栏设置】【内容绘制】按 scale 绘制 state 页面到 canvas，仅裁切内容区域，滚动条保持常驻，无返回值
pub(in crate::features::preferences) fn draw(
    state: &mut Preferences,
    canvas: &mut Pixmap,
    scale: f32,
) {
    state.toolbar.prepare();
    let layout = Layout::new(state);
    let chinese = state.chinese();
    let palette = Palette::current();
    let hover = state.toolbar.keyboard.or_else(|| layout.hit(state.pointer));
    let positions = super::drag::positions(state, &layout);
    let shortcut_label = super::shortcuts::label(state);
    let profile = state.toolbar.profile;
    let compact = state.toolbar.config.variant == crate::config::toolbar_layout::Variant::Compact;
    let group_titles = layout
        .bars
        .iter()
        .filter_map(|bar| bar.compact.as_ref())
        .flat_map(|compact| compact.plan.units.iter())
        .filter_map(|unit| unit.group.map(|group| group.label(chinese)))
        .collect::<Vec<_>>()
        .join(" ");
    let captions: Vec<_> = layout
        .bars
        .iter()
        .map(|bar| caption(state, bar, hover))
        .collect();
    let pool_title = if chinese {
        if compact {
            format!("工具池 · 拖入或点击添加到{}", profile.label(true))
        } else {
            format!("工具池 · 拖入任意栏，点击添加到{}", profile.label(true))
        }
    } else {
        format!("Add to {}", profile.label(false))
    };
    let labels = catalog::ENTRIES
        .iter()
        .map(|entry| entry.label(chinese))
        .collect::<Vec<_>>()
        .join(" ");
    crate::fonts::ui_fallback::ensure_text(
        &mut state.fonts,
        &format!(
            "{labels} {} {pool_title} {shortcut_label} {group_titles} 个工具 分组 调整分组顺序 组内拖动排序 拖动组标题 点击继续 主工具栏 侧工具栏 简洁工具栏 恢复默认 移除 分隔线",
            captions.join(" ")
        ),
    );
    let mut painter = Painter::new(canvas)
        .with_scale(scale)
        .with_icons(&state.toolbar.icons)
        .with_text(&mut state.fonts, &mut state.cache);
    painter.clipped(Some(layout.viewport), |painter| {
        for (bar, caption) in layout.bars.iter().zip(&captions) {
            let active = profile == bar.profile;
            controls::frame(
                painter,
                bar.panel,
                palette.base,
                if active {
                    palette.accent
                } else {
                    palette.border
                },
                8.0,
            );
            preview(
                painter,
                bar,
                &bar.items,
                if active { state.toolbar.selected } else { None },
                hover,
                palette,
                chinese,
                &state.toolbar,
                &positions,
            );
            if let Some(drag) = &state.toolbar.drag
                && drag.active
            {
                match drag.target {
                    Some(super::drag::Target::Bar(target_profile, index))
                        if bar.compact.is_none() && target_profile == bar.profile =>
                    {
                        controls::frame(
                            painter,
                            bar.slot(index),
                            palette.pressed,
                            palette.accent,
                            5.0,
                        );
                    }
                    Some(super::drag::Target::Unit(index)) if bar.compact.is_some() => {
                        if let Some(layout) = &bar.compact
                            && !layout.units.is_empty()
                        {
                            let placement = layout
                                .units
                                .get(index)
                                .or_else(|| layout.units.last())
                                .unwrap();
                            let x = if index < layout.units.len() {
                                placement.frame.left() - 3.0
                            } else {
                                placement.frame.right() + 3.0
                            };
                            painter.fill_rounded(
                                rect(x, placement.frame.top(), 2.0, placement.frame.height()),
                                1.0,
                                palette.accent,
                            );
                        }
                    }
                    Some(super::drag::Target::Member { unit, index }) if bar.compact.is_some() => {
                        if let Some(placement) = bar
                            .compact
                            .as_ref()
                            .and_then(|layout| layout.units.get(unit))
                        {
                            let marker = placement
                                .cells
                                .get(index)
                                .map(|cell| rect(cell.left() - 2.0, cell.top(), 2.0, cell.height()))
                                .or_else(|| {
                                    placement.cells.last().map(|cell| {
                                        rect(cell.right() + 1.0, cell.top(), 2.0, cell.height())
                                    })
                                });
                            if let Some(marker) = marker {
                                painter.fill_rounded(marker, 1.0, palette.accent);
                            }
                        }
                    }
                    _ => {}
                }
            }
            let caption = controls::fit_label(painter, caption, 12.0, bar.caption.width());
            painter.text(bar.caption, &caption, TextStyle::new(12.0, palette.muted));
        }
        for (hit, area) in &layout.controls {
            if matches!(hit, Hit::CompactGroup(_)) {
                continue;
            }
            if let Hit::Profile(profile) = hit {
                painter.text(
                    *area,
                    profile.label(chinese),
                    TextStyle::new(12.0, palette.text).weight(cosmic_text::Weight::SEMIBOLD),
                );
                continue;
            }
            let label = match hit {
                Hit::Orientation(profile) => {
                    match (chinese, profile.vertical(&state.toolbar.config)) {
                        (true, true) => "纵向排列",
                        (true, false) => "横向排列",
                        (false, true) => "Vertical",
                        (false, false) => "Horizontal",
                    }
                }
                Hit::Profile(profile) => profile.label(chinese),
                Hit::Reset(_) => {
                    if chinese {
                        "恢复默认"
                    } else {
                        "Reset"
                    }
                }
                Hit::Remove => {
                    if chinese {
                        "移除"
                    } else {
                        "Remove"
                    }
                }
                Hit::Shortcut => &shortcut_label,
                _ => "",
            };
            let enabled = if *hit != Hit::Remove {
                true
            } else if compact {
                layout
                    .bars
                    .iter()
                    .find_map(|bar| bar.compact.as_ref().map(|compact| &compact.plan))
                    .is_some_and(|plan| {
                        let total = plan.flat_buttons().len();
                        if let Some(unit) = state.toolbar.selected_group {
                            plan.units
                                .get(unit)
                                .is_some_and(|entry| total > entry.buttons.len())
                        } else if let Some(flat) = state.toolbar.selected {
                            total > 1 && plan.locate(flat).is_some()
                        } else {
                            false
                        }
                    })
            } else {
                let items = profile.items(&state.toolbar.config);
                state
                    .toolbar
                    .selected
                    .and_then(|index| items.get(index))
                    .is_some_and(|selected| {
                        *selected == ToolbarItem::Seperator
                            || items
                                .iter()
                                .filter(|item| matches!(item, ToolbarItem::Button(_)))
                                .count()
                                > 1
                    })
            };
            widgets::button(
                painter,
                *area,
                label,
                *hit == Hit::Shortcut && state.toolbar.recording.is_some(),
                hover == Some(*hit),
                enabled,
            );
        }
        widgets::panel(painter, layout.pool, &pool_title);
        for (item, area) in &layout.available {
            controls::frame(
                painter,
                *area,
                if hover == Some(Hit::Add(*item)) {
                    palette.pressed
                } else {
                    palette.base
                },
                palette.border,
                6.0,
            );
            icon(
                painter,
                *item,
                rect(area.left() + 6.0, area.top(), 28.0, area.height()),
                palette,
            );
            let title = catalog::entry(*item)
                .map_or(if chinese { "分隔线" } else { "Separator" }, |entry| {
                    entry.label(chinese)
                });
            let title = controls::fit_label(painter, title, 12.0, area.width() - 42.0);
            painter.text(
                rect(
                    area.left() + 38.0,
                    area.top(),
                    area.width() - 42.0,
                    area.height(),
                ),
                &title,
                TextStyle::new(12.0, palette.text),
            );
        }
        if let Some(drag) = &state.toolbar.drag
            && drag.active
        {
            let area = rect(
                state.pointer.0 as f32 - 16.0,
                state.pointer.1 as f32 - 16.0,
                32.0,
                32.0,
            );
            controls::frame(painter, area, palette.base, palette.accent, 5.0);
            icon(painter, drag.item(&state.toolbar.config), area, palette);
        }
    });
    if let Some(bar) = layout.scrollbar {
        painter.fill_rounded(bar.track, 4.0, palette.alternate);
        painter.fill_rounded(bar.handle, 3.0, palette.muted);
    }
}
