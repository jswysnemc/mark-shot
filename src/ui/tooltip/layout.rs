//! 【工具提示】【边缘布局】以按钮为中心，优先避开整个工具栏并限制在当前显示器内

use super::Target;
use tiny_skia::Rect;

const MARGIN: f32 = 8.0;
const GAP: f32 = 8.0;

/// 【工具提示】【位置计算】按 target、文字宽度 width、字号 font 与显示器 size 返回提示矩形；无可用面积时返回空值
#[cfg(test)]
pub(crate) fn place(target: Target, width: f32, font: f32, size: (f32, f32)) -> Option<Rect> {
    place_avoiding(target, width, font, size, None, &[])
}

/// 【工具提示】【避让定位】按 target、尺寸、可选 selection 与 obstacles 选择不遮挡工具栏且远离选区与标注的一侧
pub(crate) fn place_avoiding(
    target: Target,
    width: f32,
    font: f32,
    size: (f32, f32),
    selection: Option<Rect>,
    obstacles: &[Rect],
) -> Option<Rect> {
    let width = (width + 24.0).min(size.0 - MARGIN * 2.0);
    let height = (font * crate::theme::font::line_height() + 16.0).min(size.1 - MARGIN * 2.0);
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let overlap = |a: Rect, b: Rect| {
        a.intersect(&b).map_or(0.0, |rect| {
            f64::from(rect.width()) * f64::from(rect.height())
        })
    };
    let clamp = |x: f32, y: f32| {
        Rect::from_xywh(
            x.clamp(MARGIN, (size.0 - width - MARGIN).max(MARGIN)),
            y.clamp(MARGIN, (size.1 - height - MARGIN).max(MARGIN)),
            width,
            height,
        )
    };
    let center_x = target.cell.left() + (target.cell.width() - width) / 2.0;
    let center_y = target.cell.top() + (target.cell.height() - height) / 2.0;

    // 1. 【工具提示】【双侧候选】横栏比较下/上两侧，竖栏比较右/左两侧，优先不碰工具栏且远离选区与标注的一侧
    let raw_pairs = if target.vertical {
        [
            (target.toolbar.right() + GAP, center_y),
            (target.toolbar.left() - GAP - width, center_y),
        ]
    } else {
        [
            (center_x, target.toolbar.bottom() + GAP),
            (center_x, target.toolbar.top() - GAP - height),
        ]
    };
    let mut best = None;
    let mut minimum = f64::INFINITY;
    for (raw_x, raw_y) in raw_pairs {
        let Some(candidate) = clamp(raw_x, raw_y) else {
            continue;
        };
        let toolbar_hit = overlap(candidate, target.toolbar) * 200.0;
        let obstacle_hit = obstacles
            .iter()
            .map(|obstacle| overlap(candidate, *obstacle) * 40.0)
            .sum::<f64>();
        let selection_hit = selection.map_or(0.0, |sel| overlap(candidate, sel) * 20.0);
        let clamped_penalty =
            f64::from((candidate.left() - raw_x).abs() + (candidate.top() - raw_y).abs()) * 0.5;
        let cost = toolbar_hit + obstacle_hit + selection_hit + clamped_penalty;
        if cost == 0.0 {
            return Some(candidate);
        }
        if cost < minimum {
            minimum = cost;
            best = Some(candidate);
        }
    }
    best
}
