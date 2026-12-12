//! 【录制流】【音频时钟】按设备时钟对齐音视频，设备重复报告同一时间时按实际样本数推进

use std::time::{Duration, Instant};

const RATE: i128 = 48_000;

#[derive(Default)]
pub(super) struct AudioClock {
    last_report: Option<i64>,
    next_sample: Option<Instant>,
}

impl AudioClock {
    /// 【录制流】【暂停边界】无参数，清除样本连续性，保留设备报告以识别恢复后仍停滞的时钟
    pub(super) fn reset(&mut self) {
        self.next_sample = None;
    }

    /// 【录制流】【设备时间】由 stream 的设备报告与当前块帧数 frames 返回首个样本的单调时刻或时钟错误
    pub(super) fn timestamp(
        &mut self,
        stream: &pipewire::stream::Stream,
        frames: usize,
    ) -> Result<Instant, String> {
        // 1. 【录制流】【时间读取】读取当前时钟与音频队列，扣除设备延迟和块内样本时长
        let mut report = std::mem::MaybeUninit::<pipewire::sys::pw_time>::zeroed();
        let result = unsafe {
            pipewire::sys::pw_stream_get_time_n(
                stream.as_raw_ptr(),
                report.as_mut_ptr(),
                std::mem::size_of::<pipewire::sys::pw_time>(),
            )
        };
        if result < 0 {
            return Err("PipeWire audio clock unavailable".into());
        }
        let report = unsafe { report.assume_init() };
        if report.rate.denom == 0 || report.now <= 0 {
            return Err("Invalid PipeWire audio clock".into());
        }
        let now = Instant::now();
        let monotonic = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
        let elapsed = (i128::from(monotonic.tv_sec) * 1_000_000_000
            + i128::from(monotonic.tv_nsec)
            - i128::from(report.now))
        .max(0);
        let graph = i128::from(report.delay.max(0)) * i128::from(report.rate.num) * 1_000_000_000
            / i128::from(report.rate.denom);
        let queued = (i128::from(report.queued) + i128::from(report.buffered) + frames as i128)
            * 1_000_000_000
            / RATE;

        self.align(now, report.now, elapsed, graph + queued, frames)
    }

    /// 【录制流】【时间对齐】用单调时刻 now、设备报告 report、报告年龄 elapsed 和管线延迟 latency 定位 frames 帧的起点
    fn align(
        &mut self,
        now: Instant,
        report: i64,
        elapsed: i128,
        latency: i128,
        frames: usize,
    ) -> Result<Instant, String> {
        // 1. 【录制流】【停滞识别】重复报告的年龄随时间累加，继续扣除会把每个音频块写到同一位置
        let stalled = self.last_report == Some(report);
        let delay = u64::try_from(latency + if stalled { 0 } else { elapsed })
            .map_err(|_| "PipeWire audio clock overflow")?;
        if delay > 10_000_000_000 {
            return Err("PipeWire audio delay exceeds budget".into());
        }
        let measured = now
            .checked_sub(Duration::from_nanos(delay))
            .ok_or("PipeWire audio timestamp underflow")?;
        // 2. 【录制流】【样本连续性】停滞期间用上个块的终点消除回调抖动，超过半秒缓冲预算则重新对齐
        let start = self
            .next_sample
            .filter(|next| {
                stalled
                    && (*next).max(measured).duration_since((*next).min(measured))
                        <= Duration::from_millis(500)
            })
            .unwrap_or(measured);
        self.last_report = Some(report);
        self.next_sample = start.checked_add(Duration::from_nanos(
            (frames as i128 * 1_000_000_000 / RATE) as u64,
        ));
        Ok(start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【录制流测试】【时钟停滞】同一设备时间持续超过十秒，音频按样本数推进，设备恢复后沿用真实时间
    #[test]
    fn repeated_reports_advance_by_sample_count_until_device_recovers() {
        let mut clock = AudioClock::default();
        let epoch = Instant::now();
        for block in 0..1200 {
            let expected = epoch + Duration::from_millis(block * 10);
            let now = expected + Duration::from_millis(10 + block % 2);
            let actual = clock
                .align(now, 1, i128::from(block) * 10_000_000, 10_000_000, 480)
                .unwrap();
            assert_eq!(actual, expected);
        }
        let now = epoch + Duration::from_secs(12);
        assert_eq!(
            clock.align(now, 2, 1_000_000, 10_000_000, 480).unwrap(),
            now - Duration::from_millis(11)
        );
    }

    /// 【录制流测试】【暂停恢复】短暂停顿后新音频从恢复点开始，不再接续暂停前的时间
    #[test]
    fn resume_discards_continuity_but_recognizes_a_frozen_device() {
        let mut clock = AudioClock::default();
        let now = Instant::now();
        clock.align(now, 1, 0, 10_000_000, 480).unwrap();
        clock.reset();
        let resume = now + Duration::from_millis(250);
        assert_eq!(
            clock
                .align(resume, 1, 250_000_000, 10_000_000, 480)
                .unwrap(),
            resume - Duration::from_millis(10)
        );
    }
}
