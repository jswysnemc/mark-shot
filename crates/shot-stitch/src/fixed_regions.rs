//! 【长图拼接】【固定区域】检测并平滑确认页面顶部与底部的静止固定栏高度

use crate::profile::{ROW_MAX_DIFF, row_diff, side_ignore};
use shot_image::Image;

#[derive(Clone, Copy, Debug, Default)]
pub struct Observation {
    pub header: i32,
    pub footer: i32,
    pub valid: bool,
}

#[derive(Clone, Default)]
struct Band {
    committed: i32,
    pending: Option<i32>,
    sampled: bool,
}

impl Band {
    /// 【长图拼接】【平滑更新】按新观测值 candidate 以两帧确认策略更新已提交高度，无返回值
    fn update(&mut self, candidate: i32) {
        if !self.sampled || candidate == self.committed {
            self.committed = candidate;
            self.sampled = true;
            self.pending = None;
            return;
        }
        let grows = candidate > self.committed;
        match self.pending {
            Some(pending) if (pending > self.committed) == grows => {
                self.committed = if grows {
                    pending.min(candidate)
                } else {
                    pending.max(candidate)
                };
                self.pending = None;
            }
            _ => self.pending = Some(candidate),
        }
    }
}

#[derive(Clone, Default)]
pub struct FixedRegions {
    header: Band,
    footer: Band,
}

impl FixedRegions {
    /// 【长图拼接】【状态重置】清空已检测的顶栏与底栏观测记录，无返回值
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// 【长图拼接】【顶栏高度】返回已确认的顶部固定区域像素行数
    pub fn top(&self) -> i32 {
        self.header.committed
    }

    /// 【长图拼接】【采样状态】返回顶栏与底栏是否均已完成至少一次有效观测
    pub fn known(&self) -> bool {
        self.header.sampled && self.footer.sampled
    }

    /// 【长图拼接】【底栏高度】返回已确认的底部固定区域像素行数
    pub fn bottom(&self) -> i32 {
        self.footer.committed
    }

    /// 【长图拼接】【固定栏观测】在偏移量足够大时对比 previous 与 current，更新状态并返回本次观测结果
    pub fn observe(&mut self, previous: &Image, current: &Image, offset: i32) -> Observation {
        if offset.unsigned_abs() < 12
            || previous.width() != current.width()
            || previous.height() != current.height()
        {
            return Observation::default();
        }
        let header = scan(previous, current, false);
        let footer = scan(previous, current, true);
        self.header.update(header);
        self.footer.update(footer);
        Observation {
            header,
            footer,
            valid: true,
        }
    }
}

/// 【长图拼接】【即时栏扫描】不更新持久状态，直接返回 previous 与 current 顶部与底部的静止行数
pub(crate) fn bars(previous: &Image, current: &Image) -> (i32, i32) {
    if previous.width() != current.width() || previous.height() != current.height() {
        return (0, 0);
    }
    (
        scan(previous, current, false),
        scan(previous, current, true),
    )
}

/// 【长图拼接】【边缘逐行扫描】沿顶部或底部（由 bottom 控制）统计 previous 与 current 连续不变的行数并返回
fn scan(previous: &Image, current: &Image, bottom: bool) -> i32 {
    let side = side_ignore(current.width());
    let width = current.width() - side * 2;
    let mut count = 0;
    while count < current.height() / 3 {
        let y = if bottom {
            current.height() - 1 - count
        } else {
            count
        };
        if row_diff(previous.row(y), current.row(y), side, width) > ROW_MAX_DIFF {
            break;
        }
        count += 1;
    }
    count
}
