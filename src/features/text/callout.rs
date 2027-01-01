//! 【文字气泡】【指向几何】指向点相对文字框中心保存，不改变排版宽度和旋转中心

use crate::types::{Annotation, AnnotationShape};
use tiny_skia::{Color, Rect};

type Point = (f32, f32);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Tip {
    #[default]
    Auto,
    Offset(Point),
}

pub struct Tail {
    pub tip: Point,
    pub base: [Point; 2],
}

/// 【文字气泡】【自动底色】按文字前景色 ink 返回对比底色，不覆盖用户保存的透明背景
pub fn contrast(ink: Color) -> Color {
    if ink.red() * 0.299 + ink.green() * 0.587 + ink.blue() * 0.114 > 0.52 {
        Color::from_rgba8(22, 36, 54, 255)
    } else {
        Color::from_rgba8(250, 250, 250, 255)
    }
}

/// 【文字气泡】【中心位置】按文字背景 bounds 返回局部中心
fn center(bounds: Rect) -> Point {
    (
        bounds.left() + bounds.width() * 0.5,
        bounds.top() + bounds.height() * 0.5,
    )
}

impl Tip {
    /// 【文字气泡】【轮廓计算】按背景 bounds 和原图倍率 scale 返回顺时针三角形，底边避开圆角
    pub fn tail(self, bounds: Rect, scale: f32) -> Tail {
        let (x, y) = center(bounds);
        let (w, h) = (bounds.width() * 0.5, bounds.height() * 0.5);
        let (dx, dy) = match self {
            Self::Auto => (-0.48 * w, h + 32.0 * scale),
            Self::Offset((u, v)) => (u * scale, v * scale),
        };
        // 1. 【文字气泡】【贴边】按中心射线选择边缘，拖进文字框时保留可操作的短指针
        let horizontal = dx.abs() * h > dy.abs() * w;
        let (along, across, half, edge) = if horizontal {
            (dy, dx, h, w)
        } else {
            (dx, dy, w, h)
        };
        let side = if across < 0.0 { -1.0 } else { 1.0 };
        let length = across.abs().max(edge + 12.0 * scale);
        let width = (8.0 * scale).min(half * 0.35);
        let limit = (half - width - (6.0 * scale).min(half * 0.5)).max(0.0);
        let anchor = (along * edge / length).clamp(-limit, limit);
        let point = |a, b| {
            if horizontal {
                (x + b * side, y + a)
            } else {
                (x + a, y + b * side)
            }
        };
        let delta = if horizontal {
            -side * width
        } else {
            side * width
        };
        Tail {
            tip: point(along, length),
            base: [point(anchor + delta, edge), point(anchor - delta, edge)],
        }
    }
}

/// 【文字气泡】【标注读取】按 ann 返回未旋转的尾部几何，普通文字或其他图形返回空值
pub fn tail(ann: &Annotation) -> Option<Tail> {
    let AnnotationShape::Text {
        frame, appearance, ..
    } = &ann.shape
    else {
        return None;
    };
    Some(
        appearance
            .callout?
            .tail(frame.painted.unwrap_or(ann.bbox), appearance.size_scale),
    )
}

/// 【文字气泡】【控制点】按 ann 返回旋转后的指向位置，普通标注返回空值
pub fn handle(ann: &Annotation) -> Option<Point> {
    Some(ann.to_visual(tail(ann)?.tip))
}

/// 【文字气泡】【尾部命中】判断画布 point 是否位于 ann 的指向三角形内，返回命中结果
pub fn contains(ann: &Annotation, point: Point) -> bool {
    let Some(Tail { tip, base: [a, b] }) = tail(ann) else {
        return false;
    };
    let p = ann.to_unrotated(point);
    let inside = |u: Point, v: Point| (v.0 - u.0) * (p.1 - u.1) >= (v.1 - u.1) * (p.0 - u.0);
    inside(a, tip) && inside(tip, b) && inside(b, a)
}

/// 【文字气泡】【指向拖动】从原始标注 ann 和指针起止位置 start、current 计算原图偏移，回到起点时保留自动模式
pub fn dragged(ann: &Annotation, start: (f64, f64), current: (f64, f64)) -> Option<Tip> {
    let AnnotationShape::Text {
        frame, appearance, ..
    } = &ann.shape
    else {
        return None;
    };
    if start == current {
        return appearance.callout;
    }
    let (x, y) = center(frame.painted.unwrap_or(ann.bbox));
    let tip = handle(ann)?;
    let target = ann.to_unrotated((
        tip.0 + (current.0 - start.0) as f32,
        tip.1 + (current.1 - start.1) as f32,
    ));
    Some(Tip::Offset((
        (target.0 - x) / appearance.size_scale,
        (target.1 - y) / appearance.size_scale,
    )))
}
