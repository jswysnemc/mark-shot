//! 【标注选框测试】【圆角把手】验证真实输入、原图单位和可用形状

use super::{annotation_selection::selected, pointer};
use crate::{
    app::input::handle_pointer_button,
    editor::shape_edits,
    features::{
        annotation_selection::corner_radius::{position, radius},
        annotation_style::window::WindowUnits,
        filter::{FilterMode, RegionFilter},
        magnifier::{Magnifier, MagnifierShape},
    },
    types::{AnnotationShape, MarkerShape, MouseButton, SelectionHandle},
};

/// 【标注选框测试】【旋转拖动】不同角度下拖动只更新圆角，单次撤销和重做保留原框
#[test]
fn drag_tracks_the_rotated_corner_and_creates_one_edit() {
    for angle in [0.0, 45.0, 90.0] {
        let mut state = selected();
        state.annotations[0].rotation_degrees = angle;
        state.annotations[0].update_bbox();
        let before = state.annotations[0].clone();
        let start = before.to_visual((267.0, 144.0));
        let end = before.to_visual((261.0, 150.0));
        pointer(&mut state, start.0.into(), start.1.into(), &mut 0);
        handle_pointer_button(&mut state, MouseButton::Left, true, &mut 0);
        assert_eq!(
            state.ann_drag.as_ref().unwrap().handle,
            SelectionHandle::CornerRadius
        );
        pointer(&mut state, end.0.into(), end.1.into(), &mut 0);
        assert_eq!(shape_edits::radius(&state), 20.0);
        handle_pointer_button(&mut state, MouseButton::Left, false, &mut 0);
        assert_eq!(state.annotations[0].bbox, before.bbox);
        assert_eq!(state.tool_settings.rectangle_radius, 20.0);
        assert_eq!(state.undo_stack.len(), 1);
        state.undo(&mut 0);
        assert_eq!(state.annotations[0], before);
        state.redo(&mut 0);
        assert_eq!(shape_edits::radius(&state), 20.0);
    }
}

/// 【标注选框测试】【半径边界】放大画布仍保留窗口间距，预设超出短边时拖回起点不生成历史
#[test]
fn limits_and_round_trip_preserve_the_original() {
    let mut state = selected();
    let ann = &mut state.annotations[0];
    assert_eq!(position(ann, WindowUnits::new(0.5)), Some((273.0, 137.0)));
    ann.style_scale = 0.5;
    let start = (266.0, 144.0);
    let drag = crate::features::annotation_selection::corner_radius::dragged;
    assert_eq!(drag(ann, start, (260.0, 150.0)), Some(41.0));
    assert_eq!(drag(ann, start, (140.0, 280.0)), Some(80.0));
    shape_edits::set_radius(&mut state, 90.0, false, &mut 0);
    let (x, y) = position(&state.annotations[0], Default::default()).unwrap();
    pointer(&mut state, x.into(), y.into(), &mut 0);
    handle_pointer_button(&mut state, MouseButton::Left, true, &mut 0);
    pointer(&mut state, 300.0, 110.0, &mut 0);
    assert_eq!(shape_edits::radius(&state), 0.0);
    pointer(&mut state, x.into(), y.into(), &mut 0);
    handle_pointer_button(&mut state, MouseButton::Left, false, &mut 0);
    assert_eq!(shape_edits::radius(&state), 90.0);
    assert!(state.undo_stack.is_empty());
}

/// 【标注选框测试】【首次选择】正文首次按下只能移动，隐藏的圆角把手不接收事件
#[test]
fn first_press_on_the_body_moves_the_shape() {
    let mut state = selected();
    state.select_annotation_index(None);
    pointer(&mut state, 266.0, 144.0, &mut 0);
    handle_pointer_button(&mut state, MouseButton::Left, true, &mut 0);
    assert_eq!(
        state.ann_drag.as_ref().unwrap().handle,
        SelectionHandle::Move
    );
}

/// 【标注选框测试】【形状范围】方形标记、矩形滤镜和矩形镜框支持把手，圆形和椭圆聚焦隐藏
#[test]
fn handle_matches_the_visible_rectangular_body() {
    let mut state = selected();
    let ann = &mut state.annotations[0];
    let start = (180.0, 130.0);
    let end = (280.0, 210.0);
    let window = WindowUnits::default();
    let corner = Some((266.0, 144.0));
    ann.shape = AnnotationShape::Marker {
        start,
        end,
        kind: MarkerShape::Square,
        radius: 0.0,
        filled: false,
    };
    assert_eq!(position(ann, window), corner);
    for mode in FilterMode::ALL {
        let filter = RegionFilter::new(start, end, 14.0, mode).unwrap();
        ann.shape = AnnotationShape::Redact { filter };
        assert_eq!(
            position(ann, window),
            if mode == FilterMode::FocusEllipse {
                None
            } else {
                corner
            }
        );
    }
    let mut magnifier = Magnifier::new(
        MagnifierShape::Circle,
        (380.0, 320.0),
        2.0,
        state.selection.zone.unwrap(),
        1.0,
    )
    .unwrap();
    magnifier.size = (100.0, 80.0);
    magnifier.center = (230.0, 170.0);
    magnifier.radius = 0.0;
    ann.shape = AnnotationShape::Magnifier { magnifier };
    assert_eq!(position(ann, window), None);
    magnifier.shape = MagnifierShape::Rectangle;
    ann.shape = AnnotationShape::Magnifier { magnifier };
    assert_eq!(position(ann, window), corner);
    assert_eq!(radius(&ann.shape), Some(0.0));
    assert_eq!(
        state.canvas_handle(&state.annotations[0], (266.0, 144.0)),
        SelectionHandle::CornerRadius
    );
}
