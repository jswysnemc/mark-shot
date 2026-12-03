//! 【文字识别引擎】【检测后处理】解析 DBNet 概率图，提取连通域外框、计算置信度并执行 unclip 扩展

use crate::EngineError;

/// 【文字识别引擎】【检测参数】控制 DBNet 二值阈值、框置信度阈值、unclip 比例与候选上限
#[derive(Debug, Clone)]
pub struct DetectConfig {
    pub score_threshold: f32,
    pub box_threshold: f32,
    pub unclip_ratio: f32,
    pub max_candidates: usize,
    pub max_side_len: u32,
}

impl Default for DetectConfig {
    /// 【文字识别引擎】【默认检测参数】返回适配桌面 UI 与清晰文本截图的 DBNet 参数
    fn default() -> Self {
        Self {
            score_threshold: 0.3,
            box_threshold: 0.5,
            unclip_ratio: 1.5,
            max_candidates: 1000,
            max_side_len: 1920,
        }
    }
}

/// 【文字识别引擎】【检测框】表示原图坐标系下按顺时针排列的四个顶点（左上、右上、右下、左下）与框得分
#[derive(Debug, Clone, PartialEq)]
pub struct DetectionBox {
    pub points: [(f32, f32); 4],
    pub score: f32,
}

/// 【文字识别引擎】【输出尺寸解析】校验 DBNet 输出张量形状 shape（支持 4D/3D/2D），返回 (高度, 宽度)
pub(crate) fn output_dimensions(shape: &[usize]) -> Result<(u32, u32), EngineError> {
    let (h, w) = match shape {
        [1, 1, h, w] => (*h, *w),
        [1, h, w] => (*h, *w),
        [h, w] => (*h, *w),
        _ => {
            return Err(EngineError::new(format!(
                "unexpected DBNet output shape: {shape:?}"
            )));
        }
    };
    if h == 0 || w == 0 {
        return Err(EngineError::new("DBNet output map has zero dimension"));
    }
    Ok((h as u32, w as u32))
}

/// 【文字识别引擎】【检测图尺寸】记录概率图总尺寸、去补边有效尺寸与原图尺寸
#[derive(Debug, Clone, Copy)]
pub(crate) struct MapGeometry {
    pub(crate) map_w: u32,
    pub(crate) map_h: u32,
    pub(crate) valid_w: u32,
    pub(crate) valid_h: u32,
    pub(crate) orig_w: u32,
    pub(crate) orig_h: u32,
}

/// 【文字识别引擎】【文本框提取】从概率图 prob_map 中提取所有满足阈值的旋转文本框并映射回原图坐标系
pub(crate) fn extract_boxes(
    prob_map: &[f32],
    geom: MapGeometry,
    config: &DetectConfig,
) -> Vec<DetectionBox> {
    let mw = geom.map_w as usize;
    let mh = geom.map_h as usize;
    let vw = (geom.valid_w as usize).min(mw);
    let vh = (geom.valid_h as usize).min(mh);
    if vw == 0 || vh == 0 || prob_map.len() < mw * mh {
        return Vec::new();
    }

    // 1. 【文字识别引擎】【文本框提取】在有效区域内按 score_threshold 二值化概率图
    let mut mask = vec![0u8; vw * vh];
    for y in 0..vh {
        let src_row = y * mw;
        let dst_row = y * vw;
        for x in 0..vw {
            if prob_map[src_row + x] > config.score_threshold {
                mask[dst_row + x] = 1;
            }
        }
    }

    // 2. 【文字识别引擎】【文本框提取】8 邻域遍历前景连通域，收集边界像素并计算外接框与平均概率
    let mut visited = vec![false; vw * vh];
    let mut stack = Vec::new();
    let mut boundary = Vec::new();
    let mut candidates: Vec<(RotatedBox, f32)> = Vec::new();
    let max_scan = config.max_candidates.max(1) * 4;

    for sy in 0..vh {
        for sx in 0..vw {
            let start = sy * vw + sx;
            if mask[start] == 0 || visited[start] {
                continue;
            }
            visited[start] = true;
            stack.clear();
            boundary.clear();
            stack.push((sx, sy));

            let mut count = 0usize;
            let (mut min_x, mut min_y) = (sx, sy);
            let (mut max_x, mut max_y) = (sx, sy);

            while let Some((x, y)) = stack.pop() {
                count += 1;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);

                let is_boundary = x == 0
                    || y == 0
                    || x + 1 == vw
                    || y + 1 == vh
                    || mask[y * vw + (x - 1)] == 0
                    || mask[y * vw + (x + 1)] == 0
                    || mask[(y - 1) * vw + x] == 0
                    || mask[(y + 1) * vw + x] == 0;
                if is_boundary {
                    boundary.push((x as f32, y as f32));
                }

                let y0 = y.saturating_sub(1);
                let y1 = (y + 1).min(vh - 1);
                let x0 = x.saturating_sub(1);
                let x1 = (x + 1).min(vw - 1);
                for ny in y0..=y1 {
                    let row = ny * vw;
                    for nx in x0..=x1 {
                        let idx = row + nx;
                        if mask[idx] != 0 && !visited[idx] {
                            visited[idx] = true;
                            stack.push((nx, ny));
                        }
                    }
                }
            }

            if count < 4 || boundary.len() < 3 {
                continue;
            }
            let Some(rect) = minimum_area_rect(&boundary) else {
                continue;
            };
            if rect.width.min(rect.height) < 1.5 {
                continue;
            }
            let bounds = PixelBounds {
                min_x,
                min_y,
                max_x,
                max_y,
            };
            let score = box_score(prob_map, mw, (vw, vh), bounds, &rect);
            if score < config.box_threshold {
                continue;
            }
            candidates.push((rect, score));
            if candidates.len() >= max_scan {
                break;
            }
        }
        if candidates.len() >= max_scan {
            break;
        }
    }

    // 3. 【文字识别引擎】【文本框提取】按置信度排序截断，执行 unclip 扩展并缩放回原图坐标
    if candidates.len() > config.max_candidates {
        candidates.sort_by(|a, b| b.1.total_cmp(&a.1));
        candidates.truncate(config.max_candidates);
    }

    let scale_x = geom.orig_w as f32 / vw as f32;
    let scale_y = geom.orig_h as f32 / vh as f32;
    let max_ox = geom.orig_w.saturating_sub(1) as f32;
    let max_oy = geom.orig_h.saturating_sub(1) as f32;

    let mut boxes = Vec::with_capacity(candidates.len());
    for (rect, score) in candidates {
        let expanded = rect.unclip(config.unclip_ratio);
        if expanded.width.min(expanded.height) < 3.0 {
            continue;
        }
        let corners = expanded.corners().map(|(x, y)| {
            (
                (x * scale_x).clamp(0.0, max_ox),
                (y * scale_y).clamp(0.0, max_oy),
            )
        });
        let ordered = order_quad(corners);
        if quad_min_side(&ordered) < 3.0 {
            continue;
        }
        boxes.push(DetectionBox {
            points: ordered,
            score,
        });
    }
    boxes
}

/// 【文字识别引擎】【旋转矩形】用中心、宽高与旋转弧度描述最小外接框
#[derive(Debug, Clone, Copy)]
pub(crate) struct RotatedBox {
    pub(crate) cx: f32,
    pub(crate) cy: f32,
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) angle: f32,
}

impl RotatedBox {
    /// 【文字识别引擎】【框扩展】按 DBNet 的 unclip_ratio 外扩旋转矩形并返回扩展后的新框
    pub(crate) fn unclip(self, unclip_ratio: f32) -> Self {
        let area = self.width * self.height;
        let perimeter = 2.0 * (self.width + self.height);
        let distance = if perimeter > f32::EPSILON {
            (area * unclip_ratio / perimeter).max(1.0)
        } else {
            1.0
        };
        Self {
            width: self.width + distance * 2.0,
            height: self.height + distance * 2.0,
            ..self
        }
    }

    /// 【文字识别引擎】【角点计算】无参数，返回当前旋转矩形的四个浮点角点坐标
    pub(crate) fn corners(self) -> [(f32, f32); 4] {
        let cos = self.angle.cos();
        let sin = self.angle.sin();
        let hw = self.width * 0.5;
        let hh = self.height * 0.5;
        [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
            .map(|(lx, ly)| (self.cx + lx * cos - ly * sin, self.cy + lx * sin + ly * cos))
    }

    /// 【文字识别引擎】【点包含检测】判断像素点 (px, py) 是否落在旋转矩形内部
    fn contains(&self, px: f32, py: f32) -> bool {
        let dx = px - self.cx;
        let dy = py - self.cy;
        let cos = self.angle.cos();
        let sin = self.angle.sin();
        let lx = dx * cos + dy * sin;
        let ly = -dx * sin + dy * cos;
        lx.abs() <= self.width * 0.5 + 0.5 && ly.abs() <= self.height * 0.5 + 0.5
    }
}

/// 【文字识别引擎】【像素范围】描述连通域在概率图中的闭区间包围盒
#[derive(Debug, Clone, Copy)]
struct PixelBounds {
    min_x: usize,
    min_y: usize,
    max_x: usize,
    max_y: usize,
}

/// 【文字识别引擎】【框置信度】在旋转框覆盖的像素范围内计算概率图 prob_map 的均值
fn box_score(
    prob_map: &[f32],
    map_w: usize,
    valid: (usize, usize),
    bounds: PixelBounds,
    rect: &RotatedBox,
) -> f32 {
    let x0 = bounds.min_x.min(valid.0 - 1);
    let y0 = bounds.min_y.min(valid.1 - 1);
    let x1 = bounds.max_x.min(valid.0 - 1);
    let y1 = bounds.max_y.min(valid.1 - 1);
    let mut sum = 0.0f32;
    let mut count = 0u32;
    for y in y0..=y1 {
        let row = y * map_w;
        for x in x0..=x1 {
            if rect.contains(x as f32, y as f32) {
                sum += prob_map[row + x];
                count += 1;
            }
        }
    }
    if count == 0 { 0.0 } else { sum / count as f32 }
}

/// 【文字识别引擎】【最小外接框】由轮廓点集 points 求凸包并枚举边方向，返回面积最小的旋转外接矩形
pub(crate) fn minimum_area_rect(points: &[(f32, f32)]) -> Option<RotatedBox> {
    let hull = convex_hull(points);
    if hull.len() < 3 {
        return None;
    }

    let mut best: Option<RotatedBox> = None;
    let mut best_area = f32::INFINITY;

    for i in 0..hull.len() {
        let p1 = hull[i];
        let p2 = hull[(i + 1) % hull.len()];
        let dx = p2.0 - p1.0;
        let dy = p2.1 - p1.1;
        if dx.abs() < 1e-6 && dy.abs() < 1e-6 {
            continue;
        }
        let angle = dy.atan2(dx);
        let cos = angle.cos();
        let sin = angle.sin();

        let (mut min_x, mut max_x) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut min_y, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY);
        for &(px, py) in &hull {
            let rx = px * cos + py * sin;
            let ry = -px * sin + py * cos;
            min_x = min_x.min(rx);
            max_x = max_x.max(rx);
            min_y = min_y.min(ry);
            max_y = max_y.max(ry);
        }

        let width = (max_x - min_x).max(1.0);
        let height = (max_y - min_y).max(1.0);
        let area = width * height;
        if area < best_area {
            let lcx = (min_x + max_x) * 0.5;
            let lcy = (min_y + max_y) * 0.5;
            best_area = area;
            best = Some(RotatedBox {
                cx: lcx * cos - lcy * sin,
                cy: lcx * sin + lcy * cos,
                width,
                height,
                angle,
            });
        }
    }
    best
}

/// 【文字识别引擎】【凸包计算】使用单调链算法返回二维点集 points 的逆时针凸包顶点
pub(crate) fn convex_hull(points: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    sorted.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6);
    if sorted.len() <= 2 {
        return sorted;
    }

    let mut lower = Vec::with_capacity(sorted.len());
    for &p in &sorted {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }

    let mut upper = Vec::with_capacity(sorted.len());
    for &p in sorted.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }

    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// 【文字识别引擎】【叉积计算】计算向量 (a - o) 与 (b - o) 的二维标量叉积
#[inline]
fn cross(o: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
}

/// 【文字识别引擎】【顶点排序】将任意顺序的四点 points 按左上、右上、右下、左下顺时针重排，保证无重复顶点
pub(crate) fn order_quad(mut points: [(f32, f32); 4]) -> [(f32, f32); 4] {
    // 1. 【文字识别引擎】【顶点排序】按横坐标排序分为左半边两点与右半边两点
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    let (tl, bl) = if points[0].1 <= points[1].1 {
        (points[0], points[1])
    } else {
        (points[1], points[0])
    };
    let (tr, br) = if points[2].1 <= points[3].1 {
        (points[2], points[3])
    } else {
        (points[3], points[2])
    };
    [tl, tr, br, bl]
}

/// 【文字识别引擎】【最短边长】计算四点框 points 四条边的最短欧氏长度
fn quad_min_side(points: &[(f32, f32); 4]) -> f32 {
    let dist = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1);
    dist(points[0], points[1])
        .min(dist(points[1], points[2]))
        .min(dist(points[2], points[3]))
        .min(dist(points[3], points[0]))
}
