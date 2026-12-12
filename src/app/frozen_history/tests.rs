//! 【历史截图测试】【重选与贴图】验证历史原件、贴图范围和冻结像素的映射

use super::*;
use tiny_skia::{Color, Rect};

/// 【历史截图测试】【显示布局】用横坐标 x、逻辑宽高和 scale 创建显示器，返回无需原生窗口的布局
fn screen(x: i32, width: i32, height: i32, scale: f32) -> Placement {
    Placement {
        position: (x, 0),
        size: (width, height),
        scale,
        native_size: None,
    }
}

/// 【历史截图测试】【冻结原件】按 width 和 height 创建不透明蓝色原件，返回无初始选区的重选来源
fn source(width: u32, height: u32) -> Source {
    let mut background = Pixmap::new(width, height).unwrap();
    background.fill(Color::from_rgba8(20, 40, 80, 255));
    Source {
        background,
        selection: None,
        pin: None,
    }
}

/// 【历史截图测试】【选区还原】按保存的原图像素恢复位置，窗口负原点和分数倍率不影响贴图像素
#[test]
fn pin_restores_original_crop_and_marks_on_the_frozen_desktop() {
    let original = source(800, 600).background;
    let area = IntRect::from_xywh(125, 100, 250, 150).unwrap();
    let png = region::attach(original.encode_png().unwrap(), area);
    let mut image = Pixmap::new(250, 150).unwrap();
    image.fill(Color::from_rgba8(250, 20, 40, 255));
    let desktop = Source::restore(&png, image, "selected".into())
        .unwrap()
        .layout(vec![screen(-640, 640, 480, 1.25)], 0)
        .unwrap();
    assert_eq!(
        desktop.selection,
        Rect::from_xywh(-540.0, 80.0, 200.0, 120.0)
    );
    assert!(desktop.file.is_none());
    assert!(desktop.windows.is_empty());
    assert_eq!(
        desktop.captures[0].pixmap.pixel(124, 100),
        original.pixel(124, 100)
    );
    assert_eq!(
        desktop.captures[0].pixmap.pixel(125, 100).unwrap().red(),
        250
    );
    assert_eq!(
        desktop.captures[0].pixmap.pixel(375, 100),
        original.pixel(375, 100)
    );
    assert_eq!(Pixmap::decode_png(&png).unwrap().data(), original.data());
}

/// 【历史截图测试】【独立重选】相同原图通过重选入口打开时忽略原选区，不进入窗口或贴图替换流程
#[test]
fn reselect_starts_with_no_crop_or_live_pixels() {
    let original = source(640, 480).background;
    let png = region::attach(
        original.encode_png().unwrap(),
        IntRect::from_xywh(90, 80, 70, 60).unwrap(),
    );
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), png).unwrap();
    let launch = Launch {
        image: Some(file.path().to_owned()),
        reselect: true,
        ..Default::default()
    };
    let desktop = Source::load(&launch)
        .unwrap()
        .unwrap()
        .layout(vec![screen(0, 640, 480, 1.0)], 0)
        .unwrap();
    assert_eq!(desktop.selection, None);
    assert!(desktop.file.is_none() && desktop.pin.is_none());
    assert_eq!(desktop.captures[0].pixmap.data(), original.data());
    assert!(
        Source::load(&Launch {
            reselect: false,
            ..launch
        })
        .unwrap()
        .is_none()
    );
}

/// 【历史截图测试】【多屏展开】历史工作区按负坐标和各自宽度拆回两块原生截图
#[test]
fn matching_desktop_splits_the_original_at_output_boundaries() {
    let mut history = source(1100, 400);
    history.selection = IntRect::from_xywh(450, 70, 100, 50);
    let desktop = history
        .layout(
            vec![screen(-500, 500, 400, 1.0), screen(0, 600, 400, 1.0)],
            1,
        )
        .unwrap();
    assert_eq!(desktop.targets, [0, 1]);
    assert_eq!(desktop.captures[0].pixmap.width(), 500);
    assert_eq!(desktop.captures[1].pixmap.width(), 600);
    assert_eq!(desktop.selection, Rect::from_xywh(-50.0, 70.0, 100.0, 50.0));
}

/// 【历史截图测试】【异屏导出】旧屏幕比例不同时完整显示历史图，选区可映射回原始分辨率
#[test]
fn fitted_overlay_exports_the_original_pixel_grid() {
    let mut history = source(1200, 600);
    let area = IntRect::from_xywh(100, 40, 400, 200).unwrap();
    history.selection = Some(area);
    let desktop = history.layout(vec![screen(0, 600, 400, 1.0)], 0).unwrap();
    let file = desktop.file.unwrap();
    assert_eq!(
        file.viewport,
        Rect::from_xywh(0.0, 50.0, 600.0, 300.0).unwrap()
    );
    assert_eq!(
        file.source_region(desktop.selection.unwrap())
            .unwrap()
            .bounds,
        area
    );
}
