//! 【文字识别引擎】【单元测试】覆盖预处理、DBNet 框提取、透视裁切与 CTC 解码核心逻辑

use image::{Rgb, RgbImage};

use crate::crop::crop_rotated_quad;
use crate::ctc::{Charset, decode};
use crate::dbnet::{DetectConfig, MapGeometry, extract_boxes, minimum_area_rect, order_quad};
use crate::preprocess::{REC_HEIGHT, prepare_detection, prepare_recognition};

#[test]
fn detection_preprocess_pads_to_multiple_of_32_and_normalizes_imagenet() {
    let img = RgbImage::from_pixel(50, 20, Rgb([255, 0, 128]));
    let prepared = prepare_detection(&img, 960);
    assert_eq!(prepared.valid_width, 50);
    assert_eq!(prepared.valid_height, 20);
    assert_eq!(prepared.padded_width, 64);
    assert_eq!(prepared.padded_height, 32);
    let plane = 64 * 32;
    assert_eq!(prepared.tensor.len(), plane * 3);
    // 顶部有效像素应为 ImageNet 归一化值，右侧补零区域保持 0.0
    assert!((prepared.tensor[0] - (1.0 - 0.485) / 0.229).abs() < 1e-4);
    assert!((prepared.tensor[plane] - (-0.456 / 0.224)).abs() < 1e-4);
    assert_eq!(prepared.tensor[60], 0.0);
}

#[test]
fn recognition_preprocess_scales_height_to_48_and_maps_to_signed_range() {
    let img = RgbImage::from_pixel(100, 24, Rgb([255, 0, 128]));
    let prepared = prepare_recognition(&img);
    assert_eq!(prepared.height, REC_HEIGHT);
    assert_eq!(prepared.width, 200);
    let plane = 200 * 48;
    assert!((prepared.tensor[0] - 1.0).abs() < 1e-4);
    assert!((prepared.tensor[plane] + 1.0).abs() < 1e-4);
}

#[test]
fn dbnet_extracts_box_from_probability_blob_and_scales_to_original() {
    let map_w = 64u32;
    let map_h = 32u32;
    let mut probs = vec![0.0f32; (map_w * map_h) as usize];
    for y in 10..20 {
        for x in 12..44 {
            probs[(y * map_w + x) as usize] = 0.9;
        }
    }
    let boxes = extract_boxes(
        &probs,
        MapGeometry {
            map_w,
            map_h,
            valid_w: map_w,
            valid_h: map_h,
            orig_w: 128,
            orig_h: 64,
        },
        &DetectConfig::default(),
    );
    assert_eq!(boxes.len(), 1);
    let b = &boxes[0];
    assert!(b.score > 0.8);
    // 扩展并按 2x 映射到原图后，水平范围应覆盖原核心区域 [24..88]
    assert!(b.points[0].0 <= 24.0);
    assert!(b.points[1].0 >= 86.0);
    assert!(b.points[0].1 <= 20.0);
    assert!(b.points[2].1 >= 38.0);
}

#[test]
fn minimum_area_rect_and_order_quad_preserve_clockwise_corners() {
    let pts = [(10.0, 20.0), (50.0, 20.0), (50.0, 40.0), (10.0, 40.0)];
    let rect = minimum_area_rect(&pts).expect("valid rectangle");
    assert!((rect.width * rect.height - 800.0).abs() < 1.0);
    let ordered = order_quad([(50.0, 40.0), (10.0, 20.0), (10.0, 40.0), (50.0, 20.0)]);
    assert_eq!(ordered[0], (10.0, 20.0));
    assert_eq!(ordered[1], (50.0, 20.0));
    assert_eq!(ordered[2], (50.0, 40.0));
    assert_eq!(ordered[3], (10.0, 40.0));
}

#[test]
fn perspective_crop_extracts_horizontal_and_rotates_vertical_text() {
    let mut img = RgbImage::from_pixel(100, 100, Rgb([10, 20, 30]));
    for y in 20..40 {
        for x in 10..70 {
            img.put_pixel(x, y, Rgb([200, 150, 100]));
        }
    }
    let horiz = crop_rotated_quad(
        &img,
        &[(10.0, 20.0), (69.0, 20.0), (69.0, 39.0), (10.0, 39.0)],
    )
    .expect("horizontal crop");
    assert_eq!(horiz.width(), 59);
    assert_eq!(horiz.height(), 19);
    assert_eq!(horiz.get_pixel(25, 10).0, [200, 150, 100]);

    // 高度远大于宽度的竖排框应自动旋转为水平长条
    let vert = crop_rotated_quad(
        &img,
        &[(10.0, 10.0), (24.0, 10.0), (24.0, 70.0), (10.0, 70.0)],
    )
    .expect("vertical crop");
    assert!(vert.width() > vert.height());
}

#[test]
fn ctc_decode_handles_blanks_duplicates_spaces_and_multi_scalar_tokens() {
    let charset = Charset::parse("a\nb\ne\u{0301}\n").expect("valid charset");
    // 索引分布: 0=blank, 1="a", 2="b", 3="e\u{0301}", 4=" "
    assert_eq!(charset.len(), 5);
    let num_classes = 5;
    let seq = [1usize, 1, 0, 2, 4, 3];
    let mut logits = vec![0.01f32; seq.len() * num_classes];
    for (t, &cls) in seq.iter().enumerate() {
        logits[t * num_classes + cls] = 0.95;
    }
    let rec = decode(&logits, &[1, seq.len(), num_classes], &charset, 1.0).expect("decode");
    assert_eq!(rec.text, "ab e\u{0301}");
    assert_eq!(rec.char_positions.len(), rec.text.chars().count());
    assert!((rec.confidence - 0.95).abs() < 1e-4);
    assert!(rec.char_positions.windows(2).all(|w| w[0] <= w[1]));
}
