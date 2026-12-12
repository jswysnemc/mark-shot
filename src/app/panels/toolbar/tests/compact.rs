//! 【简洁工具栏】【输入回归】使用独立配置快照检查合并、形状网格与点击归属

use super::super::update_with_config;
use super::{editor, items};
use crate::{
    app::input::{handle_key, handle_pointer_button, handle_pointer_move},
    config::{Config, capture::ToolbarPosition, toolbar_layout::Variant},
    editor::EditorState,
    tools::Tool,
    types::{MarkerShape, MouseButton, PointerState},
    ui::{
        panel::UiPanel,
        toolbar::{Integration, ToolbarButton as B, ToolbarItem as Item, menu::Entry},
    },
};
use tiny_skia::Rect;

/// 【简洁工具栏】【测试场景】无参数，返回带选区的编辑器与独立简洁配置
fn scene() -> (EditorState, Config) {
    let mut state = editor();
    state.selection.zone = Rect::from_xywh(100.0, 120.0, 380.0, 240.0);
    let mut config = Config::default();
    config.toolbar_layout.variant = Variant::Compact;
    update_with_config(&mut state, &config, &mut 0);
    (state, config)
}

/// 【简洁工具栏】【坐标换算】按面板位置 origin 和局部矩形 cell 返回按钮中心
fn center(origin: (f32, f32), cell: Rect) -> (f64, f64) {
    (
        f64::from(origin.0 + cell.x() + cell.width() / 2.0),
        f64::from(origin.1 + cell.y() + cell.height() / 2.0),
    )
}

/// 【简洁工具栏】【鼠标输入】在 state 向 point 发送完整左键按下与释放事件，无返回值
fn click(state: &mut EditorState, point: (f64, f64)) {
    state.input.pointer = PointerState::new(0, point, point);
    for pressed in [true, false] {
        handle_pointer_button(state, MouseButton::Left, pressed, &mut 0);
    }
}

/// 【简洁工具栏】【分组入口】按 state 当前布局点击 button 的下拉区域，无返回值
fn expand(state: &mut EditorState, button: B) {
    let index = state.toolbar.button_index(button).unwrap();
    let cell = state
        .toolbar
        .split_cell(index)
        .map_or(state.toolbar.cells[index], |(_, arrow)| arrow);
    let point = center(state.toolbar.render_pos, cell);
    click(state, point);
    assert_eq!(state.toolbar_menu.menu.as_ref().unwrap().index, index);
}

/// 【简洁工具栏】【菜单选项】在 state 的实际网格中定位并点击 entry，验证悬停与点击一致
fn choose(state: &mut EditorState, entry: Entry) {
    let menu = state.toolbar_menu.menu.as_ref().unwrap();
    let index = menu
        .entries
        .iter()
        .position(|candidate| *candidate == entry)
        .unwrap();
    let panel = &menu.panel;
    let point = center(
        panel.render_pos,
        panel.layout.item_rect(index, panel.first_row).unwrap(),
    );
    handle_pointer_move(state, 0, point.0, point.1, &mut 0);
    assert_eq!(
        state.toolbar_menu.menu.as_ref().unwrap().panel.hovered,
        Some(index)
    );
    click(state, point);
    assert!(state.toolbar_menu.menu.is_none());
}

/// 【简洁工具栏】【形状选择】无参数，椭圆与星形可以直接选择，切换其他工具后仍保留最近图形
#[test]
fn shape_grid_selects_tools_and_keeps_last_shape() {
    let (mut state, config) = scene();
    expand(&mut state, B::Tool(Tool::Rectangle));
    let menu = state.toolbar_menu.menu.as_ref().unwrap();
    assert_eq!(menu.entries.len(), MarkerShape::ALL.len() + 2);
    choose(&mut state, Entry::Button(B::Tool(Tool::Circle)));
    assert_eq!(state.selected_tool, Tool::Circle);
    update_with_config(&mut state, &config, &mut 0);
    let index = state.toolbar.selected.unwrap();
    assert_eq!(
        state.toolbar.items[index],
        Item::Button(B::Tool(Tool::Circle))
    );
    expand(&mut state, B::Tool(Tool::Circle));
    choose(&mut state, Entry::Shape(MarkerShape::Star));
    assert_eq!(state.selected_tool, Tool::Marker);
    assert_eq!(state.tool_settings.marker_shape, MarkerShape::Star);
    update_with_config(&mut state, &config, &mut 0);
    state.selected_tool = Tool::Pen;
    update_with_config(&mut state, &config, &mut 0);
    let point = center(
        state.toolbar.render_pos,
        state.toolbar.split_cell(index).unwrap().0,
    );
    click(&mut state, point);
    assert_eq!(state.selected_tool, Tool::Marker);
    assert!(state.toolbar_menu.menu.is_none() && state.undo_stack.is_empty());
}

/// 【简洁工具栏】【键盘与外部点击】无参数，关闭菜单不触发画布操作，键盘确认不触发导出
#[test]
fn dropdown_owns_escape_outside_click_and_enter() {
    let (mut state, _) = scene();
    let zone = state.selection.zone;
    let shape = B::Tool(Tool::Rectangle);
    for key in ["Escape", "outside", "End"] {
        expand(&mut state, shape);
        if key == "outside" {
            click(&mut state, (12.0, 12.0));
        } else {
            handle_key(
                &mut state,
                Some(crate::keys::parse(key).unwrap()),
                None,
                &mut 0,
            );
            if key == "End" {
                handle_key(
                    &mut state,
                    Some(crate::keys::parse("Enter").unwrap()),
                    None,
                    &mut 0,
                );
            }
        }
        assert!(state.toolbar_menu.menu.is_none());
        assert!(!state.cancel && state.finish.is_none() && !state.input.left_canvas);
        assert_eq!(state.selection.zone, zone);
    }
    assert_eq!(state.tool_settings.marker_shape, MarkerShape::SpeechBubble);
}

/// 【简洁工具栏】【场景过滤】无参数，隐藏不可用功能，启用按钮均能通过主栏或菜单到达，切换布局保留原配置
#[test]
fn merged_bar_respects_customization_and_restores_both_bars() {
    let (mut state, mut config) = scene();
    assert!(state.action_toolbar.rect().is_none());
    for item in config.toolbar_layout.merged() {
        if let Item::Button(button) = item {
            let visible = !matches!(
                button,
                B::Undo | B::Redo | B::Clear | B::Tool(Tool::Recording)
            );
            assert_eq!(
                state.toolbar.button_index(button).is_some(),
                visible,
                "{button:?}"
            );
        }
    }
    config.toolbar_layout.main = items(&["circle", "pen"]);
    config.toolbar_layout.actions = items(&["settings", "copy"]);
    update_with_config(&mut state, &config, &mut 0);
    assert!(
        state
            .toolbar
            .button_index(B::Tool(Tool::Rectangle))
            .is_none()
    );
    assert!(state.toolbar.split_cell(0).is_none());
    config.toolbar_layout.variant = Variant::Classic;
    update_with_config(&mut state, &config, &mut 0);
    assert_eq!(state.toolbar.items, config.toolbar_layout.main);
    assert_eq!(state.action_toolbar.items, config.toolbar_layout.actions);
    assert!(state.action_toolbar.rect().is_some() && state.toolbar.compact.is_none());
}

/// 【简洁工具栏】【横纵停靠】无参数，窄屏换行和边缘停靠后仍能打开更多菜单并执行设置操作
#[test]
fn more_actions_work_at_each_screen_edge() {
    for edge in [
        ToolbarPosition::Top,
        ToolbarPosition::Bottom,
        ToolbarPosition::Left,
        ToolbarPosition::Right,
    ] {
        let (mut state, mut config) = scene();
        state.placements[0].size = (360, 320);
        config.capture.toolbar_position = edge;
        update_with_config(&mut state, &config, &mut 0);
        expand(&mut state, B::More);
        let bounds = state.placements[0].rect().unwrap();
        let menu = state
            .toolbar_menu
            .menu
            .as_ref()
            .unwrap()
            .panel
            .rect()
            .unwrap();
        assert_eq!(bounds.intersect(&menu), Some(menu));
        choose(
            &mut state,
            Entry::Button(B::Integration(Integration::Settings)),
        );
        assert!(state.preferences_requested && state.cancel);
    }
}

/// 【简洁工具栏】【历史与全屏】无参数，历史操作显隐和全屏切换不改变拖动位置及最近选择
#[test]
fn history_and_fullscreen_keep_group_selection_and_position() {
    let (mut state, config) = scene();
    state.toolbar.user_position = Some((12.0, 40.0));
    state.selected_tool = Tool::Circle;
    update_with_config(&mut state, &config, &mut 0);
    state.selected_tool = Tool::Pen;
    state.push_undo();
    state.fullscreen_scope = true;
    update_with_config(&mut state, &config, &mut 0);
    assert!(state.toolbar.items.contains(&Item::Button(B::Undo)));
    assert!(
        state
            .toolbar
            .items
            .contains(&Item::Button(B::Tool(Tool::Circle)))
    );
    state.undo(&mut 0);
    state.fullscreen_scope = false;
    update_with_config(&mut state, &config, &mut 0);
    assert!(state.toolbar.items.contains(&Item::Button(B::Redo)));
    assert!(!state.toolbar.items.contains(&Item::Button(B::Undo)));
    assert_eq!(state.toolbar.user_position, Some((12.0, 40.0)));
    assert!(state.action_toolbar.rect().is_none());
}

/// 【简洁工具栏】【局部恢复】无参数，打开关闭形状菜单后局部绘制与完整重绘逐像素一致
#[cfg(target_os = "linux")]
#[test]
fn shape_menu_preserves_partial_rendering() {
    use crate::app::region_rendering_test_support as support;
    let (mut actual, _) = scene();
    let (mut expected, _) = scene();
    for state in [&mut actual, &mut expected] {
        state.enable_region_rendering();
        support::paint(state, None, false);
        support::finish_frame(state);
    }
    for visible in [true, false] {
        for state in [&mut actual, &mut expected] {
            if visible {
                expand(state, B::Tool(Tool::Rectangle));
            } else {
                click(state, (12.0, 12.0));
            }
            assert_eq!(state.toolbar_menu.menu.is_some(), visible);
        }
        let dirty = actual.monitor_dirty_rect(0).unwrap();
        let frame = support::render(&mut actual, Some(dirty), false);
        let full = support::render(&mut expected, None, false);
        support::equal(&frame, &full, "shape menu");
        support::finish_frame(&mut actual);
        support::finish_frame(&mut expected);
    }
}
