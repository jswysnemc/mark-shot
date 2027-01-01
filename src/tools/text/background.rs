//! 【文字标注】【背景绘制】文字背景使用独立透明度、原版四像素圆角，不继承正文透明度

use crate::features::text::{TextAppearance, callout};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, PixmapMut, Rect, Transform};

/// 【文字标注】【背景绘制】将 appearance 绘入 pixmap 的物理范围 bounds，ink 提供前景色，scale 为画布倍率，无返回值
pub(super) fn draw(
    pixmap: &mut PixmapMut<'_>,
    bounds: Rect,
    appearance: &TextAppearance,
    ink: Color,
    scale: f32,
) {
    let unit = appearance.size_scale * scale;
    let color = if appearance.callout.is_some() && appearance.background.alpha() == 0.0 {
        callout::contrast(ink)
    } else {
        appearance.background
    };
    let radius = if appearance.callout.is_some() {
        (6.0 * unit).min(bounds.width().min(bounds.height()) * 0.25)
    } else {
        4.0 * unit
    };
    if color.alpha() <= 0.0 {
        return;
    }
    if let Some(path) =
        crate::renderer::paths::rounded_rect_path(&bounds, radius, true, true, true, true)
    {
        // 1. 【文字气泡】【单次填充】同一条路径绘制框和指针，避免半透明接缝
        let path = if let Some(tip) = appearance.callout {
            let tail = tip.tail(bounds, unit);
            let [a, b] = tail.base;
            let mut builder = PathBuilder::new();
            builder.push_path(&path);
            builder.move_to(a.0, a.1);
            builder.line_to(tail.tip.0, tail.tip.1);
            builder.line_to(b.0, b.1);
            builder.close();
            builder.finish().unwrap_or(path)
        } else {
            path
        };
        let mut paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        paint.set_color(color);
        pixmap.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}
