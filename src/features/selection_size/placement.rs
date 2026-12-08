//! 【选区尺寸】【面板避让】优先尝试选区四边外侧及障碍平移，仅全屏无外侧空间时回退选区四角内侧并避开标注与指针

use tiny_skia::Rect;

/// 【选区尺寸】【交集面积】返回 a 与 b 的重叠逻辑面积，不相交返回零
fn overlap_area(a: Rect, b: Rect) -> f64 {
    a.intersect(&b).map_or(0.0, |rect| {
        f64::from(rect.width()) * f64::from(rect.height())
    })
}

/// 【选区尺寸】【安全判定】判断 candidate 是否完整落在 usable 内且不与 hard 列表任一矩形相交
fn fits_hard(candidate: Rect, usable: Rect, hard: &[Rect]) -> bool {
    candidate.left() >= usable.left()
        && candidate.top() >= usable.top()
        && candidate.right() <= usable.right()
        && candidate.bottom() <= usable.bottom()
        && !hard
            .iter()
            .any(|obstacle| candidate.intersect(obstacle).is_some())
}

/// 【选区尺寸】【软障碍代价】计算 candidate 与 soft 列表的重叠总面积，用于避开标注与用户指针
fn soft_cost(candidate: Rect, soft: &[Rect]) -> f64 {
    soft.iter()
        .map(|obstacle| overlap_area(candidate, *obstacle))
        .sum()
}

/// 【选区尺寸】【尺寸面板位置】按 selection、size、bounds 和 obstacles 优先选择选区外侧可用位置，全部冲突返回空值
pub fn hud(selection: Rect, size: (f32, f32), bounds: Rect, obstacles: &[Rect]) -> Option<Rect> {
    hud_avoiding(selection, size, bounds, obstacles, &[])
}

/// 【选区尺寸】【完整避让】按 selection、size、bounds 严格避开 hard 障碍，外侧优先于内侧，同时尽量避开 soft 标注与指针
pub fn hud_avoiding(
    selection: Rect,
    size: (f32, f32),
    bounds: Rect,
    hard: &[Rect],
    soft: &[Rect],
) -> Option<Rect> {
    let gap = 6.0;
    let usable = Rect::from_ltrb(
        bounds.left() + gap,
        bounds.top() + gap,
        bounds.right() - gap,
        bounds.bottom() - gap,
    )?;
    let min_x = usable.left();
    let max_x = (usable.right() - size.0).max(min_x);
    let min_y = usable.top();
    let max_y = (usable.bottom() - size.1).max(min_y);
    let left = selection.left().floor();
    let right = selection.right().ceil();
    let top = selection.top().floor();
    let bottom = selection.bottom().ceil();

    // 1. 【选区尺寸】【外侧候选】依次生成上、下、右、左四边外侧及沿边绕过障碍的滑动位置
    let mut outside = Vec::new();
    let top_y = top - gap - size.1;
    let bottom_y = bottom + gap;
    let right_x = right + gap;
    let left_x = left - gap - size.0;

    for y in [top_y, bottom_y] {
        for x in [left, right - size.0] {
            if let Some(rect) = Rect::from_xywh(x.clamp(min_x, max_x), y, size.0, size.1) {
                outside.push(rect);
            }
        }
        // 沿水平外侧绕过遮挡工具栏或软障碍
        for obstacle in hard.iter().chain(soft) {
            for x in [obstacle.right() + gap, obstacle.left() - gap - size.0] {
                if let Some(rect) = Rect::from_xywh(x.clamp(min_x, max_x), y, size.0, size.1) {
                    outside.push(rect);
                }
            }
        }
    }
    for x in [right_x, left_x] {
        for y in [top, bottom - size.1] {
            if let Some(rect) = Rect::from_xywh(x, y.clamp(min_y, max_y), size.0, size.1) {
                outside.push(rect);
            }
        }
        // 沿竖直外侧绕过侧边工具栏或软障碍
        for obstacle in hard.iter().chain(soft) {
            for y in [obstacle.top() - gap - size.1, obstacle.bottom() + gap] {
                if let Some(rect) = Rect::from_xywh(x, y.clamp(min_y, max_y), size.0, size.1) {
                    outside.push(rect);
                }
            }
        }
    }

    let mut best_outside = None;
    let mut best_outside_cost = f64::INFINITY;
    for candidate in outside {
        if candidate.intersect(&selection).is_some() || !fits_hard(candidate, usable, hard) {
            continue;
        }
        let cost = soft_cost(candidate, soft);
        if cost == 0.0 {
            return Some(candidate);
        }
        if cost < best_outside_cost {
            best_outside_cost = cost;
            best_outside = Some(candidate);
        }
    }
    if best_outside.is_some() {
        return best_outside;
    }

    // 2. 【选区尺寸】【内侧回退】仅当选区占满四边无外侧可用时才退入选区四角与内边，按软障碍最小重叠选择
    let inner_left = (left + gap).clamp(min_x, max_x);
    let inner_right = (right - gap - size.0).clamp(min_x, max_x);
    let inner_top = (top + gap).clamp(min_y, max_y);
    let inner_bottom = (bottom - gap - size.1).clamp(min_y, max_y);
    let mut inside = Vec::new();
    for (x, y) in [
        (inner_left, inner_top),
        (inner_right, inner_top),
        (inner_left, inner_bottom),
        (inner_right, inner_bottom),
    ] {
        if let Some(rect) = Rect::from_xywh(x, y, size.0, size.1) {
            inside.push(rect);
        }
    }
    for obstacle in hard.iter().chain(soft) {
        for y in [inner_top, inner_bottom] {
            for x in [obstacle.right() + gap, obstacle.left() - gap - size.0] {
                if let Some(rect) = Rect::from_xywh(x.clamp(min_x, max_x), y, size.0, size.1) {
                    inside.push(rect);
                }
            }
        }
        for x in [inner_left, inner_right] {
            for y in [obstacle.bottom() + gap, obstacle.top() - gap - size.1] {
                if let Some(rect) = Rect::from_xywh(x, y.clamp(min_y, max_y), size.0, size.1) {
                    inside.push(rect);
                }
            }
        }
    }

    let mut best_inside = None;
    let mut best_inside_cost = f64::INFINITY;
    for candidate in inside {
        if !fits_hard(candidate, usable, hard) {
            continue;
        }
        let cost = soft_cost(candidate, soft);
        if cost == 0.0 {
            return Some(candidate);
        }
        if cost < best_inside_cost {
            best_inside_cost = cost;
            best_inside = Some(candidate);
        }
    }
    best_inside
}

/// 【选区尺寸】【比例弹层位置】按 anchor、size 和 bounds 先向下定位，放不下时向上翻转，返回四像素留白内的位置
pub fn popup(anchor: Rect, size: (f32, f32), bounds: Rect) -> Rect {
    popup_avoiding(anchor, size, bounds, None, &[])
}

/// 【选区尺寸】【比例弹层避让】按 anchor、size、bounds、可选 selection 与 obstacles 优先向远离选区与标注的方向展开
pub fn popup_avoiding(
    anchor: Rect,
    size: (f32, f32),
    bounds: Rect,
    selection: Option<Rect>,
    obstacles: &[Rect],
) -> Rect {
    let gap = 4.0;
    let min_x = bounds.left() + gap;
    let max_x = (bounds.right() - size.0 - gap).max(min_x);
    let min_y = bounds.top() + gap;
    let max_y = (bounds.bottom() - size.1 - gap).max(min_y);
    let x = anchor.left().round().clamp(min_x, max_x);
    let below_y = anchor.bottom().round() + gap;
    let above_y = anchor.top().round() - gap - size.1;

    // 1. 【选区尺寸】【展开方向】选区尺寸栏位于选区上方时优先向上展开，避免下拉覆盖选区顶部与标注
    let prefer_above = selection.is_some_and(|sel| anchor.bottom() <= sel.top() + 8.0);
    let mut candidates = Vec::new();
    let ys = if prefer_above {
        [above_y, below_y]
    } else {
        [below_y, above_y]
    };
    for y in ys {
        if y >= min_y
            && y + size.1 <= bounds.bottom() - gap
            && let Some(rect) = Rect::from_xywh(x, y, size.0.max(1.0), size.1.max(1.0))
        {
            candidates.push(rect);
        }
    }
    for side_x in [
        anchor.right().round() + gap,
        anchor.left().round() - gap - size.0,
    ] {
        if side_x >= min_x
            && side_x + size.0 <= bounds.right() - gap
            && let Some(rect) = Rect::from_xywh(
                side_x,
                anchor.top().round().clamp(min_y, max_y),
                size.0.max(1.0),
                size.1.max(1.0),
            )
        {
            candidates.push(rect);
        }
    }

    let mut best = None;
    let mut minimum = f64::INFINITY;
    for candidate in candidates {
        let mut cost = obstacles
            .iter()
            .map(|obstacle| overlap_area(candidate, *obstacle) * 40.0)
            .sum::<f64>();
        if let Some(sel) = selection {
            cost += overlap_area(candidate, sel) * 20.0;
        }
        if cost == 0.0 {
            return candidate;
        }
        if cost < minimum {
            minimum = cost;
            best = Some(candidate);
        }
    }
    if let Some(rect) = best {
        return rect;
    }

    let mut y = below_y;
    if y + size.1 > bounds.bottom() - gap {
        y = above_y;
    }
    Rect::from_xywh(x, y.clamp(min_y, max_y), size.0.max(1.0), size.1.max(1.0)).unwrap()
}
