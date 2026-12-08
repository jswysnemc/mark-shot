//! 【长图拼接】【固定背景】在屏幕坐标固定纹理背景下识别并按前景移动像素估计滚动位移

use crate::Edge;
use crate::backdrop_translucent;
use shot_image::Image;

const STILL: u32 = 2;
const MIN_ROWS: usize = 8;
const MIN_EXACT_ROWS: usize = 2 * MIN_ROWS;
const MAX_RESIDUAL: f32 = 9.0;
const CHANGED: u32 = 1 << 24;

/// 【长图拼接】【通道差值】计算像素 a 与 b 在 RGB 三通道中的最大绝对差并返回
#[inline]
pub(crate) fn difference(a: u32, b: u32) -> u32 {
    let r = ((a >> 16) & 255).abs_diff((b >> 16) & 255);
    let g = ((a >> 8) & 255).abs_diff((b >> 8) & 255);
    let blue = (a & 255).abs_diff(b & 255);
    r.max(g).max(blue)
}

/// 【长图拼接】【稳定邻域】检查 previous 与 current 在 (x, y) 半径 radius 的九点采样是否均未变化，返回布尔值
fn stable_patch(previous: &Image, current: &Image, x: usize, y: i32, radius: i32) -> bool {
    let step = radius as usize;
    [y - radius, y, y + radius].into_iter().all(|row| {
        let before = previous.row(row);
        let after = current.row(row);
        [x - step, x, x + step]
            .into_iter()
            .all(|col| difference(before[col], after[col]) <= STILL)
    })
}

/// 【长图拼接】【平滑纹理】判断 image 在 (x, y) 处半径 radius 具备双轴缓变且相邻像素无突变，返回布尔值
fn smooth_texture(image: &Image, x: usize, y: i32, radius: i32) -> bool {
    let row = image.row(y);
    let step = radius as usize;
    let pixel = row[x];
    // Require a gradual change in both axes. The edges of fixed sidebar text
    // can have contrast across this distance too, but jump at adjacent pixels.
    difference(row[x - step], row[x + step]) > STILL
        && difference(image.row(y - radius)[x], image.row(y + radius)[x]) > STILL
        && [
            row[x - 1],
            row[x + 1],
            image.row(y - 1)[x],
            image.row(y + 1)[x],
        ]
        .into_iter()
        .all(|neighbor| difference(pixel, neighbor) <= STILL)
}

/// 【长图拼接】【宽尺度缓变检测】判断 previous 与 current 沿水平或垂直跨度 radius 是否存在稳定且连续渐变的底色，返回布尔值
fn wide_smooth_axis(previous: &Image, current: &Image, x: usize, y: i32, radius: i32) -> bool {
    let half = radius / 2;
    let width = current.width() as usize;
    let height = current.height();
    let row = current.row(y);
    let center = row[x];
    // 1. 排除落在锐利文字、边框或高频滚动图片上的采样点，确保局部邻域真正平滑
    if [
        row[x - 1],
        row[x + 1],
        current.row(y - 1)[x],
        current.row(y + 1)[x],
    ]
    .into_iter()
    .any(|neighbor| difference(center, neighbor) > STILL)
    {
        return false;
    }
    let gradual = |pts: [(u32, u32); 5]| -> bool {
        // 2. 透明窗口下的固定背景像素帧间几乎完全静止，排除 1px 缓动滚动的不透明渐变图片
        let exact = pts.iter().filter(|&&(a, b)| a == b).count();
        if exact < 4 || pts.iter().any(|&(a, b)| difference(a, b) > 1) {
            return false;
        }
        let end_diff = difference(pts[0].1, pts[4].1);
        if end_diff <= STILL {
            return false;
        }
        let left_half = difference(pts[0].1, pts[2].1);
        let right_half = difference(pts[2].1, pts[4].1);
        if left_half == 0 || right_half == 0 {
            return false;
        }
        let max_step = pts
            .windows(2)
            .map(|pair| difference(pair[0].1, pair[1].1))
            .max()
            .unwrap_or(0);
        // 3. 要求变化分布在两端而非单一阶跃跳变，避免把两块纯色横幅误判为透明渐变背景
        max_step * 3 <= end_diff * 2 + 2
    };
    let step = radius as usize;
    let half_step = half as usize;
    let horiz = x >= step
        && x + step < width
        && gradual([
            (previous.row(y)[x - step], row[x - step]),
            (previous.row(y)[x - half_step], row[x - half_step]),
            (previous.row(y)[x], center),
            (previous.row(y)[x + half_step], row[x + half_step]),
            (previous.row(y)[x + step], row[x + step]),
        ]);
    if horiz {
        return true;
    }
    y >= radius
        && y + radius < height
        && gradual([
            (previous.row(y - radius)[x], current.row(y - radius)[x]),
            (previous.row(y - half)[x], current.row(y - half)[x]),
            (previous.row(y)[x], center),
            (previous.row(y + half)[x], current.row(y + half)[x]),
            (previous.row(y + radius)[x], current.row(y + radius)[x]),
        ])
}

/// 【长图拼接】【活动列掩码】抽样标记 previous 与 current 中部区域实际发生滚动变化的列，避免静态侧边栏误触发
fn active_columns(previous: &Image, current: &Image) -> Vec<bool> {
    let width = current.width() as usize;
    let height = current.height();
    let mut active = vec![false; width];
    let top = (height / 10).max(1);
    let bottom = (height - top).max(top + 1);
    let y_step = (height as usize / 64).max(1);
    for y in (top..bottom).step_by(y_step) {
        let before = previous.row(y);
        let after = current.row(y);
        for x in 0..width {
            if !active[x] && difference(before[x], after[x]) > STILL {
                active[x] = true;
            }
        }
    }
    active
}

/// 【长图拼接】【固定背景识别】比对 previous 与 current 中跨区分布的静止纹理与透明缓变底色，返回是否存在固定屏幕背景
pub(crate) fn present(previous: &Image, current: &Image) -> bool {
    let (width, height) = (current.width(), current.height());
    if previous.width() != width || previous.height() != height || width < 16 || height < 32 {
        return false;
    }
    let x_step = (width / 96).max(3) as usize;
    let y_step = (height / 72).max(3) as usize;
    let mut sampled = 0;
    let mut stable = 0;
    let mut detailed_columns = [0; 3];
    let mut smooth_columns = [0; 3];
    let mut wide_columns = [0; 3];
    let mut detailed_distributed = true;
    let mut smooth_bands = 0;
    let mut wide_bands = 0;
    let mut smooth_body = false;
    let mut wide_body = false;
    let mut first_smooth_row = height;
    let mut last_smooth_row = 0;
    let mut first_wide_row = height;
    let mut last_wide_row = 0;
    let margin = (width as usize / 8).max(1);
    let inner = width as usize - margin * 2;
    // A composited wallpaper can have only a one-level change between adjacent pixels.
    let wider = (width.min(height) / 256).clamp(2, 5);
    let wide_long = (width.min(height) / 18).clamp(16, 32);
    let wide_short = (wide_long / 2).max(8);
    let active = active_columns(previous, current);
    for section in 0..3 {
        let (start, end) = (
            (section * height / 3).max(1),
            ((section + 1) * height / 3).min(height - 1),
        );
        let mut detailed_patches = 0;
        let mut smooth_patches = 0;
        let mut smooth_center = 0;
        let mut wide_patches = 0;
        let mut wide_center = 0;
        let mut samples = 0;
        for y in (start..end).step_by(y_step) {
            let before = previous.row(y);
            let after = current.row(y);
            for x in (margin + (y as usize % x_step)..margin + inner).step_by(x_step) {
                samples += 1;
                let pixel = after[x];
                if difference(pixel, before[x]) > STILL {
                    continue;
                }
                stable += 1;
                let column = (x - margin) * 3 / inner;
                if difference(pixel, after[x - 1]) > STILL
                    && difference(pixel, current.row(y - 1)[x]) > STILL
                    && stable_patch(previous, current, x, y, 1)
                {
                    detailed_patches += 1;
                    detailed_columns[column] += 1;
                }
                if y >= wider
                    && y < height - wider
                    && smooth_texture(current, x, y, wider)
                    && stable_patch(previous, current, x, y, wider)
                {
                    smooth_patches += 1;
                    smooth_columns[column] += 1;
                    smooth_center += usize::from(column == 1);
                    first_smooth_row = first_smooth_row.min(y);
                    last_smooth_row = y;
                }
                if active[x]
                    && (wide_smooth_axis(previous, current, x, y, wide_long)
                        || wide_smooth_axis(previous, current, x, y, wide_short))
                {
                    wide_patches += 1;
                    wide_columns[column] += 1;
                    wide_center += usize::from(column == 1);
                    first_wide_row = first_wide_row.min(y);
                    last_wide_row = y;
                }
            }
        }
        // A fixed toolbar or a uniform margin cannot supply textured patches in all thirds.
        detailed_distributed &= detailed_patches >= 3 && detailed_patches * 100 >= samples;
        smooth_bands += usize::from(smooth_patches >= 3 && smooth_patches * 500 >= samples);
        wide_bands += usize::from(wide_patches >= 3 && wide_patches * 400 >= samples);
        if section == 1 {
            smooth_body = smooth_center >= 3 && smooth_center * 800 >= samples;
            wide_body = wide_center >= 3 && wide_center * 800 >= samples;
        }
        sampled += samples;
    }
    let detailed = detailed_distributed
        && detailed_columns.iter().sum::<usize>() * 20 >= sampled
        && detailed_columns[1] * 150 >= sampled
        && (detailed_columns[0] + detailed_columns[2]) * 150 >= sampled;
    // A fast scroll exposes most of the wallpaper at new coordinates. Use the
    // background still visible in the gaps, with evidence in the center of the
    // page and across vertically separated parts of the viewport.
    let smooth = smooth_body
        && smooth_bands >= 2
        && last_smooth_row - first_smooth_row >= height / 3
        && smooth_columns.iter().sum::<usize>() * 300 >= sampled
        && (smooth_columns[0] + smooth_columns[2]) * 600 >= sampled;
    // 3. 透明窗口下的模糊壁纸、照片壁纸与一维渐变在宽尺度与活动列空隙中仍呈跨区缓变
    let wide_smooth = wide_body
        && wide_bands >= 2
        && last_wide_row - first_wide_row >= height / 3
        && wide_columns.iter().sum::<usize>() * 300 >= sampled
        && (wide_columns[0] + wide_columns[2]) * 600 >= sampled;
    (stable * 3 >= sampled && detailed) || smooth || wide_smooth
}

/// 【长图拼接】【非均匀静止底色判定】检查 previous 与 current 活动滚动列中的静止像素是否存在明显跨区色差，用于兜底透明叠窗识别
pub(crate) fn has_varied_stationary_background(previous: &Image, current: &Image) -> bool {
    let (width, height) = (current.width(), current.height());
    if previous.width() != width || previous.height() != height || width < 16 || height < 32 {
        return false;
    }
    let active = active_columns(previous, current);
    let x_step = (width / 64).max(3) as usize;
    let y_step = (height / 48).max(3) as usize;
    let margin = (width as usize / 8).max(1);
    let (mut min_r, mut max_r) = (255u32, 0u32);
    let (mut min_g, mut max_g) = (255u32, 0u32);
    let (mut min_b, mut max_b) = (255u32, 0u32);
    let mut sections_seen = [0usize; 3];
    for y in (1..height - 1).step_by(y_step) {
        let section = ((y * 3) / height).clamp(0, 2) as usize;
        let before = previous.row(y);
        let after = current.row(y);
        for x in (margin..width as usize - margin).step_by(x_step) {
            if !active[x]
                || difference(before[x], after[x]) > STILL
                || !stable_patch(previous, current, x, y, 1)
            {
                continue;
            }
            let px = after[x];
            let (r, g, b) = ((px >> 16) & 255, (px >> 8) & 255, px & 255);
            min_r = min_r.min(r);
            max_r = max_r.max(r);
            min_g = min_g.min(g);
            max_g = max_g.max(g);
            min_b = min_b.min(b);
            max_b = max_b.max(b);
            sections_seen[section] += 1;
        }
    }
    let spread = max_r
        .saturating_sub(min_r)
        .max(max_g.saturating_sub(min_g))
        .max(max_b.saturating_sub(min_b));
    let bands = sections_seen.iter().filter(|&&count| count >= 4).count();
    bands >= 2 && spread >= 10
}

/// 【长图拼接】【边缘固定栏】在 previous 与 current 的 edge 端检查 limit 内稳定且有边界跳变的固定栏行数，返回裁剪高度
pub(crate) fn edge_trim(previous: &Image, current: &Image, edge: Edge, limit: i32) -> i32 {
    let width = current.width() as usize;
    let step = width.div_ceil(96);
    let columns = (0..width).step_by(step);
    let samples = columns.len();
    let row_at = |distance| match edge {
        Edge::End => current.height() - 1 - distance,
        _ => distance,
    };
    for trim in 0..limit.min(current.height() / 4) {
        let y = row_at(trim);
        let before = previous.row(y);
        let after = current.row(y);
        let changed = columns
            .clone()
            .filter(|&x| difference(before[x], after[x]) > STILL)
            .count();
        if changed * 20 <= samples {
            continue;
        }
        if trim < 3 {
            break;
        }
        let outer = row_at(trim - 1);
        let edge_before = previous.row(outer);
        let edge_after = current.row(outer);
        let boundary = columns
            .clone()
            .filter(|&x| {
                difference(edge_before[x], before[x]) >= 12
                    && difference(edge_after[x], after[x]) >= 12
            })
            .count();
        if boundary * 3 >= samples * 2 {
            return trim;
        }
        break;
    }
    0
}

#[derive(Clone, Copy)]
struct RowFit {
    row: usize,
    rank: f32,
    residual: f32,
    exact_texture: bool,
}

#[derive(Clone, Copy)]
struct Fit {
    rank: f32,
    residual: f32,
}

struct Samples {
    width: usize,
    height: usize,
    // The high byte marks pixels that changed at their screen position.
    before: Vec<u32>,
    after: Vec<u32>,
}

impl Samples {
    /// 【长图拼接】【抽样构建】按 column_step 与列运动计数 motion 从 previous、current 抽取变化列样本并返回
    fn new(previous: &Image, current: &Image, column_step: usize, motion: &[usize]) -> Self {
        let columns: Vec<_> = motion
            .chunks(column_step)
            .enumerate()
            .filter_map(|(bucket, values)| {
                let (sample, weight) = values
                    .iter()
                    .enumerate()
                    .max_by_key(|&(_, weight)| weight)
                    .unwrap();
                (*weight > 0).then_some(bucket * column_step + sample)
            })
            .collect();
        let width = columns.len();
        let height = current.height() as usize;
        let mut samples = Self {
            width,
            height,
            before: Vec::with_capacity(width * height),
            after: Vec::with_capacity(width * height),
        };
        for (before, after) in previous
            .pixels()
            .chunks_exact(current.width() as usize)
            .zip(current.pixels().chunks_exact(current.width() as usize))
        {
            for &x in &columns {
                let (a, b) = (before[x], after[x]);
                let changed = if difference(a, b) > STILL { CHANGED } else { 0 };
                samples.before.push(a & 0x00ff_ffff | changed);
                samples.after.push(b & 0x00ff_ffff | changed);
            }
        }
        samples
    }

    /// 【长图拼接】【纵向分布】判断样本中存在至少两个变化像素的行在纵向上是否跨越四分之一高度，返回布尔值
    fn has_distributed_change(&self) -> bool {
        let mut changed = self
            .after
            .chunks_exact(self.width)
            .enumerate()
            .filter(|(_, row)| {
                row.iter()
                    .filter(|&&pixel| pixel & CHANGED != 0)
                    .take(2)
                    .count()
                    == 2
            })
            .map(|(y, _)| y);
        changed
            .next()
            .zip(changed.next_back())
            .is_some_and(|(first, last)| last - first >= self.height / 4)
    }

    /// 【长图拼接】【位移评分】按候选偏移 offset、行预算 row_budget 与最少有效像素数 minimum_pixels 评分，复用 rows 返回拟合指标
    fn score(
        &self,
        offset: i32,
        row_budget: usize,
        minimum_pixels: usize,
        rows: &mut Vec<RowFit>,
    ) -> Option<Fit> {
        let start = (-offset).max(0) as usize;
        let end = self.height - offset.max(0) as usize;
        let length = end - start;
        let samples = length.min(row_budget);
        rows.clear();
        for sample in 0..samples {
            let first = sample * length / samples;
            let next = (sample + 1) * length / samples;
            // Vary the sample inside each interval to avoid locking the search
            // to one phase of text, repeated artwork rows, or display scaling.
            let y = start + first + sample % (next - first);
            let old = (y as i32 + offset) as usize * self.width;
            let new = y * self.width;
            let (mut count, mut residual) = (0, 0);
            let (mut one_sided, mut one_sided_residual) = (0, 0);
            let previous = &self.before[old..old + self.width];
            let current = &self.after[new..new + self.width];
            for (&a, &b) in previous.iter().zip(current) {
                if a & b & CHANGED != 0 {
                    count += 1;
                    residual += difference(a, b);
                } else if (a | b) & CHANGED != 0 {
                    one_sided += 1;
                    one_sided_residual += difference(a, b);
                }
            }
            if count >= minimum_pixels {
                let paired = residual as f32 / count as f32;
                // A newly exposed background pixel can agree with another gap.
                // Include one-sided changes in ranking to distinguish this from
                // the correct shift of faint translucent foreground.
                let combined = (residual + one_sided_residual) as f32 / (count + one_sided) as f32;
                let exact_texture = combined == 0.0
                    && previous.windows(2).zip(current.windows(2)).any(|(a, b)| {
                        a[0] & a[1] & b[0] & b[1] & CHANGED != 0 && difference(a[0], a[1]) > STILL
                    });
                rows.push(RowFit {
                    row: y,
                    rank: (paired + combined) * 0.5,
                    residual: paired,
                    exact_texture,
                });
            }
        }
        // Exclude uncovered backdrop gaps only when at least two thirds of the
        // rows with motion evidence agree across a substantial part of the overlap.
        let keep = rows.len() - rows.len() / 3;
        if keep < MIN_ROWS {
            return None;
        }
        let (_, cutoff, _) =
            rows.select_nth_unstable_by(keep - 1, |a, b| a.rank.total_cmp(&b.rank));
        let cutoff = cutoff.rank;
        let (mut first, mut last) = (end, start);
        let (mut rank, mut residual) = (0.0, 0.0);
        for fit in &rows[..keep] {
            first = first.min(fit.row);
            last = last.max(fit.row);
            rank += fit.rank;
            residual += fit.residual;
        }
        // Equivalent rows can fall on either side of the partition. Include
        // their full extent in the spatial check.
        let mut exact_rows = 0;
        for fit in rows.iter().filter(|fit| fit.rank <= cutoff) {
            if fit.rank == cutoff {
                first = first.min(fit.row);
                last = last.max(fit.row);
            }
            exact_rows += usize::from(fit.exact_texture);
        }
        // In short overlaps a single image card may contain enough exact
        // textured rows to align even though the blank margins do not move.
        let exact = cutoff == 0.0 && exact_rows >= MIN_EXACT_ROWS.max(samples.div_ceil(3));
        (last + 1 - first >= length.div_ceil(2) || exact).then_some(Fit {
            rank: rank / keep as f32,
            residual: residual / keep as f32,
        })
    }
}

pub(crate) enum Alignment {
    Offset(i32),
    Rejected,
    InsufficientEvidence,
}

/// 【长图拼接】【列运动统计】隔行统计 previous 与 current 各列发生明显变化的次数，返回按列计数的数组
fn column_motion(previous: &Image, current: &Image) -> Vec<usize> {
    let mut counts = vec![0; current.width() as usize];
    for y in (0..current.height()).step_by((current.height() as usize / 128).max(1)) {
        for ((count, &a), &b) in counts.iter_mut().zip(previous.row(y)).zip(current.row(y)) {
            *count += usize::from(difference(a, b) > STILL);
        }
    }
    counts
}

/// 【长图拼接】【前景对齐】在固定背景下按 previous、current、minimum_overlap 与 accept_diff 估计滚动位移，返回对齐结果
pub(crate) fn align(
    previous: &Image,
    current: &Image,
    minimum_overlap: i32,
    accept_diff: f32,
) -> Alignment {
    let height = current.height();
    let minimum_overlap = minimum_overlap.max(MIN_ROWS as i32);
    let maximum = height - minimum_overlap;
    if maximum <= 0 {
        return Alignment::InsufficientEvidence;
    }
    let width = current.width() as usize;
    let motion = column_motion(previous, current);
    // In each horizontal interval, sample a pixel that changed on screen.
    // A regular grid can miss narrow text even when its displacement is clear.
    let moving_columns = motion.iter().filter(|&&count| count > 0).count();
    let stride = width.div_ceil(72).min(moving_columns.div_ceil(24).max(1));
    let coarse = Samples::new(previous, current, stride, &motion);
    if coarse.width < 2 || !coarse.has_distributed_change() {
        return Alignment::Offset(0);
    }
    let mut rows = Vec::new();
    let mut ranked: Vec<_> = (-maximum..=maximum)
        .filter_map(|d| coarse.score(d, 72, 2, &mut rows).map(|fit| (d, fit.rank)))
        .collect();
    drop(coarse);
    ranked.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
    let mut finalists = vec![0];
    // Search independently of the brightness signatures. Refine several separated
    // candidates so repeated lists or wallpaper patterns cannot win by a tie.
    for (d, _) in ranked {
        if finalists.iter().all(|other| (d - other).abs() > 2) {
            finalists.push(d);
            if finalists.len() == 9 {
                break;
            }
        }
    }
    let stride = width.div_ceil(384);
    let fine = Samples::new(previous, current, stride, &motion);
    let mut candidates: Vec<_> = finalists
        .into_iter()
        .flat_map(|d| (d - 2).max(-maximum)..=(d + 2).min(maximum))
        .collect();
    candidates.sort_unstable();
    candidates.dedup();
    let mut ranked: Vec<_> = candidates
        .into_iter()
        .filter_map(|d| {
            fine.score(d, 160, 8_usize.div_ceil(stride).max(2), &mut rows)
                .map(|fit| (d, fit))
        })
        .collect();
    ranked.sort_unstable_by(|a, b| a.1.rank.total_cmp(&b.1.rank));
    let Some(&(best, fit)) = ranked.first() else {
        return match backdrop_translucent::align(previous, current, minimum_overlap, &motion) {
            backdrop_translucent::TranslucentAlignment::Offset(offset) => Alignment::Offset(offset),
            _ => Alignment::InsufficientEvidence,
        };
    };
    if fit.residual > accept_diff.min(MAX_RESIDUAL) {
        // 1. 半透明前景随固定背景移动会产生整体颜色漂移，原始色差超限时改用背景无关的梯度结构对齐
        return match backdrop_translucent::align(previous, current, minimum_overlap, &motion) {
            backdrop_translucent::TranslucentAlignment::Offset(offset) => Alignment::Offset(offset),
            _ => Alignment::Rejected,
        };
    }
    let margin = (fit.rank * 0.15).max(0.35);
    let ambiguous = ranked.iter().skip(1).any(|&(other, other_fit)| {
        let separation = if other == 0 || best == 0 { 0 } else { 2 };
        (best - other).abs() > separation && other_fit.rank < fit.rank + margin
    });
    if ambiguous {
        return Alignment::Rejected;
    }
    // 2. 原始匹配存在非零底色残差时，用无底色偏置的梯度对齐复核周期性歧义与真实位移
    if fit.residual > 0.5 {
        return match backdrop_translucent::align(previous, current, minimum_overlap, &motion) {
            backdrop_translucent::TranslucentAlignment::Offset(offset) => Alignment::Offset(offset),
            backdrop_translucent::TranslucentAlignment::Ambiguous => Alignment::Rejected,
            backdrop_translucent::TranslucentAlignment::NoMatch => Alignment::Offset(best),
        };
    }
    Alignment::Offset(best)
}
