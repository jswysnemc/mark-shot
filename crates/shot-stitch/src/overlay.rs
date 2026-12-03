//! 【长图拼接】【浮层隔离】识别随屏幕静止的浮动界面元素与自变化视频区域，生成细胞级遮挡掩码

use crate::profile::{BAND_COUNT, band_columns};
use shot_image::Image;

pub(crate) const CELL: usize = 8;
const GROW_X: usize = 2;
const GROW_Y: usize = 16;
const TOLERANCE: u32 = 8;
const RESTLESS_SHARE: f32 = 0.25;
const LIFE: u8 = 6;

/// 【长图拼接】【近似像素】判断像素 a 与 b 的各 RGB 通道差是否均不超过容差 TOLERANCE，返回布尔值
#[inline]
pub(crate) fn near(a: u32, b: u32) -> bool {
    let close = |s: u32| ((a >> s) & 255).abs_diff((b >> s) & 255) <= TOLERANCE;
    a == b || (close(16) && close(8) && close(0))
}

/// 【长图拼接】【细胞相似】判断两个像素切片 a 与 b 长度相同且逐像素近似相等，返回布尔值
pub(crate) fn same(a: &[u32], b: &[u32]) -> bool {
    a == b || (a.len() == b.len() && a.iter().zip(b).all(|(&x, &y)| near(x, y)))
}

/// 【长图拼接】【纹理细胞】判断像素细胞 cell 是否存在明显内部颜色变化，返回布尔值
pub(crate) fn detailed(cell: &[u32]) -> bool {
    cell.iter().any(|&p| !near(p, cell[0]))
}

/// 【长图拼接】【细胞列数】按图像宽度 width 计算水平方向细胞数量并返回
pub(crate) fn cells(width: i32) -> usize {
    (width.max(0) as usize).div_ceil(CELL)
}

/// 【长图拼接】【细胞列区间】按细胞索引 cx 与图像宽度 width 计算对应像素列范围并返回
pub(crate) fn span(cx: usize, width: usize) -> std::ops::Range<usize> {
    cx * CELL..((cx + 1) * CELL).min(width)
}

/// 【长图拼接】【签名带映射】记录每个签名带覆盖的细胞列区间，用于将遮挡映射为带级跳过位图
#[derive(Clone)]
pub(crate) struct Bands([(usize, usize); BAND_COUNT]);

impl Bands {
    /// 【长图拼接】【带映射构造】按图像宽度 width 预计算各签名带对应的细胞范围并返回 Bands
    pub fn new(width: i32) -> Self {
        Self(std::array::from_fn(|g| {
            let (first, last) = band_columns(width, g);
            (first.max(0) as usize / CELL, last.max(0) as usize / CELL)
        }))
    }

    /// 【长图拼接】【带污染位图】通过谓词 hit 扫描各带内的细胞，返回受影响的签名带位掩码
    pub fn of(&self, hit: impl Fn(usize) -> bool) -> u8 {
        let mut bits = 0;
        for (g, &(first, last)) in self.0.iter().enumerate() {
            if (first..=last).any(&hit) {
                bits |= 1 << g;
            }
        }
        bits
    }
}

const FOUND: u8 = LIFE + 2;
pub(crate) const NEAR: u8 = LIFE + 1;

/// 【长图拼接】【遮挡掩码】保存每个屏幕细胞的浮层存续寿命、置信度以及自变化标记
#[derive(Clone, Default)]
pub(crate) struct Mask {
    pub cells: usize,
    pub rows: usize,
    life: Vec<u8>,
    sure: Vec<u8>,
    changing: Vec<bool>,
}

impl Mask {
    /// 【长图拼接】【空掩码构造】按尺寸 width 与 height 分配全零遮挡掩码并返回 Mask
    pub fn empty(width: i32, height: i32) -> Self {
        let (cells, rows) = (cells(width), height.max(0) as usize);
        Self {
            cells,
            rows,
            life: vec![0; cells * rows],
            sure: vec![0; cells * rows],
            changing: vec![false; cells * rows],
        }
    }

    /// 【长图拼接】【自变化查询】返回第 y 行第 cx 细胞是否相对上一帧独立变化
    pub fn changing(&self, y: usize, cx: usize) -> bool {
        self.changing[y * self.cells + cx]
    }

    /// 【长图拼接】【遮挡置信度】返回第 y 行第 cx 细胞的遮挡置信度，0 表示未被遮挡
    pub fn sure(&self, y: usize, cx: usize) -> u8 {
        self.sure[y * self.cells + cx]
    }

    /// 【长图拼接】【置信度切片】返回按行展开的全部细胞遮挡置信度只读切片
    pub fn sure_cells(&self) -> &[u8] {
        &self.sure
    }

    /// 【长图拼接】【行遮挡谓词】返回查询第 y 行任意细胞是否被遮挡的闭包
    pub fn row(&self, y: usize) -> impl Fn(usize) -> bool + '_ {
        let row = &self.sure[y * self.cells..(y + 1) * self.cells];
        move |cx| row[cx] > 0
    }

    /// 【长图拼接】【遮挡占比】计算当前帧被遮挡细胞占全屏细胞的比例并返回
    pub fn share(&self) -> f32 {
        self.sure.iter().filter(|&&sure| sure > 0).count() as f32 / self.sure.len().max(1) as f32
    }

    /// 【长图拼接】【尺寸匹配】检查当前掩码维度是否与图像 image 一致，返回布尔值
    fn fits(&self, image: &Image) -> bool {
        self.cells == cells(image.width()) && self.rows == image.height() as usize
    }

    /// 【长图拼接】【整行遮挡】将 rows 区间内所有细胞标记为已确认浮层遮挡，无返回值
    pub fn cover_rows(&mut self, rows: std::ops::Range<usize>) {
        let rows = rows.start.min(self.rows)..rows.end.min(self.rows);
        self.sure[rows.start * self.cells..rows.end * self.cells].fill(FOUND);
    }

    /// 【长图拼接】【自变化带掩码】按 bands 返回每行存在自变化细胞的签名带位掩码列表
    pub fn changing_band_rows(&self, bands: &Bands) -> Vec<u8> {
        (0..self.rows)
            .map(|y| bands.of(|cx| self.changing(y, cx)))
            .collect()
    }

    /// 【长图拼接】【浮层带掩码】按 bands 返回每行存在浮层遮挡的签名带位掩码列表
    pub fn band_rows(&self, bands: &Bands) -> Vec<u8> {
        (0..self.rows).map(|y| bands.of(self.row(y))).collect()
    }
}

const AHEAD: u8 = 1;
const AHEAD_DIFFERS: u8 = 1 << 1;
const BEHIND: u8 = 1 << 2;
const BEHIND_DIFFERS: u8 = 1 << 3;
const STILL: u8 = 1 << 4;
const DETAILED: u8 = 1 << 5;

/// 【长图拼接】【浮层检测】对比 previous 与 current 在偏移 offset 下的细胞变化，结合历史掩码 earlier 与固定栏 bars 输出新掩码
pub(crate) fn find(
    previous: &Image,
    current: &Image,
    offset: i32,
    earlier: Option<&Mask>,
    bars: (usize, usize),
) -> Mask {
    let (w, h) = (current.width() as usize, current.height() as usize);
    let mut mask = Mask::empty(current.width(), current.height());
    if previous.width() != current.width() || previous.height() != current.height() {
        return mask;
    }
    let earlier = earlier.filter(|earlier| earlier.fits(current));
    if offset == 0 {
        return earlier.cloned().map_or(mask, |mut earlier| {
            earlier.changing.fill(false);
            earlier
        });
    }
    // 1. 逐细胞标记纹理、静止状态以及前后对应滚动位置的差异标志
    let cw = mask.cells;
    let page = bars.0.min(h) as i64..h.saturating_sub(bars.1) as i64;
    let at = |y: i64| page.contains(&y).then_some(y as usize);
    let mut known = vec![0u8; cw * h];
    for y in 0..h {
        let (before, now) = (previous.row(y as i32), current.row(y as i32));
        let ahead = at(y as i64 + offset as i64);
        let behind = at(y as i64 - offset as i64);
        let ahead_same = ahead.is_some_and(|a| previous.row(a as i32) == now);
        let behind_same = behind.is_some_and(|b| current.row(b as i32) == before);
        let still_row = before == now;
        for cx in 0..cw {
            let range = span(cx, w);
            let cell = &now[range.clone()];
            let mut bits = 0;
            if detailed(cell) {
                bits |= DETAILED;
            }
            if still_row || same(&before[range.clone()], cell) {
                bits |= STILL;
            }
            if let Some(a) = ahead {
                bits |= AHEAD;
                if !ahead_same && !same(&previous.row(a as i32)[range.clone()], cell) {
                    bits |= AHEAD_DIFFERS;
                }
            }
            if let Some(b) = behind {
                bits |= BEHIND;
                if !behind_same && !same(&current.row(b as i32)[range.clone()], &before[range]) {
                    bits |= BEHIND_DIFFERS;
                }
            }
            known[y * cw + cx] = bits;
        }
    }
    // 2. 区分真正随页滚动的元素、屏幕静止浮层以及页面自变化区域
    let has = |bits: u8, flag: u8| bits & flag != 0;
    let moves = |bits: u8| {
        (has(bits, AHEAD) && !has(bits, AHEAD_DIFFERS))
            || (has(bits, BEHIND) && !has(bits, BEHIND_DIFFERS))
    };
    let stays = |bits: u8| has(bits, STILL) && has(bits, DETAILED) && !moves(bits);
    let mut found = vec![0u8; cw * h];
    let (mut compared, mut restless) = (0usize, 0usize);
    for y in 0..h {
        for cx in 0..cw {
            let c = y * cw + cx;
            let bits = known[c];
            let ahead = at(y as i64 + offset as i64).map_or(0, |a| known[a * cw + cx]);
            let behind = at(y as i64 - offset as i64).map_or(0, |b| known[b * cw + cx]);
            let differs_ahead =
                has(bits, AHEAD_DIFFERS) && !(stays(ahead) || has(ahead, AHEAD_DIFFERS));
            let differs_behind =
                has(bits, BEHIND_DIFFERS) && !(stays(behind) || has(behind, BEHIND_DIFFERS));
            let float = if has(bits, AHEAD) {
                let own = stays(bits) || has(bits, BEHIND_DIFFERS);
                has(bits, AHEAD_DIFFERS) && (own || differs_ahead)
            } else {
                stays(bits) || differs_behind
            };
            if float {
                found[c] = if has(bits, STILL) { 1 } else { 2 };
            }
            mask.changing[c] = float && !has(bits, STILL);
            if has(bits, AHEAD) {
                compared += 1;
                restless += usize::from(float && !has(bits, STILL));
            }
        }
    }
    // 3. 结合存续寿命与水平垂直膨胀，吸收浮层柔边阴影并输出最终置信度
    let trust_restless = (restless as f32) <= compared as f32 * RESTLESS_SHARE;
    let seeds: Vec<bool> = found
        .iter()
        .map(|&f| f == 1 || (f == 2 && trust_restless))
        .collect();
    for (c, life) in mask.life.iter_mut().enumerate() {
        *life = if seeds[c] {
            LIFE
        } else {
            earlier.map_or(0, |earlier| earlier.life[c].saturating_sub(1))
        };
    }
    let lingering: Vec<bool> = mask.life.iter().map(|&life| life > 0).collect();
    let (mut near, mut near_any) = (vec![false; cw * h], vec![false; cw * h]);
    grow(&seeds, cw, h, &mut near);
    grow(&lingering, cw, h, &mut near_any);
    for (c, sure) in mask.sure.iter_mut().enumerate() {
        *sure = if seeds[c] {
            FOUND
        } else if near[c] {
            NEAR
        } else if lingering[c] {
            mask.life[c]
        } else {
            u8::from(near_any[c])
        };
    }
    mask
}

/// 【长图拼接】【掩码膨胀】将种子掩码 seeds 按 GROW_X 与 GROW_Y 扩展并写入输出切片 out，无返回值
fn grow(seeds: &[bool], cw: usize, h: usize, out: &mut [bool]) {
    // 1. 先沿水平方向按细胞扩展
    let mut wide = vec![false; cw * h];
    for y in 0..h {
        let row = &seeds[y * cw..(y + 1) * cw];
        for cx in (0..cw).filter(|&cx| row[cx]) {
            wide[y * cw + cx.saturating_sub(GROW_X)..y * cw + (cx + GROW_X + 1).min(cw)].fill(true);
        }
    }
    // 2. 再用滑动窗口沿垂直方向线性时间扩展
    for cx in 0..cw {
        let mut count = 0usize;
        for y in 0..h + GROW_Y {
            if y < h && wide[y * cw + cx] {
                count += 1;
            }
            if y > 2 * GROW_Y && wide[(y - 2 * GROW_Y - 1) * cw + cx] {
                count -= 1;
            }
            if y >= GROW_Y {
                out[(y - GROW_Y) * cw + cx] = count > 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【长图拼接测试】【构造测试页】按起始行 origin 与尺寸返回确定性纹理像素缓冲区
    fn page(origin: i32, width: i32, height: i32) -> Vec<u32> {
        (origin..origin + height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    0xff000000
                        | ((y as u32).wrapping_mul(2_654_435_761) ^ (x as u32 * 977)) & 0xffffff
                })
            })
            .collect()
    }

    /// 【长图拼接测试】【包装图像】将像素数组包装为 64x120 图像并返回
    fn image(pixels: Vec<u32>) -> Image {
        Image::from_pixels(64, 120, pixels).unwrap()
    }

    #[test]
    fn opaque_and_translucent_floats_are_found_and_the_page_is_not() {
        let (before, mut after) = (page(0, 64, 120), page(20, 64, 120));
        for y in 40..50 {
            for x in 8..24 {
                after[y * 64 + x] = 0xff3a6ea5;
            }
            for x in 40..56 {
                after[y * 64 + x] = (after[y * 64 + x] >> 1) & 0x7f7f7f | 0xff000000;
            }
        }
        let mut before = before;
        for y in 40..50 {
            for x in 8..24 {
                before[y * 64 + x] = 0xff3a6ea5;
            }
        }
        let mask = find(&image(before), &image(after), 20, None, (0, 0));
        assert!((mask.sure(45, 1) > 0) && (mask.sure(45, 2) > 0));
        assert!((mask.sure(45, 5) > 0) && (mask.sure(45, 6) > 0));
        assert!(!(mask.sure(80, 4) > 0));
        assert!(!(mask.sure(2, 4) > 0));
    }

    #[test]
    fn the_page_just_shown_under_a_flat_header_is_the_page() {
        let frame = |origin: i32| {
            let mut pixels = page(origin, 64, 120);
            pixels[..20 * 64].fill(0xff202020);
            image(pixels)
        };
        let mask = find(&frame(100), &frame(70), -30, None, (20, 0));
        for y in 20 + GROW_Y..120 {
            for cx in 0..8 {
                assert_eq!(mask.sure(y, cx), 0, "row {y}, cell {cx}");
            }
        }
    }
}
