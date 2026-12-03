//! 【长图拼接】【行特征提取】计算多带行亮度签名、首帧布局一致性与精确行匹配

use crate::overlay::near;
use crate::types::NO_MATCH;
use shot_image::{Image, ImageError, MAX_PIXELS};

pub const BAND_COUNT: usize = 8;
pub type Signature = Vec<[f32; BAND_COUNT]>;
pub type Weights = [f32; BAND_COUNT];
pub const ALL_BANDS: Weights = [1.0; BAND_COUNT];
pub const ROW_MAX_DIFF: f32 = 2.0;

/// 【长图拼接】【带列区间】按宽度 width 与带号 band 计算对应采样的闭区间列范围
pub fn band_columns(width: i32, band: usize) -> (i32, i32) {
    if width <= 0 {
        return (0, 0);
    }
    let span = (0.96_f32 - 0.04_f32) / BAND_COUNT as f32;
    let start = 0.04 + span * band as f32;
    let first = (width as f32 * start).round() as i32;
    let last = (width as f32 * (start + span * 0.95)).round() as i32;
    (
        first.clamp(0, width - 1),
        last.clamp(first.clamp(0, width - 1), width - 1),
    )
}

/// 【长图拼接】【签名计算】提取 frame 每行的多带亮度特征，返回 Signature 或维度分配错误
pub fn compute(frame: &Image) -> Result<Signature, ImageError> {
    let rows = frame.height() as usize;
    if (frame.width() as usize + BAND_COUNT)
        .checked_mul(rows)
        .is_none_or(|count| count > MAX_PIXELS)
    {
        return Err(ImageError::Dimensions);
    }
    let mut result = Vec::new();
    result
        .try_reserve_exact(rows)
        .map_err(|_| ImageError::Allocation)?;
    let sampler = Sampler::new(frame.width());
    result.extend((0..rows).map(|y| sampler.profile(frame.row(y as i32))));
    Ok(result)
}

const LAYOUT_EDGE: f32 = 12.0;
const LAYOUT_ROW_EDGES: usize = 8;
const LAYOUT_CONTENT_ROWS: usize = 24;
const LAYOUT_TRANSITIONS: usize = 16;
const LAYOUT_WINDOW: i32 = 24;

/// 【长图拼接】【亮度换算】将 ARGB 像素转换为 BT.601 灰度亮度值并返回
fn luma(pixel: u32) -> f32 {
    0.299 * ((pixel >> 16) & 255) as f32
        + 0.587 * ((pixel >> 8) & 255) as f32
        + 0.114 * (pixel & 255) as f32
}

/// 【长图拼接】【内容行判定】判断单行像素 row 是否包含足够数量的亮度跳变边缘，返回布尔值
fn layout_content(row: &[u32]) -> bool {
    row.windows(2)
        .filter(|pair| (luma(pair[1]) - luma(pair[0])).abs() > LAYOUT_EDGE)
        .take(LAYOUT_ROW_EDGES)
        .count()
        == LAYOUT_ROW_EDGES
}

/// 【长图拼接】【首帧布局比对】比较 seed 与 frame 的内容行分布，识别窗口仅重绘配色而未滚动的场景，返回布尔值
pub(crate) fn same_layout(seed: &Image, frame: &Image) -> bool {
    if seed.width() != frame.width() || seed.height() != frame.height() {
        return false;
    }
    // 1. 提取两帧的内容行布尔掩码并确认纵向版式起伏足够明显
    let rows = |image: &Image| -> Vec<bool> {
        (0..image.height())
            .map(|y| layout_content(image.row(y)))
            .collect()
    };
    let (before, after) = (rows(seed), rows(frame));
    let transitions = |rows: &[bool]| rows.windows(2).filter(|pair| pair[0] != pair[1]).count();
    if transitions(&before) < LAYOUT_TRANSITIONS || transitions(&after) < LAYOUT_TRANSITIONS {
        return false;
    }
    // 2. 在小位移窗口内统计零偏移与其他偏移的重合率，确认零偏移具有明显优势
    let height = seed.height();
    let mut zero = (0, 0);
    let mut best_other = 0.0_f32;
    for offset in -LAYOUT_WINDOW..=LAYOUT_WINDOW {
        let start = (-offset).max(0);
        let end = height.min(height - offset);
        let (mut compared, mut mismatched) = (0, 0);
        for y in start..end {
            let first = before[(y + offset) as usize];
            let second = after[y as usize];
            if first || second {
                compared += 1;
                mismatched += usize::from(first != second);
            }
        }
        if compared < LAYOUT_CONTENT_ROWS {
            continue;
        }
        if offset == 0 {
            zero = (compared, mismatched);
        } else {
            best_other = best_other.max(1.0 - mismatched as f32 / compared as f32);
        }
    }
    if zero.0 < LAYOUT_CONTENT_ROWS {
        return false;
    }
    let agreement = 1.0 - zero.1 as f32 / zero.0 as f32;
    agreement >= 0.85 && agreement - best_other >= 0.06
}

/// 【长图拼接】【单行采样器】预计算各带采样起点、数量与步长，支持按需单行重算签名
pub(crate) struct Sampler {
    bands: [(i32, i32, f32); BAND_COUNT],
    width: i32,
}

impl Sampler {
    /// 【长图拼接】【采样器构造】按图像宽度 width 初始化各带采样点参数并返回 Sampler
    pub fn new(width: i32) -> Self {
        let bands = std::array::from_fn(|band| {
            let (start, end) = band_columns(width, band);
            let count = (end - start + 1).clamp(1, 9);
            let step = if count > 1 {
                (end - start) as f32 / (count - 1) as f32
            } else {
                0.0
            };
            (start, count, step)
        });
        Self { bands, width }
    }

    /// 【长图拼接】【单行签名】对像素行 row 计算 8 个采样子带的平均亮度并返回数组
    pub fn profile(&self, row: &[u32]) -> [f32; BAND_COUNT] {
        self.bands.map(|(start, count, step)| {
            let mut sum = 0.0;
            for i in 0..count {
                let x = ((start as f32 + i as f32 * step).round() as i32).clamp(0, self.width - 1);
                let pixel = row[x as usize];
                sum += luma(pixel);
            }
            sum / count as f32
        })
    }
}

/// 【长图拼接】【边缘裁剪高度】按总高 height 与比例 ratio 计算需忽略的边缘行数并返回
fn scaled_ignore(height: i32, ratio: f32) -> i32 {
    if height < 80 {
        0
    } else {
        (height / 4).min(16.max((height as f32 * ratio) as i32))
    }
}

/// 【长图拼接】【顶部忽略行】按帧高 height 返回顶部默认忽略行数
pub fn top_ignore(height: i32) -> i32 {
    scaled_ignore(height, 0.10)
}

/// 【长图拼接】【底部忽略行】按帧高 height 返回底部默认忽略行数
pub fn bottom_ignore(height: i32) -> i32 {
    scaled_ignore(height, 0.08)
}

/// 【长图拼接】【左右忽略列】按帧宽 width 返回左右边缘需跳过的列数
pub fn side_ignore(width: i32) -> i32 {
    if width <= 0 {
        0
    } else {
        50.max(width / 20)
            .min(width / 3)
            .min(((width - 1) / 2).max(0))
    }
}

/// 【长图拼接】【行像素差异】计算两行像素 a 与 b 在 start 起宽 width 区间内的 RGB 平均绝对差并返回
pub fn row_diff(a: &[u32], b: &[u32], start: i32, width: i32) -> f32 {
    if start < 0
        || width <= 0
        || (i64::from(start) + i64::from(width)) as usize > a.len().min(b.len())
    {
        return NO_MATCH;
    }
    let mut sum = 0.0;
    let mut count = 0;
    for x in (start as usize..(start + width) as usize).step_by((width / 256).max(1) as usize) {
        for shift in [16, 8, 0] {
            sum += (((a[x] >> shift) & 255) as i32 - ((b[x] >> shift) & 255) as i32).abs() as f32;
            count += 1;
        }
    }
    if count > 0 {
        sum / count as f32
    } else {
        NO_MATCH
    }
}

const SAMPLES: usize = 256;
const MIN_MOVING: usize = 16;
const MIN_EDGES: usize = 8;

/// 【长图拼接】【运动列筛选】对比 previous 与 current，选出实际发生变化的采样列索引列表并返回
pub(crate) fn moving_columns(previous: &Image, current: &Image) -> Vec<usize> {
    let (w, h) = (current.width(), current.height());
    let side = side_ignore(w).max(0) as usize;
    let all = side..(w.max(0) as usize).saturating_sub(side);
    let even = |columns: &[usize]| -> Vec<usize> {
        let step = columns.len().div_ceil(SAMPLES).max(1);
        columns.iter().step_by(step).copied().collect()
    };
    let every: Vec<usize> = all.collect();
    if previous.width() != w || previous.height() != h {
        return even(&every);
    }
    // 1. 隔行扫描候选列，标记前后两帧像素超出容差的运动列
    let candidates = even(&every);
    let mut moved = vec![false; candidates.len()];
    for y in (0..h).step_by(4) {
        let (before, now) = (previous.row(y), current.row(y));
        for (moved, &x) in moved.iter_mut().zip(&candidates) {
            *moved |= !near(before[x], now[x]);
        }
    }
    // 2. 运动列数量足够时仅保留运动列，否则退回全部候选列
    let moving: Vec<usize> = candidates
        .iter()
        .zip(&moved)
        .filter(|(_, moved)| **moved)
        .map(|(&x, _)| x)
        .collect();
    if moving.len() < MIN_MOVING {
        candidates
    } else {
        moving
    }
}

/// 【长图拼接】【精确行比对】按指定列 columns 比较两行 a 与 b 是否逐像素近似一致，内容过平返回 None
pub(crate) fn rows_alike(a: &[u32], b: &[u32], columns: &[usize]) -> Option<bool> {
    if columns.iter().any(|&x| x >= a.len().min(b.len())) {
        return None;
    }
    let edges = columns
        .windows(2)
        .filter(|pair| !near(b[pair[0]], b[pair[1]]))
        .count();
    if edges < MIN_EDGES {
        return None;
    }
    Some(columns.iter().all(|&x| near(a[x], b[x])))
}

/// 【长图拼接】【精确行计数】在偏移 offset 与列集合 columns 下统计 previous 与 current 隔行精确匹配的行数
pub(crate) fn exact_rows(previous: &Image, current: &Image, offset: i32, columns: &[usize]) -> i32 {
    let (w, h) = (current.width(), current.height());
    if previous.width() != w || previous.height() != h {
        return 0;
    }
    (0..h)
        .step_by(2)
        .filter(|&y| (0..h).contains(&(y + offset)))
        .filter(|&y| rows_alike(previous.row(y + offset), current.row(y), columns) == Some(true))
        .count() as i32
}
