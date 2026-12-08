//! 【框选翻译】【面板避让】保持原版六像素间距、八像素边距和外侧优先规则

use tiny_skia::Rect;

/// 【框选翻译】【边界收纳】按 bounds 平移 rect，返回保留尺寸的安全位置
fn clamp(rect: Rect, bounds: Rect) -> Rect {
    let x = rect.left().clamp(
        bounds.left() + 8.0,
        (bounds.right() - 8.0 - rect.width()).max(bounds.left() + 8.0),
    );
    let y = rect.top().clamp(
        bounds.top() + 8.0,
        (bounds.bottom() - 8.0 - rect.height()).max(bounds.top() + 8.0),
    );
    Rect::from_xywh(x, y, rect.width(), rect.height()).unwrap()
}

/// 【框选翻译】【语言定位】按 anchor、vertical、size 和 bounds 返回语言列表矩形
pub fn language(anchor: Rect, vertical: bool, size: (f32, f32), bounds: Rect) -> Rect {
    let (x, y) = if vertical {
        (
            if anchor.left() + anchor.width() / 2.0 > bounds.left() + bounds.width() / 2.0 {
                anchor.left() - 6.0 - size.0
            } else {
                anchor.right() + 6.0
            },
            anchor.top(),
        )
    } else {
        (
            anchor.right() - size.0,
            if anchor.top() + anchor.height() / 2.0 > bounds.top() + bounds.height() / 2.0 {
                anchor.top() - 6.0 - size.1
            } else {
                anchor.bottom() + 6.0
            },
        )
    };
    clamp(Rect::from_xywh(x, y, size.0, size.1).unwrap(), bounds)
}

/// 【框选翻译】【候选横行】按 region、top、left、size、bounds、obstacles、slide 和 outside 返回无重叠位置
#[allow(clippy::too_many_arguments)]
fn row(
    region: Rect,
    top: f32,
    left: f32,
    size: (f32, f32),
    bounds: Rect,
    obstacles: &[Rect],
    slide: bool,
    outside: bool,
) -> Option<Rect> {
    let mut lefts = vec![left];
    if slide {
        let mut sides = obstacles
            .iter()
            .flat_map(|r| [r.right() + 4.0, r.left() - 4.0 - size.0])
            .collect::<Vec<_>>();
        sides.sort_by(|a, b| (a - left).abs().total_cmp(&(b - left).abs()));
        lefts.extend(sides);
    }
    lefts.into_iter().find_map(|x| {
        let candidate = clamp(Rect::from_xywh(x, top, size.0, size.1).unwrap(), bounds);
        let beside = candidate.left() < region.right() && candidate.right() > region.left();
        let overlaps = obstacles.iter().any(|r| {
            candidate
                .intersect(
                    &Rect::from_xywh(
                        r.left() - 4.0,
                        r.top() - 4.0,
                        r.width() + 8.0,
                        r.height() + 8.0,
                    )
                    .unwrap(),
                )
                .is_some()
        });
        (beside && (!outside || candidate.intersect(&region).is_none()) && !overlaps)
            .then_some(candidate)
    })
}

/// 【框选翻译】【浮条定位】按 region、size、bounds 和 obstacles 优先外侧右对齐，其次平移，最后放入右上角
pub fn result(region: Rect, size: (f32, f32), bounds: Rect, obstacles: &[Rect]) -> Rect {
    let left = region.right() - size.0;
    for slide in [false, true] {
        for top in [region.top() - 6.0 - size.1, region.bottom() + 6.0] {
            if let Some(rect) = row(region, top, left, size, bounds, obstacles, slide, true) {
                return rect;
            }
        }
    }
    row(
        region,
        region.top() + 6.0,
        left - 6.0,
        size,
        bounds,
        obstacles,
        true,
        false,
    )
    .unwrap_or_else(|| {
        clamp(
            Rect::from_xywh(left - 6.0, region.top() + 6.0, size.0, size.1).unwrap(),
            bounds,
        )
    })
}

/// 【框选翻译】【完整避让】按 region、size、bounds 优先尝试四边外侧并避开 hard 面板与 soft 标注指针，无外侧空间时回退四角内侧
pub fn result_avoiding(
    region: Rect,
    size: (f32, f32),
    bounds: Rect,
    hard_obstacles: &[Rect],
    soft_obstacles: &[Rect],
) -> Rect {
    let overlap = |a: Rect, b: Rect| {
        a.intersect(&b).map_or(0.0, |rect| {
            f64::from(rect.width()) * f64::from(rect.height())
        })
    };
    let padded_hard = |r: &Rect| {
        Rect::from_xywh(
            r.left() - 4.0,
            r.top() - 4.0,
            r.width() + 8.0,
            r.height() + 8.0,
        )
        .unwrap_or(*r)
    };
    let soft_cost = |candidate: Rect| -> f64 {
        soft_obstacles
            .iter()
            .map(|obstacle| overlap(candidate, *obstacle))
            .sum()
    };

    // 1. 【框选翻译】【上下外侧】沿用右对齐上下外侧与水平滑动逻辑，优先零软障碍位置
    let mut best_outside = None;
    let mut best_outside_cost = f64::INFINITY;
    let left = region.right() - size.0;
    for slide in [false, true] {
        for top in [region.top() - 6.0 - size.1, region.bottom() + 6.0] {
            if let Some(rect) = row(region, top, left, size, bounds, hard_obstacles, slide, true) {
                let cost = soft_cost(rect);
                if cost == 0.0 {
                    return rect;
                }
                if cost < best_outside_cost {
                    best_outside_cost = cost;
                    best_outside = Some(rect);
                }
            }
        }
    }

    // 2. 【框选翻译】【左右外侧】选区纵贯上下边缘时尝试右侧与左侧外侧，避免被迫落入选区内部
    for x in [region.right() + 6.0, region.left() - 6.0 - size.0] {
        let mut ys = vec![region.top(), region.bottom() - size.1];
        for obstacle in hard_obstacles {
            ys.push(obstacle.top() - 4.0 - size.1);
            ys.push(obstacle.bottom() + 4.0);
        }
        for y in ys {
            let candidate = clamp(Rect::from_xywh(x, y, size.0, size.1).unwrap(), bounds);
            if candidate.intersect(&region).is_some()
                || hard_obstacles
                    .iter()
                    .any(|obstacle| candidate.intersect(&padded_hard(obstacle)).is_some())
            {
                continue;
            }
            let cost = soft_cost(candidate);
            if cost == 0.0 {
                return candidate;
            }
            if cost < best_outside_cost {
                best_outside_cost = cost;
                best_outside = Some(candidate);
            }
        }
    }
    if let Some(rect) = best_outside {
        return rect;
    }

    // 3. 【框选翻译】【四角内侧回退】全屏等无外侧场景依次评估选区四角，最小化对面板与标注的遮挡
    let mut best = clamp(
        Rect::from_xywh(left - 6.0, region.top() + 6.0, size.0, size.1).unwrap(),
        bounds,
    );
    let mut minimum = f64::INFINITY;
    for (x, y) in [
        (left - 6.0, region.top() + 6.0),
        (left - 6.0, region.bottom() - 6.0 - size.1),
        (region.left() + 6.0, region.top() + 6.0),
        (region.left() + 6.0, region.bottom() - 6.0 - size.1),
    ] {
        let candidate = clamp(Rect::from_xywh(x, y, size.0, size.1).unwrap(), bounds);
        let hard_area = hard_obstacles
            .iter()
            .map(|obstacle| overlap(candidate, padded_hard(obstacle)))
            .sum::<f64>();
        let cost = hard_area * 80.0 + soft_cost(candidate) * 40.0;
        if cost == 0.0 {
            return candidate;
        }
        if cost < minimum {
            minimum = cost;
            best = candidate;
        }
    }
    best
}
