use crate::features::recording::session::clock::Clock;
use std::{collections::VecDeque, time::Instant};

const RATE: u64 = 48_000;
const HOLD_BACK: u64 = RATE / 8;
const TIMEOUT: u64 = RATE * 3;
const MAX_BUFFER: u64 = TIMEOUT + RATE;

fn frame(micros: i64) -> u64 {
    (micros as u64 * 48 + 500) / 1000
}

#[derive(Default)]
pub(super) struct Mixer {
    cursor: u64,
    pending: VecDeque<[[f32; 2]; 2]>,
    through: [u64; 2],
    output: Vec<f32>,
}

impl Mixer {
    pub(super) fn check_received(&self) -> Result<(), String> {
        match self.through {
            [0, 0] => Err("录音来源没有提供样本 / Audio source provided no samples".into()),
            [0, _] => Err("系统声音没有提供样本 / System audio provided no samples".into()),
            [_, 0] => Err("麦克风没有提供样本 / Microphone provided no samples".into()),
            _ => Ok(()),
        }
    }

    pub(super) fn push(
        &mut self,
        clock: &Clock,
        at: Instant,
        microphone: bool,
        samples: &[f32],
    ) -> Result<(), String> {
        let Some((pts, samples)) = clock.audio(at, samples) else {
            return Ok(());
        };
        let start = frame(pts);
        let (samples, _) = samples.as_chunks::<2>();
        let end = start + samples.len() as u64;
        if end <= self.cursor {
            return Ok(());
        }
        if end - self.cursor > MAX_BUFFER {
            return Err("混音缓冲区溢出 / Recording audio mix buffer overflow".into());
        }
        let required = (end - self.cursor) as usize;
        if self.pending.len() < required {
            self.pending.resize(required, [[0.0; 2]; 2]);
        }
        let source = usize::from(microphone);
        let skip = self.cursor.saturating_sub(start) as usize;
        let offset = start.saturating_sub(self.cursor) as usize;
        for (slot, &stereo) in self
            .pending
            .range_mut(offset..required)
            .zip(&samples[skip..])
        {
            slot[source] = stereo;
        }
        self.through[source] = self.through[source].max(end);
        Ok(())
    }

    pub(super) fn drain(
        &mut self,
        clock: &Clock,
        now: Instant,
        mut output: impl FnMut(&[f32], i64) -> Result<(), String>,
    ) -> Result<(), String> {
        let now = frame(clock.pts(now).unwrap_or_default());
        let until = if clock.paused() {
            now
        } else {
            if now > self.through[0] + TIMEOUT {
                return Err("系统声音无响应 / System audio stopped delivering samples".into());
            }
            if now > self.through[1] + TIMEOUT {
                return Err("麦克风无响应 / Microphone stopped delivering samples".into());
            }
            now.saturating_sub(HOLD_BACK)
        };
        while self.cursor < until && !self.pending.is_empty() {
            let count = (until - self.cursor)
                .min(RATE)
                .min(self.pending.len() as u64);
            self.output.clear();
            for [system, mic] in self.pending.drain(..count as usize) {
                for channel in 0..2 {
                    let sample = (system[channel] + mic[channel]) * 0.5;
                    self.output.push(sample.clamp(-1.0, 1.0));
                }
            }
            output(&self.output, (self.cursor * 1_000_000 / RATE) as i64)?;
            self.cursor += count;
        }
        if clock.paused() {
            self.pending.clear();
            self.cursor = now;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn collect(mixer: &mut Mixer, clock: &Clock, now: Instant) -> Vec<(i64, Vec<f32>)> {
        let mut chunks = Vec::new();
        mixer
            .drain(clock, now, |samples, pts| {
                chunks.push((pts, samples.to_vec()));
                Ok(())
            })
            .unwrap();
        chunks
    }

    #[test]
    fn mixes_by_timestamp_across_packet_boundaries_and_limits_peaks() {
        let start = Instant::now();
        let at = |frame| start + Duration::from_nanos(frame * 1_000_000_000u64 / 48000);
        let clock = Clock::new(start);
        let mut mixer = Mixer::default();
        mixer
            .push(&clock, at(1), true, &[0.5, 0.0, 1.5, -1.5])
            .unwrap();
        assert!(collect(&mut mixer, &clock, at(3)).is_empty());
        mixer
            .push(&clock, start, false, &[0.5, 0.25, 0.25, -0.5])
            .unwrap();
        mixer
            .push(&clock, at(2), false, &[1.0, -1.0, 0.0, 0.5])
            .unwrap();
        mixer.push(&clock, at(3), true, &[-0.5, 0.5]).unwrap();
        let later = start + Duration::from_millis(300);
        assert_eq!(
            collect(&mut mixer, &clock, later),
            [(0, vec![0.25, 0.125, 0.375, -0.25, 1.0, -1.0, -0.25, 0.5])]
        );
        mixer.push(&clock, start, true, &[1.0; 8]).unwrap();
        assert!(collect(&mut mixer, &clock, later).is_empty());
    }

    #[test]
    fn pause_and_stop_flush_exactly_once_without_replaying_old_audio() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut clock = Clock::new(start);
        let mut mixer = Mixer::default();
        mixer.push(&clock, start, false, &[1.0; 192]).unwrap();
        clock.pause(at(1));
        mixer.push(&clock, start, true, &[0.5; 192]).unwrap();
        assert_eq!(collect(&mut mixer, &clock, at(10)), [(0, vec![0.75; 96])]);
        assert!(collect(&mut mixer, &clock, at(5000)).is_empty());
        clock.resume(at(5100));
        mixer.push(&clock, at(5098), false, &[1.0; 192]).unwrap();
        mixer.push(&clock, at(5099), true, &[0.5; 288]).unwrap();
        clock.pause(at(5101));
        assert_eq!(
            collect(&mut mixer, &clock, at(5102)),
            [(1000, vec![0.25; 96])]
        );
    }

    #[test]
    fn silence_counts_as_samples_but_stalled_inputs_are_reported_separately() {
        let start = Instant::now();
        let clock = Clock::new(start);
        for (missing, name) in [(true, "Microphone"), (false, "System audio")] {
            let mut mixer = Mixer::default();
            for second in 0..=3 {
                let at = start + Duration::from_secs(second);
                mixer.push(&clock, at, !missing, &[0.0; 96]).unwrap();
                collect(&mut mixer, &clock, at);
            }
            assert!(mixer.check_received().unwrap_err().contains(name));
            let later = start + Duration::from_millis(3100);
            let error = mixer.drain(&clock, later, |_, _| Ok(())).unwrap_err();
            assert!(error.contains(name), "{error}");
        }
    }

    #[test]
    fn missing_packets_leave_a_gap_without_moving_later_audio() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let clock = Clock::new(start);
        let mut mixer = Mixer::default();
        mixer.push(&clock, at(0), false, &[0.5; 96]).unwrap();
        mixer.push(&clock, at(2), false, &[-0.5; 96]).unwrap();
        mixer.push(&clock, at(0), true, &[0.25; 288]).unwrap();
        let expected = [[0.375; 96], [0.125; 96], [-0.125; 96]].concat();
        assert_eq!(collect(&mut mixer, &clock, at(300)), [(0, expected)]);
        mixer.check_received().unwrap();
        assert!(mixer.push(&clock, at(60_000), true, &[0.0; 96]).is_err());
    }
}
