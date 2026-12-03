//! 【文字识别引擎】【透视裁切】通过四点单应变换与双线性采样提取旋转文本框图像

use image::RgbImage;

use crate::EngineError;

/// 【文字识别引擎】【旋转框裁切】将 img 中按左上、右上、右下、左下排列的四点 quad 透视矫正为水平文本行图像
pub fn crop_rotated_quad(img: &RgbImage, quad: &[(f32, f32); 4]) -> Result<RgbImage, EngineError> {
    if img.width() == 0 || img.height() == 0 {
        return Err(EngineError::new("cannot crop from empty image"));
    }

    // 1. 【文字识别引擎】【旋转框裁切】由上下左右四条边长确定矫正后目标矩形宽高
    let top_w = (quad[1].0 - quad[0].0).hypot(quad[1].1 - quad[0].1);
    let bottom_w = (quad[2].0 - quad[3].0).hypot(quad[2].1 - quad[3].1);
    let left_h = (quad[3].0 - quad[0].0).hypot(quad[3].1 - quad[0].1);
    let right_h = (quad[2].0 - quad[1].0).hypot(quad[2].1 - quad[1].1);

    let dst_w = top_w.max(bottom_w).round().max(1.0) as u32;
    let dst_h = left_h.max(right_h).round().max(1.0) as u32;

    // 2. 【文字识别引擎】【旋转框裁切】求解目标矩形到原图四点的逆单应矩阵，退化时回退轴对齐裁切
    let dst_pts = [
        (0.0, 0.0),
        (dst_w.saturating_sub(1) as f32, 0.0),
        (
            dst_w.saturating_sub(1) as f32,
            dst_h.saturating_sub(1) as f32,
        ),
        (0.0, dst_h.saturating_sub(1) as f32),
    ];
    let mut warped = if let Some(h) = solve_homography(&dst_pts, quad) {
        warp_bilinear(img, dst_w, dst_h, &h)
    } else {
        fallback_axis_aligned_crop(img, quad)?
    };

    // 3. 【文字识别引擎】【旋转框裁切】遵循 PaddleOCR 惯例，高宽比达到 1.5 以上时逆时针旋转 90 度
    if warped.height() as f32 / warped.width().max(1) as f32 >= 1.5 {
        warped = image::imageops::rotate270(&warped);
    }
    Ok(warped)
}

/// 【文字识别引擎】【单应求解】用高斯消元求解从 src 四点映射到 dst 四点的 3x3 透视变换矩阵（归一化 h22 = 1）
fn solve_homography(src: &[(f32, f32); 4], dst: &[(f32, f32); 4]) -> Option<[f64; 9]> {
    let mut a = [[0.0f64; 9]; 8];
    for i in 0..4 {
        let (x, y) = (f64::from(src[i].0), f64::from(src[i].1));
        let (u, v) = (f64::from(dst[i].0), f64::from(dst[i].1));
        let r0 = i * 2;
        let r1 = r0 + 1;
        a[r0] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
        a[r1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
    }

    for col in 0..8 {
        let mut pivot = col;
        let mut max_val = a[col][col].abs();
        for (row, rdata) in a.iter().enumerate().skip(col + 1) {
            let v = rdata[col].abs();
            if v > max_val {
                max_val = v;
                pivot = row;
            }
        }
        if max_val < 1e-10 {
            return None;
        }
        if pivot != col {
            a.swap(col, pivot);
        }
        let diag = a[col][col];
        for entry in a[col].iter_mut().skip(col) {
            *entry /= diag;
        }
        for row in 0..8 {
            if row == col {
                continue;
            }
            let factor = a[row][col];
            if factor.abs() < 1e-15 {
                continue;
            }
            let pivot_row = a[col];
            for (dst, &src) in a[row][col..9].iter_mut().zip(&pivot_row[col..9]) {
                *dst -= factor * src;
            }
        }
    }

    Some([
        a[0][8], a[1][8], a[2][8], a[3][8], a[4][8], a[5][8], a[6][8], a[7][8], 1.0,
    ])
}

/// 【文字识别引擎】【双线性透视采样】按逆单应矩阵 h 将 src 采样为宽 dst_w、高 dst_h 的 RGB 图像
fn warp_bilinear(src: &RgbImage, dst_w: u32, dst_h: u32, h: &[f64; 9]) -> RgbImage {
    let sw = src.width() as usize;
    let sh = src.height() as usize;
    let max_x = (sw - 1) as f64;
    let max_y = (sh - 1) as f64;
    let raw = src.as_raw();
    let mut out = vec![0u8; (dst_w as usize) * (dst_h as usize) * 3];

    for dy in 0..dst_h {
        let yf = f64::from(dy);
        let dst_row = (dy as usize) * (dst_w as usize) * 3;
        for dx in 0..dst_w {
            let xf = f64::from(dx);
            let denom = h[6] * xf + h[7] * yf + h[8];
            let (sx, sy) = if denom.abs() > 1e-10 {
                (
                    ((h[0] * xf + h[1] * yf + h[2]) / denom).clamp(0.0, max_x),
                    ((h[3] * xf + h[4] * yf + h[5]) / denom).clamp(0.0, max_y),
                )
            } else {
                (0.0, 0.0)
            };

            let x0 = sx.floor() as usize;
            let y0 = sy.floor() as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let y1 = (y0 + 1).min(sh - 1);
            let wx = sx - x0 as f64;
            let wy = sy - y0 as f64;

            let p00 = (y0 * sw + x0) * 3;
            let p10 = (y0 * sw + x1) * 3;
            let p01 = (y1 * sw + x0) * 3;
            let p11 = (y1 * sw + x1) * 3;
            let dst_idx = dst_row + (dx as usize) * 3;
            for c in 0..3 {
                let top = f64::from(raw[p00 + c]) * (1.0 - wx) + f64::from(raw[p10 + c]) * wx;
                let bot = f64::from(raw[p01 + c]) * (1.0 - wx) + f64::from(raw[p11 + c]) * wx;
                let val = (top * (1.0 - wy) + bot * wy).round().clamp(0.0, 255.0);
                out[dst_idx + c] = val as u8;
            }
        }
    }

    RgbImage::from_raw(dst_w, dst_h, out).expect("warped RGB buffer matches dimensions")
}

/// 【文字识别引擎】【轴对齐回退】当四点退化无法求逆单应矩阵时，按外接矩形直接裁切 img
fn fallback_axis_aligned_crop(
    img: &RgbImage,
    quad: &[(f32, f32); 4],
) -> Result<RgbImage, EngineError> {
    let min_x = quad
        .iter()
        .map(|p| p.0)
        .fold(f32::INFINITY, f32::min)
        .floor()
        .max(0.0) as u32;
    let min_y = quad
        .iter()
        .map(|p| p.1)
        .fold(f32::INFINITY, f32::min)
        .floor()
        .max(0.0) as u32;
    let max_x = quad
        .iter()
        .map(|p| p.0)
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil()
        .min(img.width() as f32) as u32;
    let max_y = quad
        .iter()
        .map(|p| p.1)
        .fold(f32::NEG_INFINITY, f32::max)
        .ceil()
        .min(img.height() as f32) as u32;
    if max_x <= min_x || max_y <= min_y {
        return Err(EngineError::new("degenerate quad produces empty crop"));
    }
    Ok(image::imageops::crop_imm(img, min_x, min_y, max_x - min_x, max_y - min_y).to_image())
}
