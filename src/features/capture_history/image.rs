//! 【截图历史】【图片适配】等比适配图片到给定区域，并以圆角蒙版合成到画布

use crate::renderer::paths::rounded_rect_path;
use tiny_skia::{FillRule, FilterQuality, Mask, Pixmap, PixmapPaint, Rect, Transform};

/// 【截图历史】【适配矩形】按 bounds、width 与 height 返回等比居中矩形，无有效尺寸时返回空值
pub(super) fn fitted(bounds: Rect, width: u32, height: u32) -> Option<Rect> {
    if width == 0 || height == 0 || bounds.width() < 1.0 || bounds.height() < 1.0 {
        return None;
    }
    let fit = (bounds.width() / width as f32).min(bounds.height() / height as f32);
    let (w, h) = (width as f32 * fit, height as f32 * fit);
    Rect::from_xywh(
        bounds.left() + (bounds.width() - w) * 0.5,
        bounds.top() + (bounds.height() - h) * 0.5,
        w.max(1.0),
        h.max(1.0),
    )
}

/// 【截图历史】【圆角图片】按 image、bounds、scale 与 radius 将等比适配的图片合成到 canvas，返回实际绘制矩形
pub(super) fn rounded(
    canvas: &mut Pixmap,
    image: &Pixmap,
    bounds: Rect,
    scale: f32,
    radius: f32,
) -> Option<Rect> {
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let draw = fitted(bounds, image.width(), image.height())?;
    let width = (draw.width() * scale).round().max(1.0) as u32;
    let height = (draw.height() * scale).round().max(1.0) as u32;
    let mut layer = Pixmap::new(width, height)?;
    let fit = draw.width() / image.width() as f32;
    layer.draw_pixmap(
        0,
        0,
        image.as_ref(),
        &PixmapPaint {
            quality: FilterQuality::Bilinear,
            ..Default::default()
        },
        Transform::from_scale(fit * scale, fit * scale),
        None,
    );
    // 1. 使用圆角蒙版裁切临时图层，避免缩略图或预览图出现直角硬边
    if let Some(mask_rect) = Rect::from_xywh(0.0, 0.0, width as f32, height as f32) {
        let radius = (radius * scale)
            .max(0.0)
            .min(width as f32 * 0.5)
            .min(height as f32 * 0.5);
        if let Some(path) = rounded_rect_path(&mask_rect, radius, true, true, true, true)
            && let Some(mut mask) = Mask::new(width, height)
        {
            mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
            layer.apply_mask(&mask);
        }
    }
    canvas.draw_pixmap(
        (draw.left() * scale).round() as i32,
        (draw.top() * scale).round() as i32,
        layer.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    Some(draw)
}
