//! 【浮层避让测试】【全面回归】覆盖左上角框选、满屏标注避让、防追逐稳定点击、属性栏/弹层/工具提示/删除按钮与轻提示

use crate::{
    app::input::tests::editor,
    features::selection_translation::placement as translation_placement,
    tools::Tool,
    types::{Annotation, AnnotationShape, Placement},
    ui::{
        panel::UiPanel,
        settings_panel::compute_settings_placement,
        toast::{ToastKind, ToastPlace, Toasts},
        toolbar::ToolbarButton,
        tooltip::{Target as TooltipTarget, place_avoiding as tooltip_place},
    },
};
use tiny_skia::{Color, Rect};

/// 【浮层避让测试】【测试标注】按 id 与矩形范围构造矩形标注，用于遮挡避让验证
fn rect_annotation(id: u64, x: f32, y: f32, w: f32, h: f32) -> Annotation {
    let bbox = Rect::from_xywh(x, y, w, h).unwrap();
    Annotation {
        id,
        shape: AnnotationShape::Rectangle {
            radius: 0.0,
            fixed_ratio: false,
            start: (x, y),
            end: (x + w, y + h),
            filled: false,
        },
        color: Color::from_rgba8(239, 68, 68, 255),
        stroke_width: 3.0,
        style_scale: 1.0,
        bbox,
        rotation_degrees: 0.0,
        shadow_color: Color::TRANSPARENT,
        frozen_bounds: None,
    }
}

/// 【浮层避让测试】【左上角框选】左上角选区时，选区尺寸栏必须位于选区外侧且不遮挡工具栏、标注或指针
#[test]
fn top_left_selection_keeps_size_hud_outside_selection_and_clear_of_pointer() {
    let mut state = editor();
    state.placements[0] = Placement {
        size: (1280, 800),
        position: (0, 0),
        scale: 1.0,
        native_size: None,
    };
    let selection = Rect::from_xywh(0.0, 0.0, 300.0, 200.0).unwrap();
    state.selection.zone = Some(selection);
    state
        .annotations
        .push(rect_annotation(1, 12.0, 12.0, 180.0, 80.0));
    state.input.pointer.local = (6.0, 6.0);
    state.input.pointer.global = (6.0, 6.0);

    crate::app::input::refresh_panels(&mut state, &mut 0);

    let hud = state
        .selection_size
        .panel
        .as_ref()
        .and_then(|panel| panel.rect)
        .expect("selection size HUD should be visible outside top-left selection");
    assert!(
        hud.intersect(&selection).is_none(),
        "HUD must stay outside top-left selection, got {hud:?}"
    );
    if let Some(toolbar) = state.toolbar.rect() {
        assert!(
            hud.intersect(&toolbar).is_none(),
            "HUD must not overlap main toolbar: hud={hud:?} toolbar={toolbar:?}"
        );
    }
    assert!(
        hud.intersect(&state.annotations[0].bbox).is_none(),
        "HUD must not overlap annotation"
    );
}

/// 【浮层避让测试】【满屏避让】无外侧空间时尺寸栏避开已有标注，绘图工具指针逼近时主动让位，选择工具外侧悬停不逃逸
#[test]
fn fullscreen_manual_selection_hud_avoids_annotations_and_drawing_cursor_without_fleeing_outside() {
    let mut state = editor();
    state.placements[0] = Placement {
        size: (1280, 800),
        position: (0, 0),
        scale: 1.0,
        native_size: None,
    };
    state.selection.zone = Some(Rect::from_xywh(0.0, 0.0, 1280.0, 800.0).unwrap());
    let ann = rect_annotation(1, 0.0, 0.0, 340.0, 120.0);
    state.annotations.push(ann);
    state.input.pointer.local = (640.0, 400.0);
    state.input.pointer.global = (640.0, 400.0);

    crate::app::input::refresh_panels(&mut state, &mut 0);
    let first = state
        .selection_size
        .panel
        .as_ref()
        .and_then(|panel| panel.rect)
        .expect("HUD should find a clear corner inside full-screen selection");
    assert!(
        first.intersect(&state.annotations[0].bbox).is_none(),
        "HUD must avoid annotation at top-left, got {first:?}"
    );

    // 1. 【浮层避让测试】【绘图让位】在选区内部持画笔工具并将指针移向 HUD 时，HUD 主动移到其他空闲角落
    state.selected_tool = Tool::Pen;
    state.input.pointer.local = (
        f64::from(first.left() + 10.0),
        f64::from(first.top() + 10.0),
    );
    crate::app::selection_size::panels::update(&mut state, &mut 0);
    let moved = state
        .selection_size
        .panel
        .as_ref()
        .and_then(|panel| panel.rect)
        .expect("HUD should relocate to another corner");
    assert_ne!(
        moved, first,
        "HUD inside selection should step aside when drawing cursor approaches"
    );
    assert!(
        moved.intersect(&state.annotations[0].bbox).is_none(),
        "relocated HUD must still avoid annotation"
    );

    // 2. 【浮层避让测试】【外侧可点】常规选区外侧的 HUD 在鼠标移近准备点击时必须稳定不动
    let mut outside_state = editor();
    outside_state.placements[0] = Placement {
        size: (1280, 800),
        position: (0, 0),
        scale: 1.0,
        native_size: None,
    };
    outside_state.selection.zone = Some(Rect::from_xywh(200.0, 200.0, 400.0, 240.0).unwrap());
    outside_state.input.pointer.local = (400.0, 320.0);
    crate::app::input::refresh_panels(&mut outside_state, &mut 0);
    let stable = outside_state
        .selection_size
        .panel
        .as_ref()
        .and_then(|panel| panel.rect)
        .unwrap();
    outside_state.input.pointer.local = (
        f64::from(stable.left() + 12.0),
        f64::from(stable.top() + 12.0),
    );
    crate::app::selection_size::panels::update(&mut outside_state, &mut 0);
    assert_eq!(
        outside_state.selection_size.panel.as_ref().unwrap().rect,
        Some(stable),
        "HUD outside selection must remain clickable on hover"
    );
}

/// 【浮层避让测试】【纵贯选区工具栏】上下贴边时主工具栏退至选区外侧右/左边缘，避免压入选区内部
#[test]
fn tall_edge_selection_places_main_toolbar_outside_selection() {
    let mut state = editor();
    state.placements[0] = Placement {
        size: (1280, 800),
        position: (0, 0),
        scale: 1.0,
        native_size: None,
    };
    let selection = Rect::from_xywh(0.0, 0.0, 360.0, 800.0).unwrap();
    state.selection.zone = Some(selection);
    crate::app::panels::toolbar::update_toolbar(&mut state, &mut 0);
    let toolbar = state.toolbar.rect().unwrap();
    assert!(
        toolbar.intersect(&selection).is_none(),
        "main toolbar should use right-side outside space for tall selection, got {toolbar:?}"
    );
}

/// 【浮层避让测试】【底边属性栏与弹层】工具栏位于选区上方时，属性栏与弹层必须继续向上展开，远离选区与活动标注
#[test]
fn bottom_selection_places_settings_and_popovers_away_from_selection_and_active_annotation() {
    let mut state = editor();
    state.placements[0] = Placement {
        size: (1280, 800),
        position: (0, 0),
        scale: 1.0,
        native_size: None,
    };
    let selection = Rect::from_xywh(160.0, 520.0, 640.0, 270.0).unwrap();
    state.selection.zone = Some(selection);
    state
        .annotations
        .push(rect_annotation(1, 200.0, 540.0, 300.0, 120.0));
    state.selected_tool = Tool::Marker;
    crate::app::input::refresh_panels(&mut state, &mut 0);

    let toolbar = state.toolbar.rect().unwrap();
    assert!(
        toolbar.bottom() <= selection.top(),
        "toolbar should sit above bottom selection: {toolbar:?}"
    );

    let (sp_pos, _) = compute_settings_placement(&state);
    let sp_rect = Rect::from_xywh(
        sp_pos.0,
        sp_pos.1,
        state.settings_panel.size.0,
        state.settings_panel.size.1,
    )
    .unwrap();
    assert!(
        sp_rect.intersect(&selection).is_none(),
        "settings panel must open above toolbar instead of entering selection: {sp_rect:?}"
    );
    assert!(
        sp_rect.intersect(&toolbar).is_none(),
        "settings panel must not overlap toolbar: {sp_rect:?}"
    );

    let (pop_pos, _) =
        super::super::settings::compute_popover_placement(&state, (200.0, 180.0), 8.0);
    let pop_rect = Rect::from_xywh(pop_pos.0, pop_pos.1, 200.0, 180.0).unwrap();
    assert!(
        pop_rect.intersect(&selection).is_none(),
        "settings popover must avoid selection interior: {pop_rect:?}"
    );
    assert!(
        pop_rect.intersect(&state.annotations[0].bbox).is_none(),
        "settings popover must avoid annotation: {pop_rect:?}"
    );
}

/// 【浮层避让测试】【角部删除按钮】标注贴近屏幕右上角时删除按钮翻转至不遮挡自身标注的外角
#[test]
fn top_right_annotation_delete_button_flips_clear_of_annotation_body() {
    let state = editor();
    let local = Rect::from_xywh(560.0, 4.0, 76.0, 48.0).unwrap();
    let corners = crate::features::annotation_selection::chrome::corners(local);
    let button = crate::app::annotation_selection::delete_rect_avoiding(
        &state,
        0,
        local,
        corners,
        true,
        (640.0, 480.0),
    );
    assert!(
        button.intersect(&local).is_none(),
        "delete button must flip away from annotation body at screen corner, got {button:?}"
    );
}

/// 【浮层避让测试】【翻译浮条提示条与轻提示】验证翻译浮条左右外侧、工具提示避选区及轻提示避标注指针
#[test]
fn translation_bar_tooltip_and_toast_avoid_selection_annotations_and_pointer() {
    let bounds = Rect::from_xywh(0.0, 0.0, 1280.0, 800.0).unwrap();
    let tall = Rect::from_xywh(0.0, 0.0, 320.0, 800.0).unwrap();
    let bar = translation_placement::result_avoiding(tall, (220.0, 30.0), bounds, &[], &[]);
    assert!(
        bar.intersect(&tall).is_none(),
        "translation bar should use right outside space for tall region, got {bar:?}"
    );

    let sel = Rect::from_xywh(100.0, 420.0, 400.0, 260.0).unwrap();
    let target = TooltipTarget {
        group: None,
        button: ToolbarButton::Undo,
        secondary: false,
        monitor_idx: 0,
        cell: Rect::from_xywh(160.0, 370.0, 30.0, 30.0).unwrap(),
        toolbar: Rect::from_xywh(140.0, 366.0, 240.0, 40.0).unwrap(),
        vertical: false,
    };
    let tip = tooltip_place(target, 90.0, 14.0, (1280.0, 800.0), Some(sel), &[]).unwrap();
    assert!(
        tip.intersect(&sel).is_none(),
        "tooltip should flip above toolbar instead of dropping into selection: {tip:?}"
    );

    let mut fonts = crate::fonts::ui_system::new();
    let mut toasts = Toasts::default();
    toasts.show(ToastKind::PickColor, &mut fonts);
    let center_obstacle = Rect::from_xywh(240.0, 240.0, 160.0, 120.0).unwrap();
    let focus = Rect::from_xywh(160.0, 180.0, 320.0, 240.0).unwrap();
    toasts.tick(
        ToastPlace {
            monitor_idx: 0,
            size: (1280.0, 800.0),
            focus: Some(focus),
            avoid: vec![center_obstacle],
        },
        &mut Vec::new(),
        &mut 0,
    );
    let toast_rect = toasts.items[0].rect.unwrap();
    assert!(
        toast_rect.intersect(&center_obstacle).is_none(),
        "toast must avoid annotation/pointer obstacle: {toast_rect:?}"
    );
}

/// 【浮层避让测试】【防界面堆叠】窄屏满选下即使标注紧贴工具栏下方，属性栏也不得叠压到主工具栏之上
#[test]
fn settings_panel_never_stacks_over_toolbar_even_when_annotation_sits_below() {
    let mut state = editor();
    state.selection.zone = Some(Rect::from_xywh(0.0, 0.0, 640.0, 480.0).unwrap());
    state.selected_tool = Tool::Text;
    state
        .annotations
        .push(rect_annotation(1, 100.0, 50.0, 400.0, 120.0));
    crate::app::input::refresh_panels(&mut state, &mut 0);

    let toolbar = state.toolbar.rect().unwrap();
    let settings = state.settings_panel.rect().unwrap();
    assert!(
        settings.intersect(&toolbar).is_none(),
        "settings panel must never overlap toolbar: settings={settings:?} toolbar={toolbar:?}"
    );
}
