//! 【简洁工具栏】【菜单交互】弹层持有完整点击，关闭后再交付原工具栏动作

use super::avoidance;
use crate::{
    app::input::pointer_policy,
    editor::{EditorState, dirty::apply_damage_rects, filter_edits},
    keys::{Chord, Key},
    renderer::Painter,
    types::MouseButton,
    ui::{
        choice_popover::ChoiceEvent,
        panel::{UiPanel, emit_panel_damage, sync_panel_hover},
        toolbar::{
            Orientation, ToolbarItem,
            menu::{Entry, Menu},
        },
    },
};
use tiny_skia::Rect;

#[derive(Default)]
pub(crate) struct State {
    pub menu: Option<Menu>,
    release: Option<MouseButton>,
}

/// 【简洁工具栏】【局部重绘】登记 state 当前菜单的屏幕区域，dirty 返回对应显示器
fn damage(state: &mut EditorState, dirty: &mut u32) {
    if let Some(menu) = &state.toolbar_menu.menu
        && let Some(rect) = menu.panel.rect()
    {
        emit_panel_damage(rect, menu.panel.monitor_idx, &mut state.damage_rects, dirty);
    }
}

/// 【简洁工具栏】【菜单关闭】清除 state 菜单并恢复下层画布，dirty 返回重绘范围
pub(crate) fn close(state: &mut EditorState, dirty: &mut u32) {
    if state.toolbar_menu.menu.is_none() {
        return;
    }
    damage(state, dirty);
    state.toolbar_menu.menu = None;
    let point = &state.input.pointer;
    let hover = (point.monitor_idx == state.toolbar.monitor_idx)
        .then(|| state.toolbar.hit_test(point.local).1)
        .flatten();
    sync_panel_hover(&mut state.toolbar, hover, &mut state.damage_rects, dirty);
}

/// 【简洁工具栏】【按钮锚点】按 state 和 index 返回显示器本地按钮矩形
fn anchor(state: &EditorState, index: usize) -> Option<Rect> {
    let bar = state.toolbar.rect()?;
    let cell = state.toolbar.cell(index)?;
    Rect::from_xywh(
        bar.x() + cell.x(),
        bar.y() + cell.y(),
        cell.width(),
        cell.height(),
    )
}

/// 【简洁工具栏】【状态同步】按 state 和 busy 关闭已失去锚点或不可用的菜单，dirty 返回重绘范围
pub(crate) fn sync(state: &mut EditorState, busy: bool, dirty: &mut u32) {
    let Some(menu) = &state.toolbar_menu.menu else {
        return;
    };
    if busy
        || state.toolbar.monitor_idx != menu.panel.monitor_idx
        || state.toolbar.dropdown(menu.index).is_none()
        || anchor(state, menu.index) != Some(menu.anchor)
        || state.placements[menu.panel.monitor_idx]
            .rect()
            .is_none_or(|bounds| {
                menu.panel
                    .rect()
                    .is_none_or(|rect| bounds.intersect(&rect) != Some(rect))
            })
    {
        close(state, dirty);
    }
}

/// 【简洁工具栏】【展开菜单】按 state 中 index 的实际按钮位置选择可用空间，dirty 返回绘制范围
pub(crate) fn open(state: &mut EditorState, index: usize, dirty: &mut u32) {
    let Some(group) = state.toolbar.dropdown(index) else {
        return;
    };
    let Some(anchor) = anchor(state, index) else {
        return;
    };
    let ToolbarItem::Button(current) = state.toolbar.items[index] else {
        return;
    };
    let monitor = state.toolbar.monitor_idx;
    let Some(screen) = state.placements[monitor].rect() else {
        return;
    };
    // 1. 【简洁工具栏】【屏幕适配】网格高度不足时优先滚动到当前工具
    let mut menu = Menu::new(
        group,
        current,
        state.tool_settings.marker_shape,
        filter_edits::current_mode(state),
        monitor,
        anchor,
    );
    let horizontal = state.toolbar.orientation == Orientation::Horizontal;
    let mut available = (screen.width() - 16.0, screen.height() - 16.0);
    if let Some(bar) = state.toolbar.rect() {
        if horizontal {
            let height = bar.top().max(screen.height() - bar.bottom()) - 18.0;
            if height >= 120.0 {
                available.1 = height;
            }
        } else {
            let width = bar.left().max(screen.width() - bar.right()) - 18.0;
            if width >= 120.0 {
                available.0 = width;
            }
        }
    }
    menu.resize(available);
    let panel = &mut menu.panel;
    // 2. 【简洁工具栏】【避让定位】优先靠近按钮，并避开工具栏、属性面板与选区
    let scene = avoidance::collect(
        state,
        monitor,
        avoidance::CollectOptions::ui_and_annotations(),
    );
    let align_x = anchor.x() + (anchor.width() - panel.size().0) / 2.0;
    let mut candidates = avoidance::anchored_sides(
        anchor,
        align_x,
        panel.size(),
        10.0,
        screen,
        8.0,
        scene.selection,
        horizontal,
    );
    // 3. 【简洁工具栏】【属性避让】停靠边缘时增加跨过相邻属性栏的居中候选，避免盖住参数
    if state.settings_panel.monitor_idx == monitor
        && let Some(properties) = state.settings_panel.rect()
        && let Some(bar) = state.toolbar.rect()
        && bar
            .outset(16.0, 16.0)
            .is_some_and(|near| near.intersect(&properties).is_some())
        && let Some(outer) = bar.join(&properties)
    {
        let (w, h) = panel.size();
        let y = anchor.y() + (anchor.height() - h) / 2.0;
        let positions = if horizontal {
            [
                (align_x, outer.bottom() + 6.0),
                (align_x, outer.top() - h - 6.0),
            ]
        } else {
            [(outer.right() + 6.0, y), (outer.left() - w - 6.0, y)]
        };
        candidates.extend(positions.into_iter().filter_map(|(x, y)| {
            let rect = avoidance::clamp_rect(Rect::from_xywh(x, y, w, h)?, screen, 8.0);
            rect.intersect(&outer).is_none().then_some(rect)
        }));
    }
    let Some(rect) = avoidance::best_candidate(candidates, &scene, Default::default()) else {
        return;
    };
    panel.position = (rect.x(), rect.y());
    panel.render_pos = panel.position;
    state.toolbar_menu.menu = Some(menu);
    damage(state, dirty);
}

/// 【简洁工具栏】【提交选择】在 state 中应用 index 选项，dirty 返回菜单与业务动作产生的重绘
fn choose(state: &mut EditorState, index: usize, dirty: &mut u32) {
    let Some(menu) = &state.toolbar_menu.menu else {
        return;
    };
    let Some(&entry) = menu.entries.get(index) else {
        return;
    };
    let enabled = state
        .toolbar
        .dropdown(menu.index)
        .is_some_and(|group| group.buttons.contains(&entry.button()))
        && !state.toolbar.disabled.contains(&menu.index);
    close(state, dirty);
    if !enabled {
        return;
    }
    // 1. 【简洁工具栏】【滤镜切换】选中已有滤镜时保留选择工具及撤销记录，否则进入绘制模式
    if let Entry::Filter(mode) = entry {
        if !filter_edits::available(state) {
            pointer_policy::execute(state, entry.button(), dirty);
        }
        filter_edits::set_mode(state, mode, dirty);
        crate::app::input::refresh_panels(state, dirty);
        return;
    }
    // 2. 【简洁工具栏】【形状默认值】仅设置下一次绘制的图形，不修改已完成标注
    if let Entry::Shape(shape) = entry {
        state.tool_settings.marker_shape = shape;
    }
    pointer_policy::execute(state, entry.button(), dirty);
}

/// 【简洁工具栏】【悬停反馈】按 state 当前屏幕指针更新菜单，dirty 返回变化范围，返回是否占用输入
pub(crate) fn pointer(state: &mut EditorState, dirty: &mut u32) -> bool {
    let Some(menu) = &mut state.toolbar_menu.menu else {
        return false;
    };
    let point = &state.input.pointer;
    let hovered = (menu.panel.monitor_idx == point.monitor_idx)
        .then(|| menu.panel.item_at(point.local))
        .flatten();
    if menu.panel.hovered != hovered {
        menu.panel.hovered = hovered;
        damage(state, dirty);
    }
    true
}

/// 【简洁工具栏】【指针点击】在 state 中处理 button 的 pressed 状态，dirty 返回重绘，返回是否阻止画布输入
pub(crate) fn button(
    state: &mut EditorState,
    button: MouseButton,
    pressed: bool,
    dirty: &mut u32,
) -> bool {
    if !pressed && state.toolbar_menu.release == Some(button) {
        state.toolbar_menu.release = None;
        return true;
    }
    let Some(menu) = &mut state.toolbar_menu.menu else {
        return false;
    };
    let point = &state.input.pointer;
    let inside = menu.panel.monitor_idx == point.monitor_idx && menu.panel.hit_test(point.local);
    if pressed && (!inside || button != MouseButton::Left) {
        // 1. 【简洁工具栏】【外部点击】点击另一组时直接交给该按钮，其余外部点击只收起菜单
        let switch = button == MouseButton::Left
            && !inside
            && point.monitor_idx == state.toolbar.monitor_idx
            && state.toolbar.hit_test(point.local).1.is_some_and(|index| {
                index != menu.index || !state.toolbar.menu_hit(index, point.local)
            });
        close(state, dirty);
        if switch {
            return false;
        }
        state.toolbar_menu.release = Some(button);
    } else if button == MouseButton::Left {
        let hit = menu.panel.item_at(point.local).filter(|_| inside);
        if pressed {
            menu.pressed = hit;
        } else if let Some(index) = menu.pressed.take().filter(|index| Some(*index) == hit) {
            choose(state, index, dirty);
        }
    }
    apply_damage_rects(state, dirty);
    true
}

/// 【简洁工具栏】【键盘导航】按 chord 操作 state 的菜单，dirty 返回重绘，返回是否消费按键
pub(crate) fn key(state: &mut EditorState, chord: Option<Chord>, dirty: &mut u32) -> bool {
    let Some(menu) = &mut state.toolbar_menu.menu else {
        return false;
    };
    let Some(chord) = chord else { return true };
    // 1. 【简洁工具栏】【键盘确认】更多菜单没有默认动作，先聚焦第一项，避免直接执行清除
    let key = if matches!(chord.key, Key::Enter | Key::Space)
        && menu.panel.active.is_none()
        && menu.panel.hovered.is_none()
    {
        Key::Home
    } else {
        chord.key
    };
    match menu.panel.key(key, chord.mods.shift) {
        Some(ChoiceEvent::Selected(index)) => choose(state, index, dirty),
        Some(ChoiceEvent::Close) => close(state, dirty),
        Some(ChoiceEvent::Changed | ChoiceEvent::Unchanged) => damage(state, dirty),
        None => {
            close(state, dirty);
            return false;
        }
    }
    apply_damage_rects(state, dirty);
    true
}

/// 【简洁工具栏】【滚轮导航】按 delta 滚动 state 菜单，dirty 返回损坏，返回是否阻止画布缩放
pub(crate) fn scroll(state: &mut EditorState, delta: f32, dirty: &mut u32) -> bool {
    let Some(menu) = &mut state.toolbar_menu.menu else {
        return false;
    };
    if menu.panel.monitor_idx == state.input.pointer.monitor_idx
        && menu.panel.hit_test(state.input.pointer.local)
        && menu.panel.scroll(-delta)
    {
        damage(state, dirty);
        pointer(state, dirty);
    }
    true
}

/// 【简洁工具栏】【叠加绘制】按 monitor 和 dirty 绘制 state 菜单，保持位于图片窗口与属性面板上方
pub(crate) fn draw(state: &mut EditorState, monitor: usize, dirty: Option<Rect>) {
    let Some(menu) = state
        .toolbar_menu
        .menu
        .as_mut()
        .filter(|menu| menu.panel.monitor_idx == monitor)
    else {
        return;
    };
    let mut painter = Painter::new(&mut state.canvas[monitor])
        .with_scale(state.placements[monitor].scale)
        .with_icons(&state.icons_cache)
        .with_text(&mut state.text.font_system, &mut state.text.swash_cache);
    menu.draw(&mut painter, dirty);
}
