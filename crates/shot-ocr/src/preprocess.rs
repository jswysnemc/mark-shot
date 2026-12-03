//! 【文字识别引擎】【图像预处理】完成 DBNet 检测缩放补边与 CTC 识别等比缩放及 NCHW RGB 归一化

use image::{RgbImage, imageops::FilterType};

/// PP-OCRv5 DBNet 检测模型 ImageNet 均值
const DET_MEAN: [f32; 3] = [0.485, 0.456, 0.406];
/// PP-OCRv5 DBNet 检测模型 ImageNet 标准差
const DET_STD: [f32; 3] = [0.229, 0.224, 0.225];
/// PP-OCRv5 识别模型固定输入高度
pub(crate) const REC_HEIGHT: u32 = 48;
/// PP-OCRv5 识别模型最大输入宽度，防止极长行张量过大
const REC_MAX_WIDTH: u32 = 3200;

/// 【文字识别引擎】【检测输入】保存检测模型的 NCHW 浮点张量及有效区域与补边尺寸
pub(crate) struct PreparedDetection {
    pub(crate) tensor: Vec<f32>,
    pub(crate) padded_width: u32,
    pub(crate) padded_height: u32,
    pub(crate) valid_width: u32,
    pub(crate) valid_height: u32,
}

/// 【文字识别引擎】【识别输入】保存识别模型的 NCHW 浮点张量、输入尺寸与有效宽度占比
pub(crate) struct PreparedRecognition {
    pub(crate) tensor: Vec<f32>,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) valid_width_ratio: f32,
}

/// 【文字识别引擎】【检测预处理】按 max_side_len 限制最长边、向上对齐至 32 倍数并按 ImageNet 参数归一化，返回 NCHW 张量
pub(crate) fn prepare_detection(img: &RgbImage, max_side_len: u32) -> PreparedDetection {
    let (orig_w, orig_h) = img.dimensions();
    let max_side = max_side_len.max(32);

    // 1. 【文字识别引擎】【检测预处理】仅在超出最大边长时等比缩小，保持小图文本清晰度
    let resized_owner;
    let src = if orig_w.max(orig_h) > max_side {
        let scale = f64::from(max_side) / f64::from(orig_w.max(orig_h));
        let new_w = ((f64::from(orig_w) * scale).round() as u32).max(1);
        let new_h = ((f64::from(orig_h) * scale).round() as u32).max(1);
        resized_owner = image::imageops::resize(img, new_w, new_h, FilterType::Triangle);
        &resized_owner
    } else {
        img
    };

    // 2. 【文字识别引擎】【检测预处理】将宽高向上对齐到 32 的倍数，右侧与底侧补零
    let (valid_w, valid_h) = src.dimensions();
    let padded_w = round_up_32(valid_w);
    let padded_h = round_up_32(valid_h);

    // 3. 【文字识别引擎】【检测预处理】按 RGB 通道写入 NCHW 浮点缓冲区
    let plane = (padded_w as usize) * (padded_h as usize);
    let mut tensor = vec![0.0f32; plane * 3];
    let scale_r = 1.0 / (255.0 * DET_STD[0]);
    let scale_g = 1.0 / (255.0 * DET_STD[1]);
    let scale_b = 1.0 / (255.0 * DET_STD[2]);
    let bias_r = -DET_MEAN[0] / DET_STD[0];
    let bias_g = -DET_MEAN[1] / DET_STD[1];
    let bias_b = -DET_MEAN[2] / DET_STD[2];

    let raw = src.as_raw();
    let vw = valid_w as usize;
    let vh = valid_h as usize;
    let pw = padded_w as usize;
    for y in 0..vh {
        let src_row = y * vw * 3;
        let dst_row = y * pw;
        for x in 0..vw {
            let s = src_row + x * 3;
            let d = dst_row + x;
            tensor[d] = f32::from(raw[s]) * scale_r + bias_r;
            tensor[plane + d] = f32::from(raw[s + 1]) * scale_g + bias_g;
            tensor[plane * 2 + d] = f32::from(raw[s + 2]) * scale_b + bias_b;
        }
    }

    PreparedDetection {
        tensor,
        padded_width: padded_w,
        padded_height: padded_h,
        valid_width: valid_w,
        valid_height: valid_h,
    }
}

/// 【文字识别引擎】【识别预处理】将单行裁切图 crop 缩放至 48px 高度并映射到 [-1, 1] NCHW 张量
pub(crate) fn prepare_recognition(crop: &RgbImage) -> PreparedRecognition {
    let (orig_w, orig_h) = crop.dimensions();
    // 1. 【文字识别引擎】【识别预处理】按目标高度 48 等比计算目标宽度并限制最大宽度
    let target_w = ((f64::from(orig_w) * f64::from(REC_HEIGHT) / f64::from(orig_h.max(1))).round()
        as u32)
        .clamp(4, REC_MAX_WIDTH);

    let resized_owner;
    let src = if orig_h == REC_HEIGHT && orig_w == target_w {
        crop
    } else {
        resized_owner = image::imageops::resize(crop, target_w, REC_HEIGHT, FilterType::Triangle);
        &resized_owner
    };

    // 2. 【文字识别引擎】【识别预处理】按 PaddleOCR 识别规范归一化到 [-1, 1] 并写入 NCHW 缓冲区
    let w = target_w as usize;
    let h = REC_HEIGHT as usize;
    let plane = w * h;
    let mut tensor = vec![0.0f32; plane * 3];
    let scale = 2.0 / 255.0;
    let raw = src.as_raw();
    for y in 0..h {
        let src_row = y * w * 3;
        let dst_row = y * w;
        for x in 0..w {
            let s = src_row + x * 3;
            let d = dst_row + x;
            tensor[d] = f32::from(raw[s]) * scale - 1.0;
            tensor[plane + d] = f32::from(raw[s + 1]) * scale - 1.0;
            tensor[plane * 2 + d] = f32::from(raw[s + 2]) * scale - 1.0;
        }
    }

    PreparedRecognition {
        tensor,
        width: target_w,
        height: REC_HEIGHT,
        valid_width_ratio: 1.0,
    }
}

/// 【文字识别引擎】【尺寸对齐】将 value 向上对齐至不小于 32 的 32 倍数并返回结果
#[inline]
pub(crate) fn round_up_32(value: u32) -> u32 {
    value.max(1).div_ceil(32) * 32
}
