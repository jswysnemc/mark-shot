//! 【长图拼接】【长图存储】维护双向增长像素缓冲、细胞多帧投票状态机以及首尾端帧还原逻辑

use crate::overlay::{Bands, CELL, Mask, NEAR, cells, detailed as detailed_cell, same, span};
use crate::profile::{Sampler, Signature};
use shot_image::buffer::allocate;
use shot_image::{Image, ImageError, ImageView, MAX_PIXELS};

const VERIFIED: u16 = u16::MAX;
const FLOATED: u16 = 1 << 15;
const COUNT: u16 = 0b1111 << SHIFT;
const SHIFT: u16 = 11;
const VOTES: u16 = 3;
const ROW: u16 = (1 << SHIFT) - 1;

/// 【长图拼接】【无遮挡状态】构造来自屏幕行 y 的初始未遮挡细胞状态字并返回
fn state(y: usize) -> u16 {
    covered_state(y, 0)
}

/// 【长图拼接】【遮挡状态】按屏幕行 y 与置信度 sure 编码细胞状态字并返回
fn covered_state(y: usize, sure: u8) -> u16 {
    let row = (y & ROW as usize) as u16;
    if sure == 0 {
        row | 1 << SHIFT
    } else {
        row | u16::from(sure.min(14)) << SHIFT | FLOATED
    }
}

/// 【长图拼接】【读取票数】从细胞状态字 state 提取当前票数或遮挡置信度并返回
fn votes(state: u16) -> u16 {
    (state & COUNT) >> SHIFT
}

/// 【长图拼接】【读取行号】从细胞状态字 state 提取最近一次观测所属屏幕行号并返回
fn seen(state: u16) -> u16 {
    state & ROW
}

/// 【长图拼接】【端帧优先判定】根据细胞状态 state 与端帧遮挡置信度 sure 判断是否应由端帧像素覆盖，返回布尔值
fn from_end(state: u16, sure: Option<u8>) -> bool {
    if state == VERIFIED {
        false
    } else if state & FLOATED != 0 {
        true
    } else {
        votes(state) < 2 && sure.is_some_and(|sure| sure < NEAR)
    }
}

#[derive(Clone)]
struct End {
    top: i32,
    frame: Image,
    sure: Option<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Fit {
    pub detailed: usize,
    pub checked: usize,
    pub alike: usize,
}

#[derive(Default)]
pub(crate) struct LongImage {
    pixels: Vec<u32>,
    width: i32,
    top: usize,
    used: usize,
    pub cols: Signature,
    states: Vec<u16>,
    pub tainted: Vec<u8>,
    cells: usize,
    bands: Option<Bands>,
    ends: [Option<End>; 2],
    later: usize,
    pub revision: u64,
}

impl LongImage {
    /// 【长图拼接】【重置首帧】用首帧 seed 与对应签名 cols 重置内部像素缓冲、状态表与端帧记录，返回结果
    pub fn reset(&mut self, seed: &Image, cols: Signature) -> Result<(), ImageError> {
        let mut pixels = allocate(seed.pixels().len())?;
        pixels.copy_from_slice(seed.pixels());
        let cells = cells(seed.width());
        let rows = seed.height() as usize;
        let mut states = Vec::new();
        states
            .try_reserve_exact(rows * cells)
            .map_err(|_| ImageError::Allocation)?;
        for y in 0..rows {
            states.extend(std::iter::repeat_n(state(y), cells));
        }
        *self = Self {
            pixels,
            width: seed.width(),
            used: rows,
            cols,
            states,
            tainted: vec![0; rows],
            cells,
            bands: Some(Bands::new(seed.width())),
            ends: [0, 1].map(|_| {
                Some(End {
                    top: 0,
                    frame: seed.clone(),
                    sure: None,
                })
            }),
            later: 1,
            revision: self.revision.wrapping_add(1),
            ..Self::default()
        };
        Ok(())
    }

    /// 【长图拼接】【端帧记录】当 frame 触达长图顶端或底端时保存该帧及其遮挡置信度，无返回值
    pub fn ended(&mut self, frame: &Image, top: i32, mask: Option<&Mask>) {
        if frame.width() != self.width {
            return;
        }
        let rows = frame.height().max(0) as usize;
        let sure = mask
            .filter(|mask| mask.cells == self.cells && mask.rows == rows)
            .map(|mask| mask.sure_cells().to_vec());
        let (first, last) = (top <= 0, top + frame.height() >= self.used as i32);
        if !first && !last {
            return;
        }
        for (side, at) in [first, last].into_iter().enumerate() {
            if at {
                self.ends[side] = Some(End {
                    top,
                    frame: frame.clone(),
                    sure: sure.clone(),
                });
                self.later = side;
            }
        }
        self.revision = self.revision.wrapping_add(1);
    }

    /// 【长图拼接】【内部宽度】返回长图内部垂直存储的列宽
    pub fn width(&self) -> i32 {
        self.width
    }

    /// 【长图拼接】【内部高度】返回长图当前已提交的总行数
    pub fn height(&self) -> i32 {
        self.used as i32
    }

    /// 【长图拼接】【分配字节】返回内部像素向量当前分配的字节数
    pub fn allocated_bytes(&self) -> usize {
        self.pixels.capacity() * std::mem::size_of::<u32>()
    }

    /// 【长图拼接】【只读行切片】返回内部第 y 行的 ARGB 像素切片
    pub fn row(&self, y: i32) -> &[u32] {
        assert!(y >= 0 && (y as usize) < self.used);
        let start = (self.top + y as usize) * self.width as usize;
        &self.pixels[start..start + self.width as usize]
    }

    /// 【长图拼接】【可变行切片】返回内部第 y 行的可变 ARGB 像素切片
    fn row_mut(&mut self, y: usize) -> &mut [u32] {
        let width = self.width as usize;
        let start = (self.top + y) * width;
        &mut self.pixels[start..start + width]
    }

    /// 【长图拼接】【还原单像素】按内部坐标 x、l 返回经端帧规则还原后的 ARGB 像素，与 image() 逐像素一致
    pub fn resolved_pixel(&self, x: i32, l: i32) -> u32 {
        assert!(x >= 0 && x < self.width && l >= 0 && (l as usize) < self.used);
        let cx = x as usize / CELL;
        let state = self.states[l as usize * self.cells + cx];
        let later = self.later.min(1);
        for end in [&self.ends[later], &self.ends[1 - later]]
            .into_iter()
            .flatten()
        {
            let y = l - end.top;
            if y >= 0 && y < end.frame.height() {
                let sure = end
                    .sure
                    .as_ref()
                    .map(|sure| sure[y as usize * self.cells + cx]);
                if from_end(state, sure) {
                    return end.frame.row(y)[x as usize];
                }
            }
        }
        self.row(l)[x as usize]
    }

    /// 【长图拼接】【借用视图】返回当前已拼像素的只读 ImageView，空图返回 None
    pub fn view(&self) -> Option<ImageView<'_>> {
        let width = self.width as usize;
        let start = self.top * width;
        ImageView::new(
            &self.pixels[start..start + self.used * width],
            self.width,
            self.height(),
            width,
        )
        .ok()
    }

    /// 【长图拼接】【构建完整图】复制已拼像素并按端帧规则还原首尾遮挡区域，返回完整 Image
    pub fn image(&self) -> Result<Image, ImageError> {
        let width = self.width as usize;
        let mut data = Vec::new();
        data.try_reserve_exact(self.used * width)
            .map_err(|_| ImageError::Allocation)?;
        let start = self.top * width;
        data.extend_from_slice(&self.pixels[start..start + self.used * width]);
        let later = self.later.min(1);
        for end in [&self.ends[1 - later], &self.ends[later]]
            .into_iter()
            .flatten()
        {
            let rows = end.top.max(0)..(end.top + end.frame.height()).min(self.used as i32);
            for l in rows {
                let y = (l - end.top) as usize;
                let (now, l) = (end.frame.row(y as i32), l as usize);
                let row = &mut data[l * width..(l + 1) * width];
                for cx in 0..self.cells {
                    let sure = end.sure.as_ref().map(|sure| sure[y * self.cells + cx]);
                    if from_end(self.states[l * self.cells + cx], sure) {
                        let range = span(cx, width);
                        row[range.clone()].copy_from_slice(&now[range]);
                    }
                }
            }
        }
        Image::from_pixels(self.width, self.height(), data)
    }

    /// 【长图拼接】【扩容预留】按顶部增长量 grow_top 与底部增长量 grow_bottom 预留像素空间，返回结果
    fn ensure_room(&mut self, grow_top: usize, grow_bottom: usize) -> Result<(), ImageError> {
        let width = self.width as usize;
        let target = self
            .used
            .checked_add(grow_top)
            .and_then(|n| n.checked_add(grow_bottom))
            .ok_or(ImageError::Dimensions)?;
        let limit = MAX_PIXELS / (width + crate::profile::BAND_COUNT);
        if target > limit {
            return Err(ImageError::Dimensions);
        }
        if self.top < grow_top {
            let reserve = grow_top + (target / 8).max(256);
            let mut grown = Vec::new();
            grown
                .try_reserve_exact((reserve + self.used + grow_bottom) * width)
                .map_err(|_| ImageError::Allocation)?;
            grown.resize(reserve * width, 0);
            let start = self.top * width;
            grown.extend_from_slice(&self.pixels[start..start + self.used * width]);
            self.pixels = grown;
            self.top = reserve;
        }
        let needed = self.top + self.used + grow_bottom;
        if needed * width > self.pixels.capacity() {
            let rows = (needed + needed / 2)
                .max(needed + 256)
                .min(self.top + limit);
            self.pixels
                .try_reserve_exact(rows * width - self.pixels.len())
                .map_err(|_| ImageError::Allocation)?;
        }
        Ok(())
    }

    /// 【长图拼接】【新行元数据】依据掩码 mask 生成帧行 y 的细胞状态迭代器及签名带污染位图
    fn fresh(&self, mask: Option<&Mask>, y: usize) -> (impl Iterator<Item = u16>, u8) {
        let covered = mask.filter(|mask| y < mask.rows && mask.cells == self.cells);
        let tainted = match (covered, &self.bands) {
            (Some(mask), Some(bands)) => bands.of(mask.row(y)),
            _ => 0,
        };
        // Whole rows from the backdrop path must stay intact in the preview
        // and export, including where a previously saved end overlaps them.
        let states = (0..self.cells).map(move |cx| {
            if mask.is_none() {
                VERIFIED
            } else {
                covered_state(y, covered.map_or(0, |m| m.sure(y, cx)))
            }
        });
        (states, tainted)
    }

    /// 【长图拼接】【底端追加】裁剪底部固定栏 trim 行后将 frame 末段 rows 行及签名追加到长图末尾，返回结果
    pub fn append(
        &mut self,
        frame: &Image,
        cols: &Signature,
        rows: i32,
        trim: i32,
        mask: Option<&Mask>,
    ) -> Result<(), ImageError> {
        let rows = rows.clamp(0, frame.height().min(cols.len() as i32)) as usize;
        let trim = trim.clamp(0, (self.used as i32 - 1).max(0)) as usize;
        self.cols
            .try_reserve(rows)
            .map_err(|_| ImageError::Allocation)?;
        self.states
            .try_reserve(rows * self.cells)
            .map_err(|_| ImageError::Allocation)?;
        self.tainted
            .try_reserve(rows)
            .map_err(|_| ImageError::Allocation)?;
        self.ensure_room(0, rows.saturating_sub(trim))?;
        self.used -= trim;
        self.cols.truncate(self.used);
        self.states.truncate(self.used * self.cells);
        self.tainted.truncate(self.used);
        self.pixels
            .truncate((self.top + self.used) * self.width as usize);
        for i in 0..rows {
            let y = frame.height() as usize - rows + i;
            self.pixels.extend_from_slice(frame.row(y as i32));
            self.cols.push(cols[y]);
            let (states, tainted) = self.fresh(mask, y);
            let states: Vec<u16> = states.collect();
            self.states.extend(states);
            self.tainted.push(tainted);
        }
        self.used += rows;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    /// 【长图拼接】【顶端前插】裁剪顶部固定栏 trim 行后将 frame 前段 rows 行及签名插入长图开头，返回结果
    pub fn prepend(
        &mut self,
        frame: &Image,
        cols: &Signature,
        rows: i32,
        trim: i32,
        mask: Option<&Mask>,
    ) -> Result<(), ImageError> {
        let rows = rows.clamp(0, frame.height().min(cols.len() as i32)) as usize;
        let trim = trim.clamp(0, (self.used as i32 - 1).max(0)) as usize;
        let kept = self.used - trim;
        let mut merged = Vec::new();
        merged
            .try_reserve_exact(rows + kept)
            .map_err(|_| ImageError::Allocation)?;
        merged.extend_from_slice(&cols[..rows]);
        merged.extend_from_slice(&self.cols[trim..]);
        let mut states = Vec::new();
        states
            .try_reserve_exact((rows + kept) * self.cells)
            .map_err(|_| ImageError::Allocation)?;
        let mut tainted = Vec::new();
        tainted
            .try_reserve_exact(rows + kept)
            .map_err(|_| ImageError::Allocation)?;
        for y in 0..rows {
            let (row, taint) = self.fresh(mask, y);
            states.extend(row);
            tainted.push(taint);
        }
        states.extend_from_slice(&self.states[trim * self.cells..]);
        tainted.extend_from_slice(&self.tainted[trim..]);
        self.ensure_room(rows.saturating_sub(trim), 0)?;
        self.top += trim;
        self.used -= trim;
        let width = self.width as usize;
        for i in 0..rows {
            let start = (self.top - rows + i) * width;
            self.pixels[start..start + width].copy_from_slice(frame.row(i as i32));
        }
        self.top -= rows;
        self.used += rows;
        for end in self.ends.iter_mut().flatten() {
            end.top += (rows - trim) as i32;
        }
        self.cols = merged;
        self.states = states;
        self.tainted = tainted;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    /// 【长图拼接】【像素一致性校验】在位置 top 处比对 frame 与已存长图的未遮挡纹理细胞，返回 Fit 统计
    pub fn fit(
        &self,
        frame: &Image,
        top: i32,
        known: Option<&Mask>,
        here: Option<&Mask>,
        fresh: std::ops::Range<i32>,
    ) -> Fit {
        let cw = self.cells;
        let width = self.width as usize;
        let rows = frame.height() as usize;
        let fits = |mask: &&Mask| mask.cells == cw && mask.rows == rows;
        let (known, here) = (known.filter(fits), here.filter(fits));
        let mut fit = Fit::default();
        if frame.width() != self.width {
            return fit;
        }
        for y in (0..frame.height()).step_by(2) {
            let l = top + y;
            if l < 0 || l >= self.used as i32 || fresh.contains(&l) {
                continue;
            }
            let (stored, now) = (self.row(l), frame.row(y));
            let y = y as usize;
            for cx in 0..cw {
                let range = span(cx, width);
                let cell = &now[range.clone()];
                let s = self.states[l as usize * cw + cx];
                if !detailed_cell(cell)
                    || known.is_some_and(|mask| mask.sure(y, cx) > 0)
                    || (s != VERIFIED && s & FLOATED != 0)
                {
                    continue;
                }
                fit.detailed += 1;
                if here.is_some_and(|mask| mask.sure(y, cx) > 0 || mask.changing(y, cx)) {
                    continue;
                }
                fit.checked += 1;
                fit.alike += usize::from(same(&stored[range], cell));
            }
        }
        fit
    }

    /// 【长图拼接】【多帧投票修复】用新帧 frame 在位置 top 处的无遮挡视图确认或替换既有细胞，并刷新签名与污染标记，无返回值
    pub fn observe(
        &mut self,
        frame: &Image,
        top: i32,
        mask: &Mask,
        sampler: &Sampler,
        fresh: std::ops::Range<i32>,
    ) {
        let cw = self.cells;
        if frame.width() != self.width || mask.cells != cw || mask.rows != frame.height() as usize {
            return;
        }
        let width = self.width as usize;
        let mut changed = false;
        let mut touched_rows = Vec::new();
        // 1. 逐行遍历重叠区间，根据遮挡状态与跨行投票决定保留、替换或锁定 VERIFIED
        for l in top.max(0)..(top + frame.height()).min(self.used as i32) {
            if fresh.contains(&l) {
                continue;
            }
            let (y, l) = ((l - top) as usize, l as usize);
            let covered: Vec<bool> = (0..cw).map(mask.row(y)).collect();
            let now = frame.row(y as i32);
            let mut written = false;
            let mut retagged = false;
            for (cx, &covered) in covered.iter().enumerate() {
                let s = self.states[l * cw + cx];
                if s == VERIFIED {
                    continue;
                }
                let floated = s & FLOATED != 0;
                let range = span(cx, width);
                let start = (self.top + l) * width;
                let stored = &self.pixels[start + range.start..start + range.end];
                let view = &now[range.clone()];
                if covered {
                    let sure = mask.sure(y, cx);
                    if floated && u16::from(sure) < votes(s) {
                        if stored != view {
                            self.row_mut(l)[range].copy_from_slice(view);
                            written = true;
                        }
                        self.states[l * cw + cx] = covered_state(y, sure);
                    }
                    continue;
                }
                let elsewhere = seen(s) != seen(state(y));
                let agrees = same(stored, view);
                let next = if floated {
                    if stored != view {
                        self.row_mut(l)[range].copy_from_slice(view);
                        written = true;
                    }
                    state(y)
                } else if agrees && !elsewhere {
                    continue;
                } else if agrees {
                    if votes(s) + 1 >= VOTES {
                        if stored != view {
                            self.row_mut(l)[range].copy_from_slice(view);
                            written = true;
                        }
                        VERIFIED
                    } else {
                        seen(state(y)) | (votes(s) + 1) << SHIFT
                    }
                } else if votes(s) > 1 {
                    s & !COUNT | (votes(s) - 1) << SHIFT
                } else {
                    self.row_mut(l)[range].copy_from_slice(view);
                    written = true;
                    state(y)
                };
                retagged |= (next & FLOATED) != (s & FLOATED);
                self.states[l * cw + cx] = next;
            }
            if written {
                self.cols[l] = sampler.profile(self.row(l as i32));
                changed = true;
            }
            if written || retagged {
                touched_rows.push(l);
            }
        }
        // 2. 更新受影响行的签名带污染位图并递增修订号
        if let Some(bands) = &self.bands {
            for l in touched_rows {
                let states = &self.states[l * cw..(l + 1) * cw];
                self.tainted[l] =
                    bands.of(|cx| states[cx] != VERIFIED && states[cx] & FLOATED != 0);
            }
        }
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
    }
}
