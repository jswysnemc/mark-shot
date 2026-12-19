//! 【滚动截图】【缩略图像】用双线性采样缩小长图，并以圆角蒙版与发丝边框裁切到预览槽位

use super::super::theme::stroke_hairline;
use crate::{
    renderer::{Painter, paths::rounded_rect_path},
    theme::Rgba,
};
use shot_stitch::StitchedView;
use tiny_skia::{FillRule, Mask, Pixmap, PremultipliedColorU8, Rect, Transform};

/// 【滚动截图】【圆角图像】按 image、rect、factor 与 origin 采样可见区域，应用圆角和描边后绘制到 p，无返回值
pub(super) fn draw_rounded(
    p: &mut Painter<'_>,
    image: StitchedView<'_>,
    rect: Rect,
    factor: f32,
    origin: (f32, f32),
    radius: f32,
    border: Rgba,
) {
    if !factor.is_finite()
        || factor <= 0.0
        || image.width() <= 0
        || image.height() <= 0
        || rect.width() < 1.0
        || rect.height() < 1.0
    {
        return;
    }
    let scale = p.scale();
    let width = (rect.width() * scale).round().max(1.0) as u32;
    let height = (rect.height() * scale).round().max(1.0) as u32;
    let Some(mut pixels) = raster(image, rect, factor, origin, width, height) else {
        return;
    };
    apply_round_mask(&mut pixels, radius * scale);
    let (x, y) = p.to_px(rect.left(), rect.top());
    p.draw_pixmap(x.round() as i32, y.round() as i32, &pixels);
    stroke_hairline(p, rect, radius, border);
}

/// 【滚动截图】【采样光栅】按 rect、factor、origin 与目标物理尺寸生成平滑采样像素，大幅缩小时启用二乘二足迹平均
fn raster(
    image: StitchedView<'_>,
    rect: Rect,
    factor: f32,
    origin: (f32, f32),
    width: u32,
    height: u32,
) -> Option<Pixmap> {
    let mut pixmap = Pixmap::new(width, height)?;
    let source_width = (rect.width() / factor).clamp(1.0, image.width() as f32);
    let source_height = (rect.height() / factor).clamp(1.0, image.height() as f32);
    let step_x = source_width / width as f32;
    let step_y = source_height / height as f32;
    // 1. 大幅缩小时按二乘二子采样覆盖原图足迹，轻度缩放或放大时使用双线性插值
    let supersample = step_x.max(step_y) > 2.0;
    let dst = pixmap.pixels_mut();
    for y in 0..height {
        let base_y = origin.1 + (y as f32 + 0.5) * step_y - 0.5;
        for x in 0..width {
            let base_x = origin.0 + (x as f32 + 0.5) * step_x - 0.5;
            let rgb = if supersample {
                let mut sum = [0.0_f32; 3];
                for offset_y in [-0.25_f32, 0.25] {
                    for offset_x in [-0.25_f32, 0.25] {
                        let sample = nearest_rgb(
                            image,
                            base_x + offset_x * step_x,
                            base_y + offset_y * step_y,
                        );
                        for channel in 0..3 {
                            sum[channel] += sample[channel];
                        }
                    }
                }
                [sum[0] * 0.25, sum[1] * 0.25, sum[2] * 0.25]
            } else {
                bilinear(image, base_x, base_y)
            };
            // 2. 每个局部样本最终都映射为不透明像素，超出边界的子采样坐标已在采样函数内钳制
            if let Some(pixel) = PremultipliedColorU8::from_rgba(
                channel_u8(rgb[0]),
                channel_u8(rgb[1]),
                channel_u8(rgb[2]),
                255,
            ) {
                dst[(y * width + x) as usize] = pixel;
            }
        }
    }
    Some(pixmap)
}

/// 【滚动截图】【最近采样】按连续原图坐标 x、y 四舍五入并钳制到有效范围，返回 RGB 浮点分量
fn nearest_rgb(image: StitchedView<'_>, x: f32, y: f32) -> [f32; 3] {
    let px = (x.round() as i32).clamp(0, image.width() - 1);
    let py = (y.round() as i32).clamp(0, image.height() - 1);
    pixel_rgb(image, px, py)
}

/// 【滚动截图】【双线性采样】按连续原图坐标 x、y 读取相邻四像素并插值，返回 RGB 浮点分量
fn bilinear(image: StitchedView<'_>, x: f32, y: f32) -> [f32; 3] {
    let max_x = (image.width() - 1).max(0) as f32;
    let max_y = (image.height() - 1).max(0) as f32;
    let x = x.clamp(0.0, max_x);
    let y = y.clamp(0.0, max_y);
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let x1 = (x0 + 1).min(image.width() - 1);
    let y1 = (y0 + 1).min(image.height() - 1);
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let top = mix(pixel_rgb(image, x0, y0), pixel_rgb(image, x1, y0), tx);
    let bottom = mix(pixel_rgb(image, x0, y1), pixel_rgb(image, x1, y1), tx);
    mix(top, bottom, ty)
}

/// 【滚动截图】【像素分量】按 image 与有效坐标 x、y 返回 RGB 浮点分量，无分配
fn pixel_rgb(image: StitchedView<'_>, x: i32, y: i32) -> [f32; 3] {
    let pixel = image.pixel(x, y);
    [
        ((pixel >> 16) & 255) as f32,
        ((pixel >> 8) & 255) as f32,
        (pixel & 255) as f32,
    ]
}

/// 【滚动截图】【颜色混合】按 left、right 与权重 t 线性插值 RGB，返回混合结果
fn mix(left: [f32; 3], right: [f32; 3], t: f32) -> [f32; 3] {
    [
        left[0] + (right[0] - left[0]) * t,
        left[1] + (right[1] - left[1]) * t,
        left[2] + (right[2] - left[2]) * t,
    ]
}

/// 【滚动截图】【通道量化】按浮点分量 value 四舍五入并钳制到 0 至 255，返回字节
fn channel_u8(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

/// 【滚动截图】【圆角蒙版】按半径 radius 对 pixels 应用圆角透明度裁切，无返回值
fn apply_round_mask(pixels: &mut Pixmap, radius: f32) {
    let (width, height) = (pixels.width(), pixels.height());
    let Some(rect) = Rect::from_xywh(0.0, 0.0, width as f32, height as f32) else {
        return;
    };
    let radius = radius
        .max(0.0)
        .min(width as f32 * 0.5)
        .min(height as f32 * 0.5);
    let Some(path) = rounded_rect_path(&rect, radius, true, true, true, true) else {
        return;
    };
    let Some(mut mask) = Mask::new(width, height) else {
        return;
    };
    mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
    pixels.apply_mask(&mask);
}
