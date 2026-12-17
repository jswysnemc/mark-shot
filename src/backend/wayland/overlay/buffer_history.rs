//! 【截图覆盖层】【缓冲差异】累计备用帧尚未获得的损坏，空闲回收后必须完整恢复

use crate::types::DamageRect;
use std::time::{Duration, Instant};

/// 累计的备用帧缺失矩形上限；超过后退化为完整复制，避免列表无限增长
const MAX_MISSING_RECTS: usize = 32;

#[derive(Default)]
pub(crate) struct History {
    /// `None` 表示备用帧缺少完整画面，下一次交换必须整帧复制
    pub(crate) missing: Option<Vec<DamageRect>>,
    deadline: Option<Instant>,
}

impl History {
    /// 【截图覆盖层】【变化登记】按 damage、full、swapped 和 now 更新备用帧缺少的区域，无返回值；交换后旧当前帧仅缺少本次变化
    pub(crate) fn changed(
        &mut self,
        damage: Option<&[DamageRect]>,
        full: bool,
        swapped: bool,
        now: Instant,
    ) {
        self.missing = if full {
            None
        } else if swapped {
            Some(damage.unwrap_or_default().to_vec())
        } else {
            match self.missing.take() {
                None => None,
                Some(mut missing) => {
                    if let Some(damage) = damage {
                        missing.extend_from_slice(damage);
                        if missing.len() > MAX_MISSING_RECTS {
                            None
                        } else {
                            Some(missing)
                        }
                    } else {
                        Some(missing)
                    }
                }
            }
        };
        self.deadline = Some(now + Duration::from_millis(250));
    }

    /// 【截图覆盖层】【空闲期限】按 now 返回等待备用帧回收的剩余时间，没有待处理期限返回空值
    pub(crate) fn timeout(&self, now: Instant) -> Option<Duration> {
        self.deadline
            .map(|deadline| deadline.saturating_duration_since(now))
    }

    /// 【截图覆盖层】【回收判定】按 now 判断是否到期，无返回副作用，不把帧回调视为缓冲释放
    pub(crate) fn due(&self, now: Instant) -> bool {
        self.deadline.is_some_and(|deadline| now >= deadline)
    }

    /// 【截图覆盖层】【回收结束】按 reclaimed 记录回收结果，返回值为空；失败不重复唤醒，成功后丢弃旧差异范围
    pub(crate) fn reclaimed(&mut self, reclaimed: bool) {
        self.deadline = None;
        if reclaimed {
            self.missing = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【缓冲差异测试】【连续变化】无参数，验证交换后只复制一次变化、原地更新累计范围及完整帧失效
    #[test]
    fn changes_accumulate_until_swapping_and_full_frames_invalidate_the_whole_spare() {
        let now = Instant::now();
        let first = [(10, 20, 30, 40)];
        let second = [(50, 5, 10, 20)];
        let third = [(90, 80, 3, 5)];
        let mut history = History::default();
        history.changed(Some(&first), false, false, now);
        assert_eq!(history.missing, None);
        history.changed(Some(&first), false, true, now);
        assert_eq!(history.missing, Some(Vec::from(first)));
        history.changed(Some(&second), false, false, now);
        assert_eq!(history.missing, Some([first[0], second[0]].to_vec()));
        history.changed(Some(&third), false, true, now);
        assert_eq!(history.missing, Some(Vec::from(third)));
        history.changed(None, true, false, now);
        assert_eq!(history.missing, None);
    }

    /// 【缓冲差异测试】【回收续期】无参数，验证连续输入延后回收，失败停止重复唤醒，成功使备用帧完整失效
    #[test]
    fn reclaiming_invalidates_pixels_and_waits_until_input_is_idle() {
        let now = Instant::now();
        let first = [(10, 20, 30, 40)];
        let mut history = History::default();
        history.changed(Some(&first), false, true, now);
        assert!(!history.due(now + Duration::from_millis(249)));
        history.changed(None, false, false, now + Duration::from_millis(200));
        assert!(!history.due(now + Duration::from_millis(300)));
        assert!(history.due(now + Duration::from_millis(450)));
        history.reclaimed(false);
        assert!(history.timeout(now).is_none());
        assert!(history.missing.is_some());
        history.reclaimed(true);
        assert_eq!(history.missing, None);
    }
}
