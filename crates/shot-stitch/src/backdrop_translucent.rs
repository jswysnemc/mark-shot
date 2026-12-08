//! 【长图拼接】【透明背景对齐】基于空间局部梯度归一化相似度在半透明窗口滚动帧间估计像素级位移

use crate::backdrop::difference;
use shot_image::Image;

const STILL: u32 = 2;
const MIN_ROWS: usize = 8;
const MAX_GRADIENT_COST: f32 = 0.42;
const COARSE_MIN_ENERGY: i64 = 36;
const FINE_MIN_ENERGY: i64 = 48;

pub(crate) enum TranslucentAlignment {
    Offset(i32),
    Ambiguous,
    NoMatch,
}

#[derive(Clone, Copy)]
struct RowCost {
    row: usize,
    cost: f32,
}

#[derive(Clone, Copy)]
struct CoarseSample {
    changed: bool,
    grad: [i16; 4],
}

#[derive(Clone, Copy)]
struct FineSample {
    changed: bool,
    grad: [i16; 6],
}

/// 【长图拼接】【粗特征提取】从 image 的坐标 (x, y) 提取亮度与色度四维中心差分梯度并返回
#[inline]
fn coarse_grad(image: &Image, x: usize, y: i32) -> [i16; 4] {
    let row = image.row(y);
    let left = row[x - 1];
    let right = row[x + 1];
    let up = image.row(y - 1)[x];
    let down = image.row(y + 1)[x];
    let luma = |px: u32| -> i16 {
        let r = ((px >> 16) & 255) as i16;
        let g = ((px >> 8) & 255) as i16;
        let b = (px & 255) as i16;
        (r + 2 * g + b) >> 2
    };
    let chroma = |px: u32| -> i16 {
        let r = ((px >> 16) & 255) as i16;
        let b = (px & 255) as i16;
        (r - b) >> 1
    };
    [
        luma(right) - luma(left),
        luma(down) - luma(up),
        chroma(right) - chroma(left),
        chroma(down) - chroma(up),
    ]
}

/// 【长图拼接】【精特征提取】从 image 的坐标 (x, y) 提取 RGB 三通道双向六维中心差分梯度并返回
#[inline]
fn fine_grad(image: &Image, x: usize, y: i32) -> [i16; 6] {
    let row = image.row(y);
    let left = row[x - 1];
    let right = row[x + 1];
    let up = image.row(y - 1)[x];
    let down = image.row(y + 1)[x];
    let ch = |px: u32, shift: u32| -> i16 { ((px >> shift) & 255) as i16 };
    [
        ch(right, 16) - ch(left, 16),
        ch(right, 8) - ch(left, 8),
        ch(right, 0) - ch(left, 0),
        ch(down, 16) - ch(up, 16),
        ch(down, 8) - ch(up, 8),
        ch(down, 0) - ch(up, 0),
    ]
}

/// 【长图拼接】【活动列筛选】在内部有效列区间按 bucket 宽 column_step 结合运动计数与边缘权重挑选采样列并返回
fn select_columns(
    previous: &Image,
    current: &Image,
    column_step: usize,
    motion: &[usize],
) -> Vec<usize> {
    let width = current.width() as usize;
    if width < 3 {
        return Vec::new();
    }
    // 1. 隔行统计各内部列的水平梯度能量，优先覆盖文字笔画与卡片边界列
    let mut edge = vec![0usize; width];
    let y_step = (current.height() as usize / 64).max(1);
    for y in (1..current.height() - 1).step_by(y_step) {
        let before = previous.row(y);
        let after = current.row(y);
        for x in 1..width - 1 {
            if motion[x] == 0 {
                continue;
            }
            if difference(before[x], after[x]) > STILL {
                let gx = difference(after[x - 1], after[x + 1])
                    .max(difference(before[x - 1], before[x + 1]));
                if gx > STILL {
                    edge[x] += 1;
                }
            }
        }
    }
    // 2. 每个分桶选择存在运动且边缘响应最高的列，保证稀疏文字与卡片边界均被采样
    let inner = &motion[1..width - 1];
    inner
        .chunks(column_step.max(1))
        .enumerate()
        .filter_map(|(bucket, values)| {
            let base = 1 + bucket * column_step.max(1);
            values
                .iter()
                .enumerate()
                .filter(|&(_, &count)| count > 0)
                .max_by_key(|&(offset, &count)| (edge[base + offset], count))
                .map(|(offset, _)| base + offset)
        })
        .collect()
}

/// 【长图拼接】【梯度点积与能量】计算两个 N 维梯度向量 a、b 的内积与各自平方范数并返回 (dot, norm_a, norm_b)
#[inline]
fn grad_terms<const N: usize>(a: &[i16; N], b: &[i16; N]) -> (i64, i64, i64) {
    let (mut dot, mut na, mut nb) = (0i64, 0i64, 0i64);
    for i in 0..N {
        let va = i64::from(a[i]);
        let vb = i64::from(b[i]);
        dot += va * vb;
        na += va * va;
        nb += vb * vb;
    }
    (dot, na, nb)
}

/// 【长图拼接】【截尾行聚合】对候选偏移的所有行代价 rows 按三分之二截尾并校验纵向跨度，返回平均结构代价
fn aggregate_rows(rows: &mut [RowCost], start: usize, end: usize) -> Option<f32> {
    let length = end.saturating_sub(start);
    let keep = rows.len() - rows.len() / 3;
    if keep < MIN_ROWS || length < MIN_ROWS {
        return None;
    }
    let (_, cutoff, _) = rows.select_nth_unstable_by(keep - 1, |a, b| a.cost.total_cmp(&b.cost));
    let cutoff = cutoff.cost;
    let (mut first, mut last) = (end, start);
    let mut sum = 0.0f32;
    for item in &rows[..keep] {
        first = first.min(item.row);
        last = last.max(item.row);
        sum += item.cost;
    }
    for item in rows.iter().filter(|item| item.cost == cutoff) {
        first = first.min(item.row);
        last = last.max(item.row);
    }
    (last + 1 - first >= length.div_ceil(2)).then_some(sum / keep as f32)
}

struct GradientGrid<S> {
    width: usize,
    height: usize,
    before: Vec<S>,
    after: Vec<S>,
}

impl GradientGrid<CoarseSample> {
    /// 【长图拼接】【粗梯度网格】按采样列 columns 提取 previous 与 current 的粗粒度梯度网格并返回
    fn new_coarse(previous: &Image, current: &Image, columns: &[usize]) -> Self {
        let width = columns.len();
        let height = current.height() as usize;
        let mut before = Vec::with_capacity(width * height);
        let mut after = Vec::with_capacity(width * height);
        let zero = CoarseSample {
            changed: false,
            grad: [0; 4],
        };
        for y in 0..height {
            if y == 0 || y + 1 == height {
                before.extend(std::iter::repeat_n(zero, width));
                after.extend(std::iter::repeat_n(zero, width));
                continue;
            }
            let prev_row = previous.row(y as i32);
            let curr_row = current.row(y as i32);
            for &x in columns {
                let changed = difference(prev_row[x], curr_row[x]) > STILL;
                before.push(CoarseSample {
                    changed,
                    grad: coarse_grad(previous, x, y as i32),
                });
                after.push(CoarseSample {
                    changed,
                    grad: coarse_grad(current, x, y as i32),
                });
            }
        }
        Self {
            width,
            height,
            before,
            after,
        }
    }

    /// 【长图拼接】【粗梯度评分】计算偏移 offset 在粗网格上的截尾结构代价，证据不足返回 None
    fn score(
        &self,
        offset: i32,
        row_budget: usize,
        minimum_pixels: usize,
        rows: &mut Vec<RowCost>,
    ) -> Option<f32> {
        let start = (-offset).max(1) as usize;
        let end = (self.height as i32 - 1 - offset.max(0)).max(0) as usize;
        if end <= start {
            return None;
        }
        let length = end - start;
        let samples = length.min(row_budget);
        rows.clear();
        for sample in 0..samples {
            let first = sample * length / samples;
            let next = (sample + 1) * length / samples;
            let y = start + first + sample % (next - first);
            let old = (y as i32 + offset) as usize * self.width;
            let new = y * self.width;
            let prev_row = &self.before[old..old + self.width];
            let curr_row = &self.after[new..new + self.width];
            let (mut dot, mut norm_a, mut norm_b, mut active) = (0i64, 0i64, 0i64, 0usize);
            for (a, b) in prev_row.iter().zip(curr_row) {
                if !(a.changed || b.changed) {
                    continue;
                }
                let (d, na, nb) = grad_terms(&a.grad, &b.grad);
                if na < COARSE_MIN_ENERGY && nb < COARSE_MIN_ENERGY {
                    continue;
                }
                dot += d;
                norm_a += na;
                norm_b += nb;
                active += 1;
            }
            let denom = norm_a + norm_b;
            if active >= minimum_pixels && denom > 0 {
                let cost = (1.0 - (2.0 * dot as f64) / denom as f64).clamp(0.0, 2.0) as f32;
                rows.push(RowCost { row: y, cost });
            }
        }
        aggregate_rows(rows, start, end)
    }
}

impl GradientGrid<FineSample> {
    /// 【长图拼接】【精梯度网格】按采样列 columns 提取 previous 与 current 的六维 RGB 梯度网格并返回
    fn new_fine(previous: &Image, current: &Image, columns: &[usize]) -> Self {
        let width = columns.len();
        let height = current.height() as usize;
        let mut before = Vec::with_capacity(width * height);
        let mut after = Vec::with_capacity(width * height);
        let zero = FineSample {
            changed: false,
            grad: [0; 6],
        };
        for y in 0..height {
            if y == 0 || y + 1 == height {
                before.extend(std::iter::repeat_n(zero, width));
                after.extend(std::iter::repeat_n(zero, width));
                continue;
            }
            let prev_row = previous.row(y as i32);
            let curr_row = current.row(y as i32);
            for &x in columns {
                let changed = difference(prev_row[x], curr_row[x]) > STILL;
                before.push(FineSample {
                    changed,
                    grad: fine_grad(previous, x, y as i32),
                });
                after.push(FineSample {
                    changed,
                    grad: fine_grad(current, x, y as i32),
                });
            }
        }
        Self {
            width,
            height,
            before,
            after,
        }
    }

    /// 【长图拼接】【精梯度评分】计算偏移 offset 在精网格上的截尾 RGB 结构代价，证据不足返回 None
    fn score(
        &self,
        offset: i32,
        row_budget: usize,
        minimum_pixels: usize,
        rows: &mut Vec<RowCost>,
    ) -> Option<f32> {
        let start = (-offset).max(1) as usize;
        let end = (self.height as i32 - 1 - offset.max(0)).max(0) as usize;
        if end <= start {
            return None;
        }
        let length = end - start;
        let samples = length.min(row_budget);
        rows.clear();
        for sample in 0..samples {
            let first = sample * length / samples;
            let next = (sample + 1) * length / samples;
            let y = start + first + sample % (next - first);
            let old = (y as i32 + offset) as usize * self.width;
            let new = y * self.width;
            let prev_row = &self.before[old..old + self.width];
            let curr_row = &self.after[new..new + self.width];
            let (mut dot, mut norm_a, mut norm_b, mut active) = (0i64, 0i64, 0i64, 0usize);
            for (a, b) in prev_row.iter().zip(curr_row) {
                if !(a.changed || b.changed) {
                    continue;
                }
                let (d, na, nb) = grad_terms(&a.grad, &b.grad);
                if na < FINE_MIN_ENERGY && nb < FINE_MIN_ENERGY {
                    continue;
                }
                dot += d;
                norm_a += na;
                norm_b += nb;
                active += 1;
            }
            let denom = norm_a + norm_b;
            if active >= minimum_pixels && denom > 0 {
                let cost = (1.0 - (2.0 * dot as f64) / denom as f64).clamp(0.0, 2.0) as f32;
                rows.push(RowCost { row: y, cost });
            }
        }
        aggregate_rows(rows, start, end)
    }
}

/// 【长图拼接】【透明结构对齐】利用空间局部梯度归一化相似度在 previous 与 current 间估计非零滚动位移并返回对齐结果
pub(crate) fn align(
    previous: &Image,
    current: &Image,
    minimum_overlap: i32,
    motion: &[usize],
) -> TranslucentAlignment {
    let height = current.height();
    let minimum_overlap = minimum_overlap.max(MIN_ROWS as i32 + 2);
    let maximum = height - minimum_overlap;
    if maximum <= 0 || current.width() < 8 {
        return TranslucentAlignment::NoMatch;
    }
    // 1. 构造粗粒度运动列梯度网格并全范围搜索候选位移
    let width = current.width() as usize;
    let moving_columns = motion.iter().filter(|&&count| count > 0).count();
    let coarse_stride = width.div_ceil(56).min(moving_columns.div_ceil(24).max(1));
    let coarse_cols = select_columns(previous, current, coarse_stride, motion);
    if coarse_cols.len() < 2 {
        return TranslucentAlignment::NoMatch;
    }
    let coarse = GradientGrid::new_coarse(previous, current, &coarse_cols);
    let mut rows = Vec::new();
    let mut ranked: Vec<_> = (-maximum..=maximum)
        .filter(|&d| d != 0)
        .filter_map(|d| coarse.score(d, 56, 2, &mut rows).map(|cost| (d, cost)))
        .collect();
    drop(coarse);
    ranked.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
    // 2. 选取间隔分离的粗筛优胜候选，并在其 ±2 像素邻域展开 RGB 精评分
    let mut finalists = Vec::with_capacity(9);
    for (d, _) in ranked {
        if finalists.iter().all(|other: &i32| (d - other).abs() > 2) {
            finalists.push(d);
            if finalists.len() == 9 {
                break;
            }
        }
    }
    if finalists.is_empty() {
        return TranslucentAlignment::NoMatch;
    }
    let fine_stride = width.div_ceil(256);
    let fine_cols = select_columns(previous, current, fine_stride, motion);
    if fine_cols.len() < 2 {
        return TranslucentAlignment::NoMatch;
    }
    let fine = GradientGrid::new_fine(previous, current, &fine_cols);
    let mut candidates: Vec<_> = finalists
        .into_iter()
        .flat_map(|d| (d - 2).max(-maximum)..=(d + 2).min(maximum))
        .filter(|&d| d != 0)
        .collect();
    candidates.sort_unstable();
    candidates.dedup();
    let min_fine_pixels = 6_usize.div_ceil(fine_stride.max(1)).max(2);
    let mut refined: Vec<_> = candidates
        .into_iter()
        .filter_map(|d| {
            fine.score(d, 144, min_fine_pixels, &mut rows)
                .map(|cost| (d, cost))
        })
        .collect();
    refined.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
    let Some(&(best, best_cost)) = refined.first() else {
        return TranslucentAlignment::NoMatch;
    };
    // 3. 校验绝对结构代价上限与次优分离裕度，拒绝无关帧与重复行歧义
    if best_cost > MAX_GRADIENT_COST {
        return TranslucentAlignment::NoMatch;
    }
    let margin = (best_cost * 0.25).max(0.12);
    let ambiguous = refined
        .iter()
        .skip(1)
        .any(|&(other, other_cost)| (best - other).abs() > 2 && other_cost < best_cost + margin);
    if ambiguous {
        TranslucentAlignment::Ambiguous
    } else {
        TranslucentAlignment::Offset(best)
    }
}
