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

/// 【简洁工具栏】【清空入口】无参数，清空按钮位于撤销右侧且不再进入更多菜单
#[test]
fn clear_sits_right_of_undo_in_compact_bar() {
    let (mut state, config) = scene();
    state.pending = Some(crate::app::region_rendering_test_support::annotation(
        1,
        0.0,
        crate::types::AnnotationShape::Rectangle {
            start: (120.0, 140.0),
            end: (180.0, 200.0),
            filled: false,
            radius: 0.0,
            fixed_ratio: false,
        },
    ));
    update_with_config(&mut state, &config, &mut 0);
    let items = &state.toolbar.items;
    let undo = items
        .iter()
        .position(|item| *item == Item::Button(B::Undo))
        .unwrap();
    assert_eq!(items[undo + 1], Item::Button(B::Clear));
    let more = state.toolbar.button_index(B::More).unwrap();
    assert!(
        !state
            .toolbar
            .dropdown(more)
            .unwrap()
            .buttons
            .contains(&B::Clear)
    );
}

/// 【简洁工具栏】【独立配置】无参数，简洁单栏优先使用 toolbar_layout.compact 覆盖并保持经典两栏不变
#[test]
fn compact_override_items_drive_single_bar() {
    let (mut state, mut config) = scene();
    let classic_main = config.toolbar_layout.main.clone();
    config.toolbar_layout.compact = Some(items(&["pen", "rectangle", "copy"]));
    update_with_config(&mut state, &config, &mut 0);
    assert!(state.toolbar.button_index(B::Tool(Tool::Pen)).is_some());
    assert!(
        state
            .toolbar
            .button_index(B::Tool(Tool::Rectangle))
            .is_some()
    );
    assert!(
        state
            .toolbar
            .button_index(B::Finish(crate::types::Finish::Copy))
            .is_some()
    );
    assert!(
        state
            .toolbar
            .button_index(B::Tool(Tool::Selection))
            .is_none()
    );
    assert_eq!(config.toolbar_layout.main, classic_main);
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

/// 【简洁工具栏】【独立入口】无参数，调整选区、选择标注和滚动截图无需下拉，按下并释放即可执行
#[test]
fn pick_and_scroll_are_single_click_actions() {
    for button in [B::Tool(Tool::Selection), B::Tool(Tool::Pick), B::Scroll] {
        let (mut state, _) = scene();
        let bar = &state.toolbar;
        let index = bar.button_index(button).unwrap();
        assert_eq!(bar.items[index], Item::Button(button));
        assert!(bar.dropdown(index).is_none());
        let point = center(bar.render_pos, bar.cells[index]);
        click(&mut state, point);
        assert!(state.toolbar_menu.menu.is_none());
        if let B::Tool(tool) = button {
            assert_eq!(state.selected_tool, tool);
        } else {
            assert_eq!(state.mode, crate::types::Mode::Scroll);
        }
    }
}

/// 【简洁工具栏】【滤镜属性】按 state 断言属性栏只有参数控件，椭圆聚焦不出现圆角或多余分隔线
fn assert_filter_controls(state: &EditorState) {
    use crate::ui::settings_panel::{SettingsAction, SettingsWidget, StepperRange};
    let widgets = state.settings_panel.widgets;
    assert!(!widgets.iter().any(|widget| matches!(
        widget,
        SettingsWidget::Action {
            action: SettingsAction::FilterModes,
            ..
        }
    )));
    assert!(widgets.iter().any(|widget| matches!(
        widget,
        SettingsWidget::Stepper {
            range: StepperRange::Strength,
            ..
        }
    )));
    assert!(!matches!(widgets.last(), Some(SettingsWidget::Separator)));
    assert_eq!(
        widgets.iter().any(|widget| matches!(
            widget,
            SettingsWidget::Stepper {
                range: StepperRange::CornerRadius,
                ..
            }
        )),
        state.toolbar.filter_mode != crate::features::filter::FilterMode::FocusEllipse
    );
}

/// 【简洁工具栏】【滤镜分组】无参数，七种效果均可直接设置为绘图工具，重复打开时指向当前效果
#[test]
fn filter_group_selects_every_effect_without_a_secondary_selector() {
    use crate::features::filter::FilterMode;
    let (mut state, config) = scene();
    for mode in FilterMode::ALL {
        expand(&mut state, B::Tool(Tool::Redact));
        let menu = state.toolbar_menu.menu.as_ref().unwrap();
        assert_eq!(menu.entries, FilterMode::ALL.map(Entry::Filter));
        assert_eq!(
            menu.entries[menu.panel.active.unwrap()],
            Entry::Filter(state.tool_settings.filter_mode)
        );
        choose(&mut state, Entry::Filter(mode));
        assert_eq!(state.selected_tool, Tool::Redact);
        assert_eq!(state.tool_settings.filter_mode, mode);
        update_with_config(&mut state, &config, &mut 0);
        crate::app::panels::settings::update_settings_panel(&mut state, &mut 0);
        assert_eq!(state.toolbar.filter_mode, mode);
        assert_filter_controls(&state);
        assert!(!state.filter_popover.open && state.undo_stack.is_empty());
    }
}

/// 【简洁工具栏】【已有滤镜】无参数，切换已选区域的效果可撤销，保留选择状态和后续绘制默认值
#[test]
fn selected_filter_uses_the_group_without_changing_drawing_defaults() {
    use crate::{app::input::select_tool, editor::filter_edits, features::filter::FilterMode};
    let (mut state, config) = scene();
    state.tool_settings.filter_mode = FilterMode::Pixelate;
    select_tool(&mut state, Tool::Redact, &mut 0);
    handle_pointer_move(&mut state, 0, 156.0, 162.0, &mut 0);
    handle_pointer_button(&mut state, MouseButton::Left, true, &mut 0);
    handle_pointer_move(&mut state, 0, 282.0, 238.0, &mut 0);
    handle_pointer_button(&mut state, MouseButton::Left, false, &mut 0);
    assert_eq!(state.annotations.len(), 1);
    select_tool(&mut state, Tool::Pick, &mut 0);
    state.select_annotation_index(Some(0));
    for _ in 0..2 {
        update_with_config(&mut state, &config, &mut 0);
        crate::app::panels::settings::update_settings_panel(&mut state, &mut 0);
        assert_filter_controls(&state);
        expand(&mut state, B::Tool(Tool::Redact));
        choose(&mut state, Entry::Filter(FilterMode::Blur));
        assert_eq!(filter_edits::current_mode(&state), FilterMode::Blur);
        assert_eq!(state.selected_tool, Tool::Pick);
        assert_eq!(state.tool_settings.filter_mode, FilterMode::Pixelate);
        assert_eq!(state.undo_stack.len(), 2);
    }
    state.undo(&mut 0);
    assert_eq!(filter_edits::current_mode(&state), FilterMode::Pixelate);
    state.redo(&mut 0);
    assert_eq!(filter_edits::current_mode(&state), FilterMode::Blur);
}

/// 【简洁工具栏】【停靠菜单】无参数，顶部停靠时滤镜菜单应避开属性栏，窄屏仍可通过键盘选中最后一项
#[test]
fn filter_grid_avoids_properties_and_supports_narrow_screens() {
    use crate::features::filter::FilterMode;
    for size in [(1080, 720), (320, 240)] {
        let (mut state, mut config) = scene();
        config.capture.toolbar_position = ToolbarPosition::Top;
        state.placements[0].size = size;
        state.selection.zone = state.placements[0].rect();
        state.selected_tool = Tool::Redact;
        state.tool_settings.filter_mode = FilterMode::Pixelate;
        update_with_config(&mut state, &config, &mut 0);
        crate::app::panels::settings::update_settings_panel(&mut state, &mut 0);
        expand(&mut state, B::Tool(Tool::Redact));
        let panel = &state.toolbar_menu.menu.as_ref().unwrap().panel;
        let rect = panel.rect().unwrap();
        assert_eq!(
            state.placements[0].rect().unwrap().intersect(&rect),
            Some(rect)
        );
        if size.0 > 640 {
            assert!(
                state
                    .settings_panel
                    .rect()
                    .unwrap()
                    .intersect(&rect)
                    .is_none()
            );
            assert_eq!(panel.layout.rows, 1);
        } else {
            assert!(panel.layout.rows > 1);
        }
        for key in ["End", "Enter"] {
            handle_key(
                &mut state,
                Some(crate::keys::parse(key).unwrap()),
                None,
                &mut 0,
            );
        }
        assert_eq!(state.tool_settings.filter_mode, FilterMode::FocusEllipse);
        assert!(state.finish.is_none() && state.toolbar_menu.menu.is_none());
    }
}
