//! 【标注选框】【圆角把手】统一右上角控制点的绘制位置、命中和原图半径换算

use super::{
    body_hit,
    chrome::{self, Point},
    region_frame,
};
use crate::{
    features::{
        annotation_style::window::WindowUnits, filter::FilterMode, magnifier::MagnifierShape,
    },
    types::{Annotation, AnnotationShape, MarkerShape},
};

// 【标注选框】【圆弧偏移】四分之一圆弧在角平分线上的交点距两边均为此比例乘半径
const ARC_OFFSET: f32 = 1.0 - std::f32::consts::FRAC_1_SQRT_2;

/// 【标注选框】【半径读取】按 shape 返回原图像素半径，无圆角字段时返回空值
pub(crate) fn radius(shape: &AnnotationShape) -> Option<f32> {
    match shape {
        AnnotationShape::Rectangle { radius, .. } | AnnotationShape::Marker { radius, .. } => {
            Some(*radius)
        }
        AnnotationShape::Redact { filter } => Some(filter.radius),
        AnnotationShape::Magnifier { magnifier } => Some(magnifier.radius),
        _ => None,
    }
}

/// 【标注选框】【半径更新】把已限制的原图半径 value 写入 shape，保持其他属性不变，无返回值
pub(crate) fn set(shape: &mut AnnotationShape, value: f32) {
    match shape {
        AnnotationShape::Rectangle { radius, .. } | AnnotationShape::Marker { radius, .. } => {
            *radius = value
        }
        AnnotationShape::Redact { filter } => filter.radius = value,
        AnnotationShape::Magnifier { magnifier } => magnifier.radius = value,
        _ => {}
    }
}

struct Corner {
    origin: Point,
    scale: f32,
    limit: f32,
    radius: f32,
}

/// 【标注选框】【局部几何】按 ann 返回可调圆角的右上角、原图比例与半径范围，不适用时返回空值
fn corner(ann: &Annotation) -> Option<Corner> {
    let (rect, scale) = match ann.shape {
        AnnotationShape::Rectangle { .. }
        | AnnotationShape::Marker {
            kind: MarkerShape::Square,
            ..
        } => (chrome::bounds(ann)?, ann.style_units().canvas(1.0)),
        AnnotationShape::Redact { filter } if filter.mode != FilterMode::FocusEllipse => {
            (filter.rect()?, filter.style_scale)
        }
        AnnotationShape::Magnifier { magnifier }
            if magnifier.shape == MagnifierShape::Rectangle =>
        {
            (magnifier.lens_rect()?, magnifier.pixel_scale.recip())
        }
        _ => return None,
    };
    let limit = rect.width().min(rect.height()) / (2.0 * scale);
    Some(Corner {
        origin: (rect.right(), rect.top()),
        scale,
        limit,
        radius: radius(&ann.shape)?,
    })
}

/// 【标注选框】【圆角定位】按 ann 和窗口比例 window 返回旋转后的把手中心，过小的图形保留中心移动空间
pub(crate) fn position(ann: &Annotation, window: WindowUnits) -> Option<Point> {
    let corner = corner(ann)?;
    let half = corner.limit * corner.scale;
    if half < window.canvas(20.0) {
        return None;
    }
    let inset = window.canvas(14.0).min(half * 0.4)
        + ARC_OFFSET * corner.radius.min(corner.limit) * corner.scale;
    let point = (corner.origin.0 - inset, corner.origin.1 + inset);
    Some(if ann.uses_generic_rotation() {
        ann.to_visual(point)
    } else {
        region_frame::visual(ann, point)
    })
}

/// 【标注选框】【圆角拖动】将画布起点 start 到 current 的位移投影到原标注 ann 的内角平分线，返回原图半径
pub(crate) fn dragged(ann: &Annotation, start: (f64, f64), current: (f64, f64)) -> Option<f32> {
    let corner = corner(ann)?;
    let local = |point: (f64, f64)| body_hit::local_point(ann, (point.0 as f32, point.1 as f32));
    let (x, y) = local(start);
    let (u, v) = local(current);
    let delta = ((x - u + v - y) / (2.0 * ARC_OFFSET * corner.scale)).round();
    // 1. 【标注选框】【无效拖动】回到起点时保留原始属性，包括超过当前短边一半的预设值
    let limit = crate::features::shape::radius(corner.limit);
    let initial = corner.radius.min(limit);
    let value = (initial + delta).clamp(0.0, limit);
    Some(if value == initial {
        corner.radius
    } else {
        value
    })
}
