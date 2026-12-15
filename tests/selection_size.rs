//! 【选区尺寸测试】【原版对照】生产 Qt 控件和当前原版 Rust 几何生成的独立参考，不以本地实现生成预期

use mark_shot::{
    features::selection_size::{
        geometry::{self, Handle, Rect},
        number::{self, Validation},
        placement, ratio,
    },
    theme::{Mode, Rgba},
    ui::{
        language::Language,
        selection_size::{layout::Layout, palette::Colors},
        text_field::validation::Rule,
    },
};
use serde_json::Value;

#[path = "selection_size/field_state.rs"]
mod field_state;
#[path = "selection_size/navigation.rs"]
mod navigation;
#[path = "selection_size/ratio_popup.rs"]
mod ratio_popup;

/// 【选区尺寸测试】【生产参考】返回固定 Qt 参考，不访问用户桌面或现有配置
fn reference() -> Value {
    serde_json::from_str(include_str!("fixtures/qt-selection-size/reference.json")).unwrap()
}

/// 【选区尺寸测试】【整数尺寸】按 value 读取两个原版整数像素，返回宽高或边界
fn size(value: &Value) -> (i32, i32) {
    (
        value[0].as_i64().unwrap() as i32,
        value[1].as_i64().unwrap() as i32,
    )
}

/// 【选区尺寸测试】【图像坐标】按 value 返回双精度端点
fn point(value: &Value) -> (f64, f64) {
    (value[0].as_f64().unwrap(), value[1].as_f64().unwrap())
}

/// 【选区尺寸测试】【图像矩形】按 value 返回原版双精度矩形
fn rect(value: &Value) -> Rect {
    Rect {
        x: value[0].as_f64().unwrap(),
        y: value[1].as_f64().unwrap(),
        width: value[2].as_f64().unwrap(),
        height: value[3].as_f64().unwrap(),
    }
}

/// 【选区尺寸测试】【窗口矩形】按 value 返回原版窗口逻辑矩形
fn window_rect(value: &Value) -> tiny_skia::Rect {
    tiny_skia::Rect::from_xywh(
        value[0].as_f64().unwrap() as f32,
        value[1].as_f64().unwrap() as f32,
        value[2].as_f64().unwrap() as f32,
        value[3].as_f64().unwrap() as f32,
    )
    .unwrap()
}

/// 【选区尺寸测试】【创建约束】对照二十四个原版四方向创建样本，双精度结果严格一致
#[test]
fn creation_matches_production_geometry() {
    let reference = reference();
    for sample in reference["creations"].as_array().unwrap() {
        assert_eq!(
            geometry::create(
                point(&sample["anchor"]),
                point(&sample["pointer"]),
                sample["ratio"].as_f64().unwrap(),
                size(&sample["maximum"]),
            ),
            rect(&sample["result"]),
            "{sample}"
        );
    }
}

/// 【选区尺寸测试】【八方向调整】对照四十八个原版边角调整样本，不把移动约束混入缩放
#[test]
fn adjustment_matches_production_geometry() {
    let handles = [
        Handle::Left,
        Handle::Right,
        Handle::Top,
        Handle::Bottom,
        Handle::TopLeft,
        Handle::TopRight,
        Handle::BottomLeft,
        Handle::BottomRight,
    ];
    let reference = reference();
    for sample in reference["adjustments"].as_array().unwrap() {
        let handle = handles[(sample["handle"].as_u64().unwrap() - 10) as usize];
        assert_eq!(
            geometry::adjust(
                rect(&sample["before"]),
                handle,
                rect(&sample["adjusted"]),
                sample["ratio"].as_f64().unwrap(),
                size(&sample["maximum"]),
            ),
            rect(&sample["result"]),
            "{sample}"
        );
    }
}

/// 【选区尺寸测试】【尺寸与比例】对照上限反推、精确尺寸平移及六种预设，结果严格一致
#[test]
fn linked_and_exact_sizes_match_production_geometry() {
    let reference = reference();
    for sample in reference["linked"].as_array().unwrap() {
        let field = if sample["width"].as_bool().unwrap() {
            ratio::Field::Width
        } else {
            ratio::Field::Height
        };
        assert_eq!(
            ratio::linked(
                size(&sample["requested"]),
                field,
                sample["ratio"].as_f64().unwrap(),
                size(&sample["maximum"]),
            ),
            size(&sample["result"]),
            "{sample}"
        );
    }
    for sample in reference["resized"].as_array().unwrap() {
        assert_eq!(
            geometry::resize(
                rect(&sample["current"]),
                size(&sample["requested"]),
                size(&sample["maximum"]),
            ),
            rect(&sample["result"]),
            "{sample}"
        );
    }
    for sample in reference["presets"].as_array().unwrap() {
        assert_eq!(
            ratio::preset(sample["ratio"].as_f64().unwrap()),
            Some(sample["index"].as_u64().unwrap() as usize)
        );
    }
}

/// 【选区尺寸测试】【外侧避让】验证左上角、右上角与普通选区均优先选区外侧，仅全屏无外侧空间时回退内侧并避开软障碍
#[test]
fn hud_placement_prefers_outside_and_avoids_obstacles() {
    let bounds = tiny_skia::Rect::from_xywh(0.0, 0.0, 800.0, 600.0).unwrap();
    let hud_size = (262.0, 26.0);

    // 1. 【选区尺寸测试】【常规位置】上方空间充足时保持选区左上外侧
    let middle = tiny_skia::Rect::from_xywh(100.0, 100.0, 400.0, 200.0).unwrap();
    assert_eq!(
        placement::hud(middle, hud_size, bounds, &[]),
        Some(tiny_skia::Rect::from_xywh(100.0, 68.0, 262.0, 26.0).unwrap())
    );

    // 2. 【选区尺寸测试】【左上角框选】顶部贴边时不得进入选区内部，应移至选区下方或右侧外侧
    let top_left = tiny_skia::Rect::from_xywh(0.0, 0.0, 300.0, 200.0).unwrap();
    let placed_tl = placement::hud(top_left, hud_size, bounds, &[]).unwrap();
    assert!(
        placed_tl.intersect(&top_left).is_none(),
        "top-left selection HUD must stay outside selection, got {placed_tl:?}"
    );
    // 下方被工具栏阻挡时自动切换至右侧外侧
    let toolbar_below = tiny_skia::Rect::from_xywh(0.0, 204.0, 420.0, 44.0).unwrap();
    let placed_right = placement::hud(top_left, hud_size, bounds, &[toolbar_below]).unwrap();
    assert!(
        placed_right.intersect(&top_left).is_none()
            && placed_right.intersect(&toolbar_below).is_none(),
        "HUD should move to right outside when bottom is blocked by toolbar, got {placed_right:?}"
    );

    // 3. 【选区尺寸测试】【右上角小选区】顶部空间不足时仍保持在选区外侧，不遮盖小选区自身
    let top_right = tiny_skia::Rect::from_xywh(760.0, 20.0, 30.0, 40.0).unwrap();
    let placed_tr = placement::hud(top_right, hud_size, bounds, &[]).unwrap();
    assert!(
        placed_tr.intersect(&top_right).is_none(),
        "top-right tiny selection HUD must stay outside selection, got {placed_tr:?}"
    );

    // 4. 【选区尺寸测试】【全屏内侧避让】满屏无外侧空间时，左上存在标注或指针时自动移至其余空闲内角
    let fullscreen = tiny_skia::Rect::from_xywh(0.0, 0.0, 800.0, 600.0).unwrap();
    assert_eq!(
        placement::hud(fullscreen, hud_size, bounds, &[]),
        Some(tiny_skia::Rect::from_xywh(6.0, 6.0, 262.0, 26.0).unwrap())
    );
    let annotation_tl = tiny_skia::Rect::from_xywh(0.0, 0.0, 300.0, 80.0).unwrap();
    let placed_fs =
        placement::hud_avoiding(fullscreen, hud_size, bounds, &[], &[annotation_tl]).unwrap();
    assert!(
        placed_fs.intersect(&annotation_tl).is_none(),
        "fullscreen HUD must avoid top-left annotation, got {placed_fs:?}"
    );

    // 5. 【选区尺寸测试】【比例弹层】尺寸栏位于选区上方时比例列表向上展开，避免覆盖选区顶部
    let hud_above = tiny_skia::Rect::from_xywh(200.0, 220.0, 72.0, 26.0).unwrap();
    let sel_below = tiny_skia::Rect::from_xywh(100.0, 252.0, 400.0, 200.0).unwrap();
    let popup = placement::popup_avoiding(hud_above, (128.0, 164.0), bounds, Some(sel_below), &[]);
    assert!(
        popup.intersect(&sel_below).is_none(),
        "ratio popup above selection should open upward away from selection, got {popup:?}"
    );
}

/// 【选区尺寸测试】【整数字段验证】对照八十七个实际 Qt 验证状态，通用原生字段规则接受相同中间值
#[test]
fn integer_validation_matches_real_qt_validator() {
    let reference = reference();
    for sample in reference["validation"].as_array().unwrap() {
        let maximum = sample["maximum"].as_i64().unwrap() as i32;
        let text = sample["text"].as_str().unwrap();
        let state = match sample["state"].as_i64().unwrap() {
            0 => Validation::Invalid,
            1 => Validation::Intermediate,
            2 => Validation::Acceptable,
            _ => unreachable!(),
        };
        assert_eq!(number::validate(text, maximum), state, "{sample}");
        let rule = Rule::SelectionSize { maximum };
        assert_eq!(rule.accepts(text), state != Validation::Invalid);
        assert_eq!(rule.acceptable(text), state == Validation::Acceptable);
    }
}

/// 【选区尺寸测试】【字体布局】使用原版参考家族对照全部字段与图标区域，数值变化不能改变面板尺寸
#[test]
fn compact_hud_dimensions_match_real_qt_widget() {
    let reference = reference();
    let mut fonts = cosmic_text::FontSystem::new();
    fonts
        .db_mut()
        .set_sans_serif_family(reference["font"].as_str().unwrap());
    let layout = Layout::new(&mut fonts, Language::English);
    let expected = size(&reference["hud_size"]);
    assert_eq!(layout.size, (expected.0 as f32, expected.1 as f32));
    for (name, actual) in [
        ("width", layout.fields[0]),
        ("height", layout.fields[1]),
        ("times", layout.times),
        ("unit", layout.unit),
        ("separator", layout.separator),
        ("lock", layout.lock),
        ("ratio", layout.ratio),
    ] {
        assert_eq!(actual, window_rect(&reference["hud_rects"][name]), "{name}");
    }
}

/// 【选区尺寸测试】【明暗配色】无参数，校验浅色 Qt 参考和深色桌面主题的十一种颜色
#[test]
fn hud_colors_match_both_production_palettes() {
    let reference = reference();
    let dark = serde_json::json!({
        "text": [236, 236, 239, 255], "muted": [152, 152, 162, 255],
        "hover": [255, 255, 255, 24], "fill": [24, 24, 27, 236],
        "border": [255, 255, 255, 26], "separator": [255, 255, 255, 32],
        "accent": [76, 139, 245, 255], "editor_text": [250, 250, 252, 255],
        "editor_fill": [255, 255, 255, 20], "editor_border": [76, 139, 245, 170],
        "editor_selection": [76, 139, 245, 110]
    });
    for (name, mode, expected) in [
        ("light", Mode::Light, &reference["palettes"]["light"]),
        ("dark", Mode::Dark, &dark),
    ] {
        let palette = Colors::new(mode);
        for (key, Rgba(r, g, b, a)) in [
            ("text", palette.text),
            ("muted", palette.muted),
            ("hover", palette.hover),
            ("fill", palette.fill),
            ("border", palette.border),
            ("separator", palette.separator),
            ("accent", palette.accent),
            ("editor_text", palette.editor_text),
            ("editor_fill", palette.editor_fill),
            ("editor_border", palette.editor_border),
            ("editor_selection", palette.editor_selection),
        ] {
            assert_eq!(
                serde_json::json!([r, g, b, a]),
                expected[key],
                "{name}: {key}"
            );
        }
    }
}
