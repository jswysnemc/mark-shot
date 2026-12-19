//! 【截图工具栏】【定位同步】主栏跟随选区下缘，副栏优先避让到右侧，空选区不显示

use crate::{
    editor::{EditorState, dirty::mark_all_dirty},
    ui::{
        panel::{UiPanel, sync_panel_hover, sync_panel_rect},
        toolbar::{Toolbar, ToolbarButton, ToolbarItem},
    },
};
use tiny_skia::Rect;

#[cfg(test)]
mod tests;

/// 【截图工具栏】【状态刷新】按 state 的选区、手势和显示器更新双工具栏；dirty 返回重绘显示器
pub fn update_toolbar(state: &mut EditorState, dirty: &mut u32) {
    update_with_config(state, &crate::config::preferences::current(), dirty);
}

/// 【截图工具栏】【布局刷新】按 config 快照更新 state 的工具栏，dirty 返回受影响的显示器
fn update_with_config(state: &mut EditorState, config: &crate::config::Config, dirty: &mut u32) {
    configure(state, &config.toolbar_layout, false);
    let single = state.fullscreen_scope || state.toolbar.compact.is_some();
    let dock = super::toolbar_docking::prepare(state, config.capture.toolbar_position);
    let docked = dock != crate::config::capture::ToolbarPosition::Selection;
    let monitor = if state.toolbar.user_position.is_some() || docked {
        state.toolbar.monitor_idx
    } else {
        state.input.pointer.monitor_idx
    };
    let side_monitor = if !docked && state.action_toolbar.user_position.is_some() {
        state.action_toolbar.monitor_idx
    } else {
        monitor
    };
    let bounds = state.placements[monitor].size;
    let available = (bounds.0 as f32 - 16.0, bounds.1 as f32 - 16.0);
    let side_bounds = state.placements[side_monitor].size;
    let hidden = state.ui_hidden
        || (!state.image_window.enabled && (state.selection.zone.is_none() || state.tool_active));
    state.toolbar.window_bar = state.image_window.enabled;
    let old_main = state.toolbar.rect();
    let old_main_monitor = state.toolbar.monitor_idx;
    let old_side = state.action_toolbar.rect();
    let old_side_monitor = state.action_toolbar.monitor_idx;
    if state.toolbar.compact.is_some() {
        let mode = crate::editor::filter_edits::current_mode(state);
        if state.toolbar.filter_mode != mode {
            state.toolbar.filter_mode = mode;
            state.toolbar.dirty = true;
        }
    }
    if state.toolbar.marker_shape != state.tool_settings.marker_shape
        || state.toolbar.marker_filled != state.tool_settings.marker_filled
    {
        state.toolbar.marker_shape = state.tool_settings.marker_shape;
        state.toolbar.marker_filled = state.tool_settings.marker_filled;
        state.toolbar.dirty = true;
    }
    let main_layout = if state.image_window.enabled {
        state.toolbar.orientation = crate::ui::toolbar::Orientation::Horizontal;
        state.toolbar.arrange((100_000.0, available.1))
    } else {
        state.toolbar.arrange(available)
    };
    let side_layout = state
        .action_toolbar
        .arrange((side_bounds.0 as f32 - 16.0, side_bounds.1 as f32 - 16.0));
    let selection = state.selection.zone.and_then(|rect| {
        state
            .canvas_local_rect(rect, monitor)
            .and_then(|rect| rect.intersect(&state.placements[monitor].rect()?))
    });
    let dock_positions = docked.then(|| {
        super::toolbar_docking::positions(
            dock,
            (bounds.0 as f32, bounds.1 as f32),
            state.toolbar.size,
            (!single).then_some(state.action_toolbar.size),
        )
    });
    let main_position = if state.image_window.enabled {
        super::super::image_window::layout::toolbar_position()
    } else {
        dock_positions
            .map(|positions| positions.0)
            .or(state.toolbar.user_position)
            .unwrap_or_else(|| {
                if state.fullscreen_scope && state.file_canvas.is_some() {
                    return ((bounds.0 as f32 - state.toolbar.size.0) / 2.0, 12.0);
                }
                let rect = selection.unwrap_or_else(|| {
                    Rect::from_xywh(0.0, 0.0, bounds.0 as f32, bounds.1 as f32).unwrap()
                });
                main_position(state, monitor, rect, state.toolbar.size, bounds)
            })
    };
    let hide_main = hidden || (state.toolbar.compact.is_some() && state.toolbar.items.is_empty());
    place(
        &mut state.toolbar,
        monitor,
        main_position,
        bounds,
        hide_main,
    );
    let side_position = if single {
        state.action_toolbar.position
    } else {
        dock_positions
            .map(|positions| positions.1)
            .or(state.action_toolbar.user_position)
            .unwrap_or_else(|| {
                let rect = selection.unwrap_or_else(|| {
                    Rect::from_xywh(0.0, 0.0, bounds.0 as f32, bounds.1 as f32).unwrap()
                });
                side_position(
                    state,
                    side_monitor,
                    rect,
                    state.toolbar.rect(),
                    state.action_toolbar.size,
                    (side_bounds.0 as f32, side_bounds.1 as f32),
                )
            })
    };
    place(
        &mut state.action_toolbar,
        side_monitor,
        side_position,
        side_bounds,
        hidden || single,
    );
    let history = History::new(state);
    let busy = state.ann_drag.is_some()
        || state.input.mouse_down
        || state.upload.busy()
        || state.selection_translation.busy();
    let translating = state.selection_translation.session.is_some()
        || state.selection_translation.popup.is_some();
    for toolbar in [&mut state.toolbar, &mut state.action_toolbar] {
        if toolbar.translating != translating {
            toolbar.translating = translating;
            toolbar.dirty = true;
        }
    }
    disable(&mut state.toolbar, &history, busy);
    disable(&mut state.action_toolbar, &history, busy);
    super::toolbar_menu::sync(state, busy, dirty);
    let main_changed = main_layout || state.toolbar.dirty;
    let side_changed = side_layout || state.action_toolbar.dirty;
    sync_panel_rect(
        &mut state.toolbar,
        old_main,
        old_main_monitor,
        main_changed,
        &mut state.damage_rects,
        dirty,
    );
    sync_panel_rect(
        &mut state.action_toolbar,
        old_side,
        old_side_monitor,
        side_changed,
        &mut state.damage_rects,
        dirty,
    );
    for toolbar in [&mut state.toolbar, &mut state.action_toolbar] {
        let hovered = if toolbar.monitor_idx == state.input.pointer.monitor_idx {
            toolbar.hit_test(state.input.pointer.local).1
        } else {
            None
        };
        sync_panel_hover(toolbar, hovered, &mut state.damage_rects, dirty);
    }
    if main_layout || side_layout {
        mark_all_dirty(dirty, state.placements.len());
    }
}

/// 【工具栏配置】【会话同步】按 config 应用 state 当前场景按钮，reset 清除旧位置并应用方向，不修改标注
pub(crate) fn configure(
    state: &mut EditorState,
    config: &crate::config::toolbar_layout::ToolbarLayout,
    reset: bool,
) {
    use crate::config::toolbar_layout::{Profile, Variant};
    let compact = config.variant == Variant::Compact;
    let history = History::new(state);
    let profile = if state.fullscreen_scope || compact {
        Profile::Fullscreen
    } else {
        Profile::Main
    };
    for (toolbar, profile) in [
        (&mut state.toolbar, profile),
        (&mut state.action_toolbar, Profile::Actions),
    ] {
        let items = if state.image_window.enabled && profile == Profile::Fullscreen {
            super::super::image_window::layout::toolbar_items(config)
        } else {
            let source = if compact && profile == Profile::Fullscreen {
                std::borrow::Cow::Owned(config.compact_items())
            } else {
                profile.items(config)
            };
            source
                .iter()
                .copied()
                .filter(|item| {
                    let allow_recording = !matches!(
                        item,
                        ToolbarItem::Button(ToolbarButton::Tool(crate::tools::Tool::Recording))
                    ) || (state.capture_start.recording_controls
                        && state.file_canvas.is_none());
                    let allow_windowless = !state.windowless
                        || !matches!(
                            item,
                            ToolbarItem::Button(ToolbarButton::Scope | ToolbarButton::Scroll)
                        );
                    let allow_scroll = !state.frozen_history
                        || *item != ToolbarItem::Button(ToolbarButton::Scroll);
                    allow_recording && allow_windowless && allow_scroll
                })
                .collect::<Vec<_>>()
        };
        // 1. 【简洁工具栏】【可用按钮】先按截图场景过滤，再折叠两栏，历史变化不重置拖动位置
        let grouped = compact && profile != Profile::Actions;
        let switched = toolbar.compact.is_some() != grouped || toolbar.profile != profile;
        let changed = if grouped {
            let mut items = items;
            items.retain(|item| {
                history.enabled(*item)
                    && !(state.file_canvas.is_some()
                        && *item == ToolbarItem::Button(ToolbarButton::Scroll))
            });
            toolbar.set_compact(items)
        } else if switched || toolbar.items != items {
            toolbar.compact = None;
            toolbar.items = items;
            true
        } else {
            false
        };
        if changed || switched || reset {
            toolbar.profile = profile;
            if !grouped || switched || reset {
                toolbar.orientation = if profile.vertical(config) {
                    crate::ui::toolbar::Orientation::Vertical
                } else {
                    crate::ui::toolbar::Orientation::Horizontal
                };
                toolbar.user_position = None;
            }
            toolbar.selected = toolbar.button_index(ToolbarButton::Tool(state.selected_tool));
            toolbar.hovered = None;
            toolbar.disabled.clear();
            if reset {
                toolbar.dock_override = None;
                toolbar.dock_monitor = None;
            }
            toolbar.drawn_look = None;
            toolbar.dirty = true;
        }
        toolbar.sync_compact_tool(state.selected_tool);
    }
}

struct History {
    undo: bool,
    redo: bool,
    clear: bool,
}

impl History {
    /// 【截图工具栏】【历史状态】按 state 返回当前可以执行的编辑操作
    fn new(state: &EditorState) -> Self {
        Self {
            undo: !state.undo_stack.is_empty() || state.pending.is_some(),
            redo: !state.redo_stack.is_empty(),
            clear: !state.annotations.is_empty()
                || state.text_session.is_some()
                || state.pending.is_some(),
        }
    }

    /// 【截图工具栏】【历史可用性】按 item 返回操作是否可用，其他按钮不受历史影响
    fn enabled(&self, item: ToolbarItem) -> bool {
        match item {
            ToolbarItem::Button(ToolbarButton::Undo) => self.undo,
            ToolbarItem::Button(ToolbarButton::Redo) => self.redo,
            ToolbarItem::Button(ToolbarButton::Clear) => self.clear,
            _ => true,
        }
    }
}

/// 【截图工具栏】【可用状态】按 history 和 busy 更新 toolbar 禁用索引，无返回值
fn disable(toolbar: &mut Toolbar, history: &History, busy: bool) {
    let disabled = toolbar
        .items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| (busy || !history.enabled(*item)).then_some(index))
        .collect::<Vec<_>>();
    if toolbar.disabled != disabled {
        toolbar.disabled = disabled;
        toolbar.dirty = true;
    }
}

/// 【截图工具栏】【位置设置】按 bounds 限制 toolbar 的 position，更新 monitor 和 hidden，无返回值
fn place(
    toolbar: &mut Toolbar,
    monitor: usize,
    position: (f32, f32),
    bounds: (i32, i32),
    hidden: bool,
) {
    // 1. 【截图工具栏】【边界收敛】手动放置后尺寸仍可能变化，按本栏显示器重新限制整个矩形
    let inset = if toolbar.window_bar {
        crate::ui::image_window::layout::BAR_INSET
    } else {
        8.0
    };
    let vertical_inset = if toolbar.window_bar { 0.0 } else { inset };
    let position = (
        position
            .0
            .clamp(inset, (bounds.0 as f32 - toolbar.size.0 - inset).max(inset)),
        position.1.clamp(
            vertical_inset,
            (bounds.1 as f32 - toolbar.size.1 - vertical_inset).max(vertical_inset),
        ),
    );
    if toolbar.user_position.is_some() {
        toolbar.user_position = Some(position);
    }
    if toolbar.monitor_idx != monitor
        || toolbar.position != position
        || toolbar.interferes != hidden
    {
        toolbar.dirty = true;
    }
    toolbar.monitor_idx = monitor;
    toolbar.position = position;
    toolbar.render_pos = position;
    toolbar.interferes = hidden;
    // 1. 【截图工具栏】【显隐一致】原版选区完成才显示，隐藏时不留可命中的透明按钮
    toolbar.opacity = if hidden { 0.0 } else { 1.0 };
}

/// 【截图工具栏】【主栏避让】按 selection 与场景标注优先选择选区下、上、右、左外侧，无外侧空间时在内部避开标注
fn main_position(
    state: &EditorState,
    monitor: usize,
    selection: Rect,
    size: (f32, f32),
    bounds: (i32, i32),
) -> (f32, f32) {
    use super::avoidance::{self, CollectOptions, Weights};
    let screen = Rect::from_xywh(0.0, 0.0, bounds.0 as f32, bounds.1 as f32).unwrap();
    let scene = avoidance::collect(
        state,
        monitor,
        CollectOptions {
            exclude_toolbar: true,
            exclude_action_toolbar: true,
            exclude_settings: true,
            exclude_selection_size: true,
            exclude_popovers: true,
            exclude_translation: true,
            include_pointer: false,
            pointer_radius: 0.0,
        },
    );
    let clamp = |x: f32, y: f32| {
        Rect::from_xywh(
            x.clamp(8.0, (bounds.0 as f32 - size.0 - 8.0).max(8.0)),
            y.clamp(8.0, (bounds.1 as f32 - size.1 - 8.0).max(8.0)),
            size.0.max(1.0),
            size.1.max(1.0),
        )
    };
    let center_x = selection.left() + selection.width() / 2.0 - size.0 / 2.0;
    let center_y = selection.top() + selection.height() / 2.0 - size.1 / 2.0;
    let below_y = selection.bottom() + 8.0;
    let above_y = selection.top() - size.1 - 8.0;
    let right_x = selection.right() + 8.0;
    let left_x = selection.left() - size.0 - 8.0;

    // 1. 【截图工具栏】【外侧优先】优先选区下方与上方，纵贯全屏时扩展至选区右侧与左侧外侧
    let mut candidates = Vec::new();
    for (x, y) in [
        (center_x, below_y),
        (center_x, above_y),
        (selection.left(), below_y),
        (selection.right() - size.0, below_y),
        (selection.left(), above_y),
        (selection.right() - size.0, above_y),
        (right_x, center_y),
        (right_x, selection.top()),
        (right_x, selection.bottom() - size.1),
        (left_x, center_y),
        (left_x, selection.top()),
        (left_x, selection.bottom() - size.1),
    ] {
        if let Some(raw) = Rect::from_xywh(x, y, size.0.max(1.0), size.1.max(1.0)) {
            let clamped = avoidance::clamp_rect(raw, screen, 8.0);
            if clamped.intersect(&selection).is_none() {
                candidates.push(clamped);
            }
        }
    }
    // 2. 【截图工具栏】【内部回退】无外侧空间时依次评估顶部与底部等内缘位置，尽量避开标注与文字编辑框
    for (x, y) in [
        (center_x, 8.0),
        (center_x, bounds.1 as f32 - size.1 - 8.0),
        (8.0, 8.0),
        (bounds.0 as f32 - size.0 - 8.0, 8.0),
        (8.0, bounds.1 as f32 - size.1 - 8.0),
        (
            bounds.0 as f32 - size.0 - 8.0,
            bounds.1 as f32 - size.1 - 8.0,
        ),
    ] {
        if let Some(rect) = clamp(x, y) {
            candidates.push(rect);
        }
    }
    let chosen = avoidance::best_candidate(candidates, &scene, Weights::default());
    chosen.map_or((8.0, 8.0), |rect| (rect.left(), rect.top()))
}

/// 【截图工具栏】【副栏避让】按 selection、main、size 和 bounds 返回右/左/主栏旁/上下外侧优先且避开标注的位置
fn side_position(
    state: &EditorState,
    monitor: usize,
    selection: Rect,
    main: Option<Rect>,
    size: (f32, f32),
    bounds: (f32, f32),
) -> (f32, f32) {
    use super::avoidance::{self, CollectOptions, Weights};
    let screen = Rect::from_xywh(0.0, 0.0, bounds.0, bounds.1).unwrap();
    let scene = avoidance::collect(
        state,
        monitor,
        CollectOptions {
            exclude_toolbar: false,
            exclude_action_toolbar: true,
            exclude_settings: true,
            exclude_selection_size: true,
            exclude_popovers: true,
            exclude_translation: true,
            include_pointer: false,
            pointer_radius: 0.0,
        },
    );
    let clamp = |x: f32, y: f32| {
        avoidance::clamp_rect(
            Rect::from_xywh(x, y, size.0.max(1.0), size.1.max(1.0)).unwrap(),
            screen,
            8.0,
        )
    };
    let center_y = selection.top() + selection.height() / 2.0 - size.1 / 2.0;
    let mut candidates = vec![
        clamp(selection.right() + 8.0, center_y),
        clamp(selection.left() - size.0 - 8.0, center_y),
    ];
    if let Some(main) = main {
        candidates.extend([
            clamp(main.right() + 8.0, main.top()),
            clamp(main.left() - size.0 - 8.0, main.top()),
        ]);
    }
    candidates.extend([
        clamp(selection.right() - size.0, selection.bottom() + 8.0),
        clamp(selection.left(), selection.bottom() + 8.0),
        clamp(selection.right() - size.0, selection.top() - size.1 - 8.0),
        clamp(selection.left(), selection.top() - size.1 - 8.0),
        clamp(bounds.0 - size.0 - 8.0, 8.0),
        clamp(bounds.0 - size.0 - 8.0, bounds.1 - size.1 - 8.0),
        clamp(8.0, 8.0),
        clamp(8.0, bounds.1 - size.1 - 8.0),
    ]);
    let chosen = avoidance::best_candidate(candidates, &scene, Weights::default());
    chosen.map_or((8.0, 8.0), |rect| (rect.left(), rect.top()))
}
