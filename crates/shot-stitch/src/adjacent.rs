//! 【长图拼接】【相邻搜索】在相邻两帧间执行预测邻域精搜与全局粗细搜索，输出候选偏移列表

use crate::comparison::{Skip, Window, frame_diff};
use crate::profile::{Signature, Weights};
use crate::session::Stitcher;
use crate::types::NO_MATCH;

struct Search<'a> {
    previous: &'a Signature,
    current: &'a Signature,
    weights: &'a Weights,
    window: Window,
    skips: (Skip<'a>, Skip<'a>),
    top: Vec<(i32, f32)>,
}

const CANDIDATES: usize = 6;

impl Search<'_> {
    /// 【长图拼接】【候选探测】评估单个偏移 offset 的签名差异，并在非极大抑制窗口内保留最优若干候选，无返回值
    fn probe(&mut self, offset: i32) {
        let diff = frame_diff(
            self.previous,
            self.current,
            offset,
            self.window,
            self.weights,
            self.skips,
        );
        if diff >= NO_MATCH {
            return;
        }
        if let Some(near) = self.top.iter_mut().find(|t| (t.0 - offset).abs() <= 6) {
            if diff < near.1 {
                *near = (offset, diff);
            }
        } else if self.top.len() < CANDIDATES {
            self.top.push((offset, diff));
        } else if let Some(worst) = self.top.iter_mut().max_by(|a, b| a.1.total_cmp(&b.1))
            && diff < worst.1
        {
            *worst = (offset, diff);
        }
    }

    /// 【长图拼接】【候选排序】按差异升序返回候选偏移列表，无候选时返回包含 NO_MATCH 的默认项
    fn ranked(mut self) -> Vec<(i32, f32)> {
        self.top.sort_by(|a, b| a.1.total_cmp(&b.1));
        if self.top.is_empty() {
            self.top.push((0, NO_MATCH));
        }
        self.top
    }
}

/// 【长图拼接】【偏移迭代器】以预测值 prediction 为中心向外双向遍历 [-maximum, maximum] 范围内的全部偏移
fn offsets(maximum: i32, prediction: i32) -> impl Iterator<Item = i32> {
    let prediction = prediction.clamp(-maximum, maximum);
    std::iter::once(prediction).chain((1..=maximum * 2).flat_map(move |delta| {
        [prediction + delta, prediction - delta]
            .into_iter()
            .filter(move |&x| (-maximum..=maximum).contains(&x))
    }))
}

impl Stitcher {
    /// 【长图拼接】【相邻偏移检索】对当前帧签名 cols 搜索与上一帧最匹配的若干候选偏移及差异值并返回
    pub(crate) fn find_offsets(&self, cols: &Signature) -> Vec<(i32, f32)> {
        if self.last_cols.is_empty() || cols.is_empty() {
            return vec![(0, NO_MATCH)];
        }
        let maximum = (self.last_cols.len() as i32 - self.config.min_overlap).max(0);
        let mut search = Search {
            previous: &self.last_cols,
            current: cols,
            weights: &self.motion.weights,
            window: self.window(),
            skips: (Skip(&self.skip), Skip(&self.skip_before)),
            top: Vec::new(),
        };
        // 1. 优先在上一帧位移附近 128 像素窗口内逐像素搜索
        let predicted = self.last_offset.clamp(-maximum, maximum);
        for offset in offsets(maximum, predicted).take_while(|o| (o - predicted).abs() <= 128) {
            search.probe(offset);
        }
        // 2. 窗口外以步长 3 粗搜覆盖大跳变
        for offset in (-maximum..=maximum).step_by(3) {
            if (offset - predicted).abs() > 128 {
                search.probe(offset);
            }
        }
        // 3. 在粗搜保留的候选邻域内逐像素精修
        let coarse: Vec<i32> = search.top.iter().map(|t| t.0).collect();
        for offset in coarse {
            for candidate in (-maximum).max(offset - 2)..=maximum.min(offset + 2) {
                search.probe(candidate);
            }
        }
        search.ranked()
    }
}

#[cfg(test)]
mod tests {
    use super::offsets;

    #[test]
    fn prediction_covers_opposite_edge() {
        let mut values: Vec<_> = offsets(5, 4).collect();
        assert_eq!(values[0], 4);
        values.sort_unstable();
        assert_eq!(values, (-5..=5).collect::<Vec<_>>());
    }
}
