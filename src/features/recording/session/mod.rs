//! 【录制会话】【进程内调度】采集与编码在单个工作线程串行消费，音频使用有界队列

#[cfg(target_os = "linux")]
mod audio;
pub(super) mod clock;
#[cfg(test)]
mod tests;
use super::{
    Command,
    backend::{Input, Shared, publish},
    capture,
};
use crate::config::recording::Recording;
#[cfg(target_os = "linux")]
use audio::Audio;
#[cfg(target_os = "macos")]
use capture::{Source, macos::Audio};
use clock::Clock;
use shot_media::{Encoder, Media, Settings};
use std::{
    path::Path,
    sync::mpsc::{Receiver, RecvTimeoutError},
    time::{Duration, Instant},
};

/// 【录制会话】【运行入口】按 config、target、path 录制，commands 控制暂停停止，status 交付状态和实际路径
pub(super) fn run(
    config: &Recording,
    target: &Input,
    path: &Path,
    commands: &Receiver<Command>,
    status: &Shared,
) -> Result<(), String> {
    let media = Media::load()?;
    #[cfg(target_os = "macos")]
    let mut source = capture::macos::Capture::open(target, config)?;
    #[cfg(target_os = "linux")]
    let mut source = capture::open(
        target,
        config.cursor,
        commands,
        &media,
        config.encoder != "software",
    )?;
    let mut encoder: Option<Encoder> = None;
    let mut audio = None;
    let mut clock = None;
    let mut detail = String::new();
    let mut next = Instant::now();
    let interval = Duration::from_secs_f64(1.0 / f64::from(config.frame_rate()));
    let mut frames = 0u64;
    let mut last_pts = -1;
    let mut dimensions = None;
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    let mut outline = None;
    let mut paused = false;
    let mut software_retry = false;
    let mut pending = false;
    let mut last_frame = next;
    loop {
        let wait = if paused {
            Duration::from_millis(50)
        } else if !pending && source.asynchronous() {
            Duration::ZERO
        } else {
            next.saturating_duration_since(Instant::now())
                .min(Duration::from_millis(10))
        };
        match commands.recv_timeout(wait) {
            Ok(Command::Stop) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(Command::Pause) if !paused => {
                paused = true;
                if let Some(clock) = &mut clock {
                    Clock::pause(clock, Instant::now());
                }
                source.pause(true)?;
                pending = false;
                if let Some(audio) = &mut audio {
                    Audio::pause(audio, true)?;
                }
            }
            Ok(Command::Resume) if paused => {
                paused = false;
                source.pause(false)?;
                if let Some(audio) = &mut audio {
                    Audio::pause(audio, false)?;
                }
                next = Instant::now();
                last_frame = next;
                if let Some(clock) = &mut clock {
                    Clock::resume(clock, next);
                }
            }
            _ => {}
        }
        if let (Some(audio), Some(encoder), Some(clock)) = (&mut audio, &mut encoder, &clock) {
            audio.drain(encoder, clock)?;
        }
        if paused {
            #[cfg(target_os = "macos")]
            source.check()?;
            let pts = clock
                .as_ref()
                .and_then(|clock| clock.pts(Instant::now()))
                .unwrap_or(0);
            publish(status, "paused", &detail, (pts / 1000) as u64);
            continue;
        }
        if Instant::now() < next && !source.asynchronous() {
            continue;
        }
        if !pending {
            match source.next(Duration::from_millis(10))? {
                capture::Step::Frame => pending = true,
                capture::Step::Wait => {}
                #[cfg(target_os = "linux")]
                capture::Step::Ended => break,
            }
        }
        let now = Instant::now();
        if now < next {
            continue;
        }
        let updated = pending;
        if let Some(clock) = &clock {
            let pts = clock.pts(now).unwrap_or(0);
            publish(status, "recording", &detail, (pts / 1000) as u64);
            if !updated && pts - last_pts < 1_000_000 {
                next = now + interval;
                continue;
            }
        }
        let Some(frame) = source.frame() else {
            if now.duration_since(last_frame) > Duration::from_secs(15) {
                return Err("录制来源未提供视频帧 / No recording frames".into());
            }
            continue;
        };
        last_frame = now;
        if dimensions.is_some_and(|size| size != frame.size) {
            return Err("录制尺寸已变化 / Recording dimensions changed".into());
        }
        dimensions = Some(frame.size);
        let crop = crop(target.crop, frame.size)?;
        if encoder.is_none() {
            let settings = Settings {
                device: frame.device().map(ToOwned::to_owned),
                width: crop[2],
                height: crop[3],
                fps: config.frame_rate(),
                quality: match config.quality.as_str() {
                    "high" => 2,
                    "efficient" => 0,
                    _ => 1,
                },
                mode: if software_retry {
                    2
                } else if frame.device().is_some() {
                    1
                } else {
                    match config.encoder.as_str() {
                        "hardware" => 1,
                        "software" => 2,
                        _ => 0,
                    }
                },
                audio: config.audio != "off" && config.format != "gif",
            };
            let opened = match Encoder::open(&media, path, &settings) {
                Ok(opened) => opened,
                Err(error) if frame.device().is_some() => {
                    if !source.prefer_cpu() {
                        return Err(error);
                    }
                    log::error!(
                        "【录制会话】【显存回退】显存编码器初始化失败，改用 CPU 帧路径: {error}"
                    );
                    pending = false;
                    continue;
                }
                Err(error) => {
                    log::error!("【录制会话】【编码初始化】打开编码器失败: {error}");
                    return Err(error);
                }
            };
            detail = format!("{} · {} · in-process", source.name(), opened.name());
            if settings.audio {
                #[cfg(target_os = "macos")]
                let input = source.audio();
                #[cfg(target_os = "linux")]
                let input = Audio::new(&media, config.audio == "microphone", config.frame_rate())?;
                audio = Some(input);
            }
            encoder = Some(opened);
            clock = Some(Clock::new(Instant::now()));
        }
        let now = Instant::now();
        let pts = clock.as_ref().unwrap().pts(now).unwrap_or(0);
        if pts <= last_pts {
            continue;
        }
        if let Err(error) = write_frame(encoder.as_mut().unwrap(), &frame, crop, pts) {
            if frames == 0 {
                // 1. 【录制会话】【显存首帧回退】DMA-BUF 导入失败时先切到 CPU 帧加硬件上传，保留硬件编码能力
                if frame.device().is_some() && source.prefer_cpu() {
                    log::error!(
                        "【录制会话】【显存导入失败】DMA-BUF 首帧编码失败，回退到 CPU 帧采集: {error}"
                    );
                    drop(encoder.take());
                    audio = None;
                    clock = None;
                    pending = false;
                    continue;
                }
                // 2. 【录制会话】【软件首帧回退】仅 auto 模式在硬件上传首帧也失败时切换到软件编码，hardware 模式显式报错
                if !software_retry && config.encoder == "auto" {
                    log::error!(
                        "【录制会话】【首帧回退】硬件路径首帧编码失败，回退到软件编码: {error}"
                    );
                    drop(encoder.take());
                    audio = None;
                    clock = None;
                    software_retry = true;
                    pending = false;
                    continue;
                }
            }
            log::error!("【录制会话】【帧编码失败】{error}");
            return Err(error);
        }
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        // 3. 【录制边框】【首帧确认】使用编码成功的实际物理尺寸，暂停期间保留边线
        if frames == 0 {
            outline = crate::backend::recording_frame::Frame::start(
                &target.display,
                target.crop,
                frame.size,
            );
        }
        frames += 1;
        pending = false;
        last_pts = pts;
        next = (next + interval).max(now);
        publish(status, "recording", &detail, (pts / 1000) as u64);
    }
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    drop(outline);
    if let Some(clock) = &mut clock {
        clock.pause(Instant::now());
    }
    if let (Some(frame), Some(encoder), Some(clock)) = (source.frame(), &mut encoder, &clock) {
        let pts = clock.pts(Instant::now()).unwrap_or(last_pts);
        if pts > last_pts {
            let crop = crop(target.crop, frame.size)?;
            write_frame(encoder, &frame, crop, pts)?;
            last_pts = pts;
        }
    }
    source.pause(true)?;
    if let (Some(audio), Some(encoder), Some(clock)) = (&mut audio, &mut encoder, &clock) {
        audio.pause(true)?;
        audio.drain(encoder, clock)?;
        #[cfg(target_os = "macos")]
        audio.check_received()?;
        #[cfg(target_os = "linux")]
        if !audio.received() {
            return Err("录音来源没有提供样本 / Audio source provided no samples".into());
        }
    }
    drop(audio);
    drop(source);
    publish(status, "saving", &detail, (last_pts.max(0) / 1000) as u64);
    if let Some(mut encoder) = encoder {
        encoder.finish()?;
    }
    if frames == 0 {
        return Err("录制没有视频帧 / No video frames recorded".into());
    }
    Ok(())
}

/// 【录制会话】【帧交付】按 frame、crop 和 pts 同步提交 CPU 或显存内容，返回前解除采集缓冲借用
fn write_frame(
    encoder: &mut Encoder,
    frame: &capture::Frame<'_>,
    crop: [u32; 4],
    pts: i64,
) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    if let Some(surface) = frame.gpu {
        return encoder.dmabuf(surface, (crop[0], crop[1]), pts);
    }
    let offset = (crop[1] as usize)
        .checked_mul(frame.stride)
        .and_then(|offset| offset.checked_add(crop[0] as usize * 4))
        .ok_or("Recording frame offset overflow")?;
    let pixels = frame
        .pixels
        .get(offset..)
        .ok_or("Recording crop exceeds frame storage")?;
    encoder.video(pixels, frame.stride, pts)
}

/// 【录制会话】【裁剪验证】按 requested 和 size 返回合法偶数物理区域，拒绝越界与空区域
fn crop(requested: Option<[u32; 4]>, size: (u32, u32)) -> Result<[u32; 4], String> {
    let [x, y, width, height] = requested.unwrap_or([0, 0, size.0 & !1, size.1 & !1]);
    if width < 2
        || height < 2
        || width % 2 != 0
        || height % 2 != 0
        || x.checked_add(width).is_none_or(|end| end > size.0)
        || y.checked_add(height).is_none_or(|end| end > size.1)
    {
        return Err("录制区域无效 / Invalid recording crop".into());
    }
    Ok([x, y, width, height])
}
