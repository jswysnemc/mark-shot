//! 【长图拼接】【全局定位】在已拼接长图中检索已知重访位置及上下边缘延展位置

use crate::profile::Signature;
use crate::session::Stitcher;
use crate::types::{Edge, NO_MATCH, overhang};

const REFINED: usize = 6;

struct Candidates {
    best: (i32, f32),
    good: (i32, f32),
    distance: i32,
}

impl Candidates {
    /// 【长图拼接】【候选更新】记录位置 pos 的差异 diff，分别维护全局最优与距 prediction 最近的达标位置，无返回值
    fn visit(&mut self, pos: i32, diff: f32, prediction: i32, accept: f32) {
        if diff < self.best.1 {
            self.best = (pos, diff);
        }
        let distance = (pos - prediction).abs();
        if diff <= accept
            && (distance < self.distance || (distance == self.distance && diff < self.good.1))
        {
            self.good = (pos, diff);
            self.distance = distance;
        }
    }
}

impl Stitcher {
    /// 【长图拼接】【已知位置检索】以 prediction 为先验在长图内部查找与 cols 最匹配的位置与差异值并返回
    pub(crate) fn find_known(&self, cols: &Signature, prediction: i32) -> (i32, f32) {
        let maximum = self.long.height() - cols.len() as i32;
        if maximum < 0 || cols.is_empty() {
            return (0, NO_MATCH);
        }
        // 1. 优先检验预测点，已满足阈值则直接返回
        let inside = prediction.clamp(0, maximum);
        let diff = self.known_diff(cols, inside, (0, 0)).0;
        if diff <= self.config.accept_diff {
            return (inside, diff);
        }
        // 2. 以步长 8 全图粗扫，选取若干差异最小且相互隔离的候选中心
        let mut candidates = Candidates {
            best: (inside, NO_MATCH),
            good: (inside, NO_MATCH),
            distance: i32::MAX,
        };
        let mut coarse = Vec::new();
        for pos in [prediction, self.anchor, 0, maximum]
            .into_iter()
            .chain((0..=maximum).step_by(8))
            .chain(std::iter::once(maximum))
        {
            let pos = pos.clamp(0, maximum);
            let diff = self.known_diff(cols, pos, (0, 0)).0;
            candidates.visit(pos, diff, inside, self.config.accept_diff);
            coarse.push((pos, diff));
        }
        coarse.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut around: Vec<i32> = Vec::new();
        for (pos, _) in coarse {
            if around.len() == REFINED {
                break;
            }
            if around.iter().all(|&a| (a - pos).abs() > 8) {
                around.push(pos);
            }
        }
        // 3. 在粗扫候选邻域内逐像素精搜，并对选中位置做局部谷底微调
        for at in around {
            for pos in (at - 8).max(0)..=(at + 8).min(maximum) {
                candidates.visit(
                    pos,
                    self.known_diff(cols, pos, (0, 0)).0,
                    inside,
                    self.config.accept_diff,
                );
            }
        }
        let chosen = if candidates.good.1 <= self.config.accept_diff {
            candidates.good
        } else {
            candidates.best
        };
        let mut bottom = chosen;
        for pos in (chosen.0 - 8).max(0)..=(chosen.0 + 8).min(maximum) {
            let diff = self.known_diff(cols, pos, (0, 0)).0;
            if diff < bottom.1 {
                bottom = (pos, diff);
            }
        }
        bottom
    }

    /// 【长图拼接】【全图候选列表】在整张长图中找出所有达标且相互分离的候选位置，按差异升序返回
    pub(crate) fn known_places(&self, cols: &Signature) -> Vec<(i32, f32)> {
        let maximum = self.long.height() - cols.len() as i32;
        if maximum < 0 || cols.is_empty() {
            return Vec::new();
        }
        let mut coarse: Vec<(i32, f32)> = (0..=maximum)
            .step_by(8)
            .chain(std::iter::once(maximum))
            .map(|pos| (pos, self.known_diff(cols, pos, (0, 0)).0))
            .collect();
        coarse.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut places: Vec<(i32, f32)> = Vec::new();
        let mut looked: Vec<i32> = Vec::new();
        for (pos, _) in coarse {
            if looked.len() == REFINED {
                break;
            }
            if looked.iter().any(|&at| (at - pos).abs() <= 8) {
                continue;
            }
            looked.push(pos);
            let mut bottom = (pos, NO_MATCH);
            for at in (pos - 8).max(0)..=(pos + 8).min(maximum) {
                let diff = self.known_diff(cols, at, (0, 0)).0;
                if diff < bottom.1 {
                    bottom = (at, diff);
                }
            }
            if bottom.1 <= self.config.accept_diff
                && places.iter().all(|&(at, _)| (at - bottom.0).abs() > 8)
            {
                places.push(bottom);
            }
        }
        places.sort_by(|a, b| a.1.total_cmp(&b.1));
        places
    }

    /// 【长图拼接】【边缘点评估】校验位置 pos 的可达性与重叠下限并更新当前最优边缘结果 best，无返回值
    fn visit_edge(&self, cols: &Signature, pos: i32, best: &mut (i32, f32)) {
        let height = cols.len() as i32;
        let (amount, edge) = overhang(pos, height, self.long.height());
        if amount <= 0 || !self.reachable(pos, height) {
            return;
        }
        let excluded = if edge == Edge::Start {
            (self.fixed.top(), 0)
        } else {
            (0, self.fixed.bottom())
        };
        let (diff, length) = self.known_diff(cols, pos, excluded);
        if length >= self.config.min_overlap && diff < best.1 {
            *best = (pos, diff);
        }
    }

    /// 【长图拼接】【边缘位置检索】围绕上下边界与预测点 prediction 粗细搜索新帧 cols 的最优延展位置并返回
    pub(crate) fn find_edge(&self, cols: &Signature, prediction: i32) -> (i32, f32) {
        let (full, height) = (self.long.height(), cols.len() as i32);
        if full <= 0 || height <= 0 {
            return (0, NO_MATCH);
        }
        let minimum = self.config.min_overlap - height;
        let maximum = full - self.config.min_overlap;
        if minimum > maximum {
            return (0, NO_MATCH);
        }
        let mut best = (prediction.clamp(minimum, maximum), NO_MATCH);
        for pos in [prediction, self.anchor, self.anchor + self.last_offset] {
            self.visit_edge(cols, pos.clamp(minimum, maximum), &mut best);
        }
        let ranges = [
            (minimum.max(full - height + 1), maximum),
            (minimum, maximum.min(-1)),
            (
                (prediction - 160).clamp(minimum, maximum),
                (prediction + 160).clamp(minimum, maximum),
            ),
        ];
        for (start, end) in ranges {
            if start > end {
                continue;
            }
            for pos in (start..=end).step_by(8).chain(std::iter::once(end)) {
                self.visit_edge(cols, pos, &mut best);
            }
        }
        if best.1 < NO_MATCH {
            for pos in minimum.max(best.0 - 8)..=maximum.min(best.0 + 8) {
                self.visit_edge(cols, pos, &mut best);
            }
        }
        best
    }
}
