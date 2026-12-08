//! 【长图拼接】【核心状态机】执行帧对齐、浮层排除、首帧重绘识别、全局重访检索与双向提交

use crate::backdrop;
use crate::comparison::{Skip, frame_diff};
use crate::fixed_regions::Observation;
use crate::overlay::{self, Bands, Mask};
use crate::profile::{
    BAND_COUNT, Sampler, Signature, compute, exact_rows, moving_columns, same_layout,
};
use crate::session::Stitcher;
use crate::types::{LineMatch, NO_MATCH, overhang};
use crate::{Axis, Edge, Status, StitchResult};
use shot_image::{Image, ImageError};

const MIN_CHECKED: usize = 32;
const MIN_EXACT_ROWS: i32 = 8;

#[derive(Clone, Copy)]
struct Placement {
    position: i32,
    offset: i32,
    confidence: f32,
    line: Option<LineMatch>,
}

impl Stitcher {
    /// 【长图拼接】【帧输入入口】接收原始帧 raw_frame 执行拼接，发生错误时回滚固定栏与运动掩码状态，返回 StitchResult
    pub fn push(&mut self, raw_frame: Image) -> Result<StitchResult, ImageError> {
        let fixed = self.fixed.clone();
        let motion = self.motion.clone();
        let result = self.push_inner(raw_frame);
        if result.is_err() {
            self.fixed = fixed;
            self.motion = motion;
        }
        result
    }

    /// 【长图拼接】【边缘恢复】依次尝试边缘签名搜索与连续行像素匹配以恢复 frame 的延展放置位置，返回 Placement
    fn recover(&self, frame: &Image, cols: &Signature, predicted: i32) -> Option<Placement> {
        let (position, confidence) = self.find_edge(cols, predicted);
        if confidence <= self.config.accept_diff {
            return Some(Placement {
                position,
                offset: position - self.anchor,
                confidence,
                line: None,
            });
        }
        let line = self.find_line_run(frame, predicted);
        if line.diff > self.config.accept_diff || line.rows < self.config.min_overlap {
            return None;
        }
        Some(Placement {
            position: line.position,
            offset: line.position - self.anchor,
            confidence: line.diff,
            line: Some(line),
        })
    }

    /// 【长图拼接】【已知位采纳】将不产生新增长度的帧 frame 合并到已知位置 position，更新锚点与投票后返回 NoProgress
    fn adopt(&mut self, frame: Image, cols: Signature, position: i32, offset: i32) -> StitchResult {
        let height = frame.height();
        let mask = self.floats(&frame, offset);
        self.take_in(&frame, position, mask.as_ref(), 0..0);
        self.long.ended(&frame, position, mask.as_ref());
        self.anchor = position;
        self.last_offset = offset;
        self.pending_edge = Edge::None;
        self.remember(frame, cols, mask);
        StitchResult {
            status: Status::NoProgress,
            position,
            frame_length: height,
            ..StitchResult::default()
        }
    }

    /// 【长图拼接】【计算浮层掩码】按偏移 offset 复用或重新检测 frame 的浮层与固定栏遮挡掩码并返回
    fn floats(&mut self, frame: &Image, offset: i32) -> Option<Mask> {
        let mut mask = match self.early.take() {
            Some((at, mask)) if at == offset => mask,
            _ => {
                let last = self.last_frame.as_ref()?;
                let (top, bottom) = if self.fixed.known() {
                    (self.fixed.top(), self.fixed.bottom())
                } else {
                    crate::fixed_regions::bars(last, frame)
                };
                let bars = (top.max(0) as usize, bottom.max(0) as usize);
                overlay::find(last, frame, offset, self.mask.as_ref(), bars)
            }
        };
        let height = frame.height().max(0) as usize;
        mask.cover_rows(0..self.fixed.top().max(0) as usize);
        mask.cover_rows(height.saturating_sub(self.fixed.bottom().max(0) as usize)..height);
        Some(mask)
    }

    /// 【长图拼接】【像素重合校验】在位置 top 验证 frame 与既有长图未遮挡纹理细胞是否达成像素级多数一致，返回布尔值
    fn agrees(
        &self,
        frame: &Image,
        top: i32,
        mask: Option<&Mask>,
        fresh: std::ops::Range<i32>,
    ) -> bool {
        if self.backed == Some(top - self.anchor) {
            return true;
        }
        let fit = self.long.fit(frame, top, self.mask.as_ref(), mask, fresh);
        if fit.checked >= MIN_CHECKED {
            fit.alike * 3 >= fit.checked * 2 && fit.alike * 2 >= fit.detailed
        } else {
            fit.detailed < MIN_CHECKED
        }
    }

    /// 【长图拼接】【全图兜底重访】当局部匹配失败时先在整张长图搜索精确位置，若仍失败则对透明非均匀静止底色尝试前景对齐
    fn look_everywhere(
        &mut self,
        frame: Image,
        cols: Signature,
        min_append: i32,
    ) -> Option<StitchResult> {
        if self.long.height() >= frame.height() {
            self.screen_skip(&cols);
            self.long_skip.clone_from(&self.long.tainted);
            self.early = None;
            self.backed = None;
            let places = self.known_places(&cols);
            if let Some(position) = places
                .into_iter()
                .map(|(position, _)| position)
                .find(|&position| self.fits_at(&frame, position))
            {
                let offset = position - self.anchor;
                if let Some(last) = &self.last_frame {
                    self.fixed.observe(last, &frame, offset);
                }
                return Some(self.adopt(frame, cols, position, offset));
            }
        }
        // 1. 常规匹配均失败时，仅在活动滚动列存在非均匀静止底色时回落到透明前景对齐
        let last = self.last_frame.as_ref()?;
        if last.height() != frame.height()
            || !backdrop::has_varied_stationary_background(last, &frame)
        {
            return None;
        }
        match backdrop::align(
            last,
            &frame,
            self.config.min_overlap,
            self.config.accept_diff,
        ) {
            backdrop::Alignment::Offset(offset) if offset != 0 => self
                .place_over_backdrop(frame, cols, offset, min_append)
                .ok(),
            _ => None,
        }
    }

    /// 【长图拼接】【位置试配】针对候选位置 position 计算浮层掩码并检验像素一致性，同时缓存掩码供后续复用
    fn fits_at(&mut self, frame: &Image, position: i32) -> bool {
        let offset = position - self.anchor;
        let mask = self.floats(frame, offset);
        let fits = self.agrees(frame, position, mask.as_ref(), 0..0);
        self.early = mask.map(|mask| (offset, mask));
        fits
    }

    /// 【长图拼接】【细胞投票吸收】将 frame 在位置 top 的无遮挡像素送入长图投票修复流程，无返回值
    fn take_in(
        &mut self,
        frame: &Image,
        top: i32,
        mask: Option<&Mask>,
        fresh: std::ops::Range<i32>,
    ) {
        if let Some(mask) = mask {
            self.long
                .observe(frame, top, mask, &Sampler::new(frame.width()), fresh);
        }
    }

    /// 【长图拼接】【优选偏移】先以签名找候选偏移，再在误差上界内以精确匹配行数择优，返回 (offset, diff, exact_rows)
    fn pick_offset(&self, frame: &Image, cols: &Signature, columns: &[usize]) -> (i32, f32, i32) {
        let candidates = self.find_offsets(cols);
        let best = candidates[0];
        let Some(last) = self.last_frame.as_ref() else {
            return (best.0, best.1, 0);
        };
        if best.1 >= NO_MATCH {
            return (best.0, best.1, 0);
        }
        let bound = (best.1 * 3.0).max(self.config.accept_diff);
        candidates
            .iter()
            .filter(|candidate| candidate.1 <= bound)
            .map(|&candidate| (exact_rows(last, frame, candidate.0, columns), candidate))
            .max_by(|a, b| a.0.cmp(&b.0).then(b.1.1.total_cmp(&a.1.1)))
            .map_or((best.0, best.1, 0), |(rows, (offset, diff))| {
                (offset, diff, rows)
            })
    }

    /// 【长图拼接】【剔除浮层重算】在偏移 offset 下检测并屏蔽浮层与自变化带，必要时重算帧间差异并返回更优置信度
    fn leave_out_floats(
        &mut self,
        frame: &Image,
        cols: &Signature,
        offset: i32,
        confidence: f32,
    ) -> f32 {
        let Some(mask) = self.floats(frame, offset) else {
            return confidence;
        };
        if mask.share() > 0.5 {
            return confidence;
        }
        let bands = Bands::new(frame.width());
        let changing = mask.changing_band_rows(&bands);
        let rows: Vec<u8> = mask
            .band_rows(&bands)
            .iter()
            .zip(&changing)
            .map(|(floats, changing)| floats | changing)
            .collect();
        for (skip, bits) in self.skip.iter_mut().zip(&rows) {
            *skip |= bits;
        }
        for (y, bits) in rows.iter().enumerate() {
            let at = self.anchor + y as i32;
            if let Some(skip) = usize::try_from(at)
                .ok()
                .and_then(|at| self.long_skip.get_mut(at))
            {
                *skip |= bits;
            }
        }
        self.early = Some((offset, mask));
        if confidence <= self.config.accept_diff {
            return confidence;
        }
        let window = self.window();
        confidence.min(frame_diff(
            &self.last_cols,
            cols,
            offset,
            window,
            &self.motion.weights,
            (Skip(&self.skip), Skip(&self.skip_before)),
        ))
    }

    /// 【长图拼接】【构造屏幕跳过位图】合并历史浮层与前后两帧无变化签名带，用于排除静止区域干扰，无返回值
    fn screen_skip(&mut self, cols: &Signature) {
        self.skip.clear();
        self.skip_before.clear();
        if self.last_cols.len() != cols.len() {
            return;
        }
        if let Some(mask) = self.mask.as_ref().filter(|mask| mask.rows == cols.len()) {
            self.skip_before = mask.changing_band_rows(&Bands::new(self.long.width()));
        }
        let floated = self
            .mask
            .as_ref()
            .filter(|mask| mask.rows == cols.len())
            .map(|mask| mask.band_rows(&Bands::new(self.long.width())));
        self.skip.extend(
            cols.iter()
                .zip(&self.last_cols)
                .enumerate()
                .map(|(y, (now, before))| {
                    let mut bits = floated.as_ref().map_or(0, |floated| floated[y]);
                    for g in 0..BAND_COUNT {
                        if (now[g] - before[g]).abs() < 0.5 {
                            bits |= 1 << g;
                        }
                    }
                    bits
                }),
        );
    }

    /// 【长图拼接】【静止跳过位图】偏移为零时仅保留已知浮层带跳过标记，无返回值
    fn unmoved(&mut self, height: usize) {
        self.skip.clear();
        if let Some(mask) = self.mask.as_ref().filter(|mask| mask.rows == height) {
            self.skip = mask.band_rows(&Bands::new(self.long.width()));
        }
    }

    /// 【长图拼接】【观测固定栏】在存在上一帧时结合偏移 offset 扫描固定顶底栏并返回本次观测结果
    fn observe_fixed(&mut self, frame: &Image, offset: i32) -> Observation {
        self.last_frame
            .as_ref()
            .map(|last| self.fixed.observe(last, frame, offset))
            .unwrap_or_default()
    }

    /// 【长图拼接】【计算边缘裁剪】根据固定栏观测 observation 与放置位置计算顶部与底部安全裁剪行数并返回
    fn trims(&self, observation: Observation, position: i32, height: i32, full: i32) -> (i32, i32) {
        let (amount, edge) = overhang(position, height, full);
        if amount <= 0 {
            return (0, 0);
        }
        if edge == Edge::End {
            let footer = if observation.valid {
                observation.footer
            } else {
                self.fixed.bottom()
            };
            let maximum = (full - 1)
                .min(height / 3)
                .min(full / 3)
                .min(full - position)
                .max(0);
            (0, footer.clamp(0, maximum))
        } else {
            let header = if observation.valid {
                observation.header
            } else {
                self.fixed.top()
            };
            (header.clamp(0, (height - amount).min(full - 1).max(0)), 0)
        }
    }

    /// 【长图拼接】【边缘评分】按裁剪量 trim 评估放置方案 placement 的超出量、边界方向、重叠差异与重叠行数
    fn score_edge(
        &self,
        cols: &Signature,
        placement: Placement,
        trim: (i32, i32),
    ) -> (i32, Edge, f32, i32) {
        let (amount, edge) = overhang(
            placement.position,
            cols.len() as i32,
            self.long.height() - trim.1,
        );
        if amount <= 0 {
            return (amount, edge, 0.0, 0);
        }
        if let Some(line) = placement.line.filter(|line| line.edge == edge) {
            return (amount, edge, placement.confidence, line.rows);
        }
        let excluded = if edge == Edge::Start {
            (trim.0, 0)
        } else {
            (0, trim.1)
        };
        let (diff, length) = self.known_diff(cols, placement.position, excluded);
        (amount, edge, diff, length)
    }

    /// 【长图拼接】【提交增长】按 placement、trim 与可选 mask 将 frame 与 cols 追加或前置到长图并更新统计，返回 StitchResult
    fn commit_growth(
        &mut self,
        frame: Image,
        cols: Signature,
        placement: Placement,
        trim: (i32, i32),
        mask: Option<Mask>,
    ) -> Result<StitchResult, ImageError> {
        let height = frame.height();
        let full = self.long.height();
        let Placement {
            position, offset, ..
        } = placement;
        let (mut top_trim, bottom_trim) = trim;
        let (amount, edge) = overhang(position, height, full - bottom_trim);
        let delta = if edge == Edge::End {
            amount - bottom_trim
        } else {
            amount
        };
        let (top, fresh) = if edge == Edge::End {
            self.long
                .append(&frame, &cols, amount, bottom_trim, mask.as_ref())?;
            self.anchor = position;
            if mask.is_some() {
                self.best_bottom_trim = self.best_bottom_trim.max(bottom_trim);
            }
            let end = self.long.height();
            (end - height, end - amount.clamp(0, height)..end)
        } else {
            top_trim = top_trim.clamp(0, (height - amount).min(full - 1).max(0));
            self.long
                .prepend(&frame, &cols, amount + top_trim, top_trim, mask.as_ref())?;
            self.anchor = position + amount;
            if mask.is_some() {
                self.best_top_trim = self.best_top_trim.max(top_trim);
            }
            (0, 0..(amount + top_trim).clamp(0, height))
        };
        if let Some(mask) = &mask {
            self.take_in(&frame, top, Some(mask), fresh);
            self.long.ended(&frame, top, Some(mask));
        }
        self.axis_locked = true;
        self.pending_edge = Edge::None;
        if edge != Edge::None {
            self.growth_edge = edge;
        }
        self.remember(frame, cols, mask);
        self.last_offset = offset;
        self.stats.frame_count += 1;
        self.stats.total_height = self.long.height();
        self.stats.last_append = delta;
        Ok(StitchResult {
            status: Status::Appended,
            added: delta,
            edge,
            position: self.anchor,
            frame_length: height,
        })
    }

    /// 【长图拼接】【固定背景落位】按位移 offset 与最小步长 min_append 整行拼接或更新锚点，保留原始背景行并返回 StitchResult
    fn place_over_backdrop(
        &mut self,
        frame: Image,
        cols: Signature,
        offset: i32,
        min_append: i32,
    ) -> Result<StitchResult, ImageError> {
        let height = frame.height();
        let position = self.anchor + offset;
        let (amount, edge) = overhang(position, height, self.long.height());
        if amount < min_append && offset != 0 {
            // A verified small move can reveal the wallpaper before a fast
            // flick covers it. Preserve that evidence when batching growth.
            self.fixed_backdrop = true;
        }
        if amount >= min_append {
            if self.pending_edge != Edge::None && edge != self.pending_edge {
                self.pending_edge = Edge::None;
                return Ok(StitchResult::default());
            }
            // The backdrop is already visible in the pixels. Keep whole observed
            // rows so cell voting cannot combine wallpaper from different viewports.
            let placement = Placement {
                position,
                offset,
                confidence: 0.0,
                line: None,
            };
            let overlap = height - offset.abs();
            let bar = self
                .last_frame
                .as_ref()
                .map_or(0, |last| backdrop::edge_trim(last, &frame, edge, overlap));
            // Place the seam inside the overlap so the new viewport can replace
            // browser status text, shadows and other chrome at the old edge.
            let trim = bar.max((overlap / 4).min(height / 8));
            let trim = if edge == Edge::Start {
                (trim, 0)
            } else {
                (0, trim)
            };
            let result = self.commit_growth(frame, cols, placement, trim, None)?;
            self.fixed_backdrop = true;
            return Ok(result);
        }
        if amount == 0 {
            self.pending_edge = Edge::None;
            if offset != 0 {
                self.anchor = position;
                self.last_offset = offset;
                self.remember(frame, cols, None);
            }
        } else {
            self.pending_edge = edge;
        }
        Ok(StitchResult {
            status: Status::NoProgress,
            position,
            frame_length: height,
            edge: if amount > 0 { edge } else { Edge::None },
            ..StitchResult::default()
        })
    }

    /// 【长图拼接】【核心推送流程】执行转置、签名计算、相邻对齐、恢复重访、浮层验证与最终像素提交，返回 StitchResult
    fn push_inner(&mut self, raw: Image) -> Result<StitchResult, ImageError> {
        // 1. 统一坐标系并计算行签名，检测画面静止以放宽末尾补齐阈值
        let frame = if self.axis == Axis::Horizontal {
            raw.transpose()?
        } else {
            raw
        };
        let cols = compute(&frame)?;
        let settled = cols == self.previous_cols;
        self.previous_cols.clone_from(&cols);
        let min_append = if settled { 1 } else { self.config.min_append };
        if self.long.height() == 0 {
            return self.initialize(frame, cols);
        }
        if frame.width() != self.long.width() {
            return Ok(StitchResult::default());
        }
        let height = frame.height();
        let full = self.long.height();
        if cols == self.last_cols && self.last_frame.as_ref() == Some(&frame) {
            self.pending_edge = Edge::None;
            return Ok(StitchResult {
                status: Status::NoProgress,
                position: self.anchor,
                frame_length: height,
                ..StitchResult::default()
            });
        }
        // Galleries can briefly cover most of the wallpaper. Once foreground
        // motion confirmed a backdrop, keep matching and composing whole rows.
        if let Some(last) = self.last_frame.as_ref()
            && last.height() == height
            && (self.fixed_backdrop || backdrop::present(last, &frame))
        {
            match backdrop::align(
                last,
                &frame,
                self.config.min_overlap,
                self.config.accept_diff,
            ) {
                backdrop::Alignment::Offset(offset) => {
                    return self.place_over_backdrop(frame, cols, offset, min_append);
                }
                backdrop::Alignment::Rejected => return Ok(StitchResult::default()),
                backdrop::Alignment::InsufficientEvidence => {}
            }
        }
        if self.fixed_backdrop {
            return Ok(StitchResult::default());
        }
        // 2. 更新运动权重与跳过掩码，在相邻帧间寻找最优位移并剔除浮层干扰
        self.motion.observe(&self.last_cols, &cols);
        self.screen_skip(&cols);
        self.long_skip.clone_from(&self.long.tainted);
        self.early = None;
        self.backed = None;
        let columns = self
            .last_frame
            .as_ref()
            .map_or_else(Vec::new, |last| moving_columns(last, &frame));
        let (mut offset, mut confidence, exact) = self.pick_offset(&frame, &cols, &columns);
        self.backed = (exact >= MIN_EXACT_ROWS).then_some(offset);
        if confidence < NO_MATCH {
            confidence = self.leave_out_floats(&frame, &cols, offset, confidence);
        }
        if confidence > self.config.accept_diff {
            let still = frame_diff(
                &self.last_cols,
                &cols,
                0,
                self.window(),
                &self.motion.weights,
                (Skip::default(), Skip::default()),
            );
            let still_exact = self
                .last_frame
                .as_ref()
                .map_or(0, |last| exact_rows(last, &frame, 0, &columns));
            let unmoved = offset == 0 || still_exact > exact;
            if still <= self.config.accept_diff && unmoved {
                (offset, confidence) = (0, still);
                self.backed = (still_exact >= MIN_EXACT_ROWS).then_some(0);
            }
        }
        if offset == 0 {
            self.unmoved(cols.len());
        }
        // 3. 若相邻预测不可靠或与长图冲突，依次尝试首帧重绘替换、边缘恢复与全图重访
        let predicted = self.anchor + offset;
        let mut placement = Placement {
            position: predicted,
            offset,
            confidence,
            line: None,
        };
        let near_edge = self.anchor <= self.config.min_append
            || self.anchor + height >= full - self.config.min_append;
        let mut observation = self.observe_fixed(&frame, offset);
        let disagrees = confidence <= self.config.accept_diff && full >= height && {
            let (top, bottom) = self.trims(observation, predicted, height, full);
            self.known_diff(&cols, predicted, (top, bottom)).0 > self.config.accept_diff
        };
        if confidence > self.config.accept_diff || disagrees {
            if self.stats.frame_count == 1
                && self
                    .last_frame
                    .as_ref()
                    .is_some_and(|seed| same_layout(seed, &frame))
            {
                self.initialize(frame, cols)?;
                return Ok(StitchResult {
                    status: Status::NoProgress,
                    frame_length: height,
                    ..StitchResult::default()
                });
            }
            if let Some(recovered) = near_edge
                .then(|| self.recover(&frame, &cols, predicted))
                .flatten()
            {
                placement = recovered;
            } else {
                if full >= height {
                    let known = self.find_known(&cols, predicted);
                    if known.1 <= self.config.accept_diff && self.fits_at(&frame, known.0) {
                        let applied = known.0 - self.anchor;
                        if let Some(last) = &self.last_frame {
                            self.fixed.observe(last, &frame, applied);
                        }
                        return Ok(self.adopt(frame, cols, known.0, applied));
                    }
                }
                let Some(recovered) = self.recover(&frame, &cols, predicted) else {
                    return Ok(self
                        .look_everywhere(frame, cols, min_append)
                        .unwrap_or_default());
                };
                placement = recovered;
            }
        }
        // 4. 结合固定栏裁剪计算有效增长量，校验边界合法性与像素级重合后提交拼接
        if placement.offset != offset {
            observation = self.observe_fixed(&frame, placement.offset);
        }
        let (mut top_trim, mut bottom_trim) = match placement.line {
            Some(line) if line.edge == Edge::Start => (line.trim, 0),
            Some(line) => (0, line.trim),
            None => self.trims(observation, placement.position, height, full),
        };
        let (mut amount, mut edge, mut edge_diff, mut overlap) =
            self.score_edge(&cols, placement, (top_trim, bottom_trim));
        let switching =
            self.growth_edge != Edge::None && edge != Edge::None && edge != self.growth_edge;
        let boundary = (edge == Edge::Start
            && self.anchor <= self.config.min_append
            && placement.position <= 0)
            || (edge == Edge::End
                && self.anchor + height >= full - self.config.min_append
                && placement.position + height >= full - bottom_trim);
        let trusted_switch = switching
            && boundary
            && placement.confidence <= self.config.accept_diff
            && placement.offset.abs() >= self.config.min_append
            && overlap >= self.config.min_overlap;
        if amount > 0
            && full >= height
            && !trusted_switch
            && (edge_diff > self.config.accept_diff || overlap < self.config.min_overlap)
        {
            let known = self.find_known(&cols, predicted);
            if known.1 <= self.config.accept_diff && self.fits_at(&frame, known.0) {
                placement.position = known.0;
                placement.offset = known.0 - self.anchor;
                placement.line = None;
                top_trim = 0;
                bottom_trim = 0;
                (amount, edge) = overhang(placement.position, height, full);
                edge_diff = 0.0;
                overlap = height;
            }
        }
        let delta = if edge == Edge::End {
            amount - bottom_trim
        } else {
            amount
        };
        if delta >= min_append {
            if self.pending_edge != Edge::None && edge != Edge::None && edge != self.pending_edge {
                self.pending_edge = Edge::None;
                return Ok(StitchResult::default());
            }
            let changing =
                self.growth_edge != Edge::None && edge != Edge::None && edge != self.growth_edge;
            let edge_valid =
                edge_diff <= self.config.accept_diff && overlap >= self.config.min_overlap;
            let at_end = if edge == Edge::Start {
                placement.position <= 0
            } else {
                placement.position + height >= full - bottom_trim
            };
            if (changing && !trusted_switch && (!edge_valid || !at_end))
                || (!edge_valid && !trusted_switch)
            {
                return Ok(self
                    .look_everywhere(frame, cols, min_append)
                    .unwrap_or_default());
            }
            let mask = self.floats(&frame, placement.offset);
            if !self.agrees(&frame, placement.position, mask.as_ref(), 0..0) {
                return Ok(self
                    .look_everywhere(frame, cols, min_append)
                    .unwrap_or_default());
            }
            return self.commit_growth(frame, cols, placement, (top_trim, bottom_trim), mask);
        }
        // 5. 处理无增长重访或未达最小追加阈值的微动缓冲
        if amount == 0 {
            if !self.fits_at(&frame, placement.position) {
                return Ok(self
                    .look_everywhere(frame, cols, min_append)
                    .unwrap_or_default());
            }
            return Ok(self.adopt(frame, cols, placement.position, placement.offset));
        }
        self.pending_edge = edge;
        Ok(StitchResult {
            status: Status::NoProgress,
            edge,
            position: placement.position,
            frame_length: height,
            ..StitchResult::default()
        })
    }
}
