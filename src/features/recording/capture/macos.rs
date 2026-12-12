mod mixer;

use super::{Frame, Source, Step, Target, choose};
use crate::{
    backend::macos::{capture, display},
    config::recording::Recording,
    features::recording::session::clock::{Clock, submit},
};
use shot_media::Encoder;
use std::{
    ffi::{CStr, c_char, c_void},
    ptr::NonNull,
    rc::Rc,
    time::{Duration, Instant},
};

unsafe extern "C" {
    fn ms_macos_record_open(
        display: u32,
        fps: u32,
        cursor: bool,
        system_audio: bool,
        microphone: bool,
        panel: bool,
        width: *mut u32,
        height: *mut u32,
        error: *mut c_char,
    ) -> *mut c_void;
    fn ms_macos_record_next(
        stream: *mut c_void,
        pixels: *mut u8,
        length: usize,
        timeout: f64,
        error: *mut c_char,
    ) -> i32;
    fn ms_macos_record_host_time() -> i64;
    fn ms_macos_record_audio(
        stream: *mut c_void,
        microphone: bool,
        samples: *mut f32,
        capacity: usize,
        pts: *mut i64,
        error: *mut c_char,
    ) -> i32;
    fn ms_macos_record_pause(stream: *mut c_void, paused: bool, error: *mut c_char) -> bool;
    fn ms_macos_record_check(stream: *mut c_void, error: *mut c_char) -> bool;
    fn ms_macos_record_close(stream: *mut c_void);
}

fn message(error: &[c_char; 512]) -> String {
    unsafe { CStr::from_ptr(error.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

pub(in crate::features::recording) struct Input {
    display: u32,
    pub crop: Option<[u32; 4]>,
}

impl Input {
    pub fn bind(target: &Target) -> Result<Self, String> {
        let display = if target.display.is_empty() {
            0
        } else {
            let outputs = display::outputs().map_err(|e| e.to_string())?;
            choose(&outputs, target)?.info.id
        };
        Ok(Self {
            display,
            crop: target.crop,
        })
    }
}

struct Stream(NonNull<c_void>);

impl Drop for Stream {
    fn drop(&mut self) {
        unsafe { ms_macos_record_close(self.0.as_ptr()) };
    }
}

pub(in crate::features::recording) struct Capture {
    stream: Rc<Stream>,
    sources: [bool; 2],
    pixels: Vec<u8>,
    size: (u32, u32),
    ready: bool,
}

fn audio_sources(config: &Recording) -> Result<[bool; 2], String> {
    match (config.format.as_str(), config.audio.as_str()) {
        ("gif", _) | (_, "off") => Ok([false, false]),
        (_, "system") => Ok([true, false]),
        (_, "microphone") => Ok([false, true]),
        (_, "mixed") => Ok([true, true]),
        _ => Err("Unsupported recording audio source".into()),
    }
}

impl Capture {
    pub fn open(target: &Input, config: &Recording) -> Result<Self, String> {
        let sources = audio_sources(config)?;
        capture::authorize()?;
        let (mut width, mut height) = (0, 0);
        let mut error = [0; 512];
        let ptr = unsafe {
            ms_macos_record_open(
                target.display,
                config.frame_rate(),
                config.cursor,
                sources[0],
                sources[1],
                config.keep_controls_visible || config.show_hidden_notice,
                &mut width,
                &mut height,
                error.as_mut_ptr(),
            )
        };
        let stream = Stream(NonNull::new(ptr).ok_or_else(|| message(&error))?);
        Ok(Self {
            stream: Rc::new(stream),
            sources,
            pixels: vec![0; width as usize * height as usize * 4],
            size: (width, height),
            ready: false,
        })
    }

    pub fn audio(&self) -> Audio {
        Audio {
            stream: self.stream.clone(),
            sources: self.sources,
            mixer: (self.sources == [true, true]).then(mixer::Mixer::default),
            host: HostTime::now(),
            samples: vec![0.0; 96000],
            last: Instant::now(),
            received: false,
        }
    }

    pub fn check(&self) -> Result<(), String> {
        let mut error = [0; 512];
        unsafe { ms_macos_record_check(self.stream.0.as_ptr(), error.as_mut_ptr()) }
            .then_some(())
            .ok_or_else(|| message(&error))
    }
}

impl Source for Capture {
    fn next(&mut self, timeout: Duration) -> Result<Step, String> {
        let mut error = [0; 512];
        match unsafe {
            ms_macos_record_next(
                self.stream.0.as_ptr(),
                self.pixels.as_mut_ptr(),
                self.pixels.len(),
                timeout.as_secs_f64(),
                error.as_mut_ptr(),
            )
        } {
            1 => {
                self.ready = true;
                Ok(Step::Frame)
            }
            0 => Ok(Step::Wait),
            _ => Err(message(&error)),
        }
    }

    fn frame(&self) -> Option<Frame<'_>> {
        self.ready.then_some(Frame {
            pixels: &self.pixels,
            stride: self.size.0 as usize * 4,
            size: self.size,
        })
    }

    fn pause(&mut self, paused: bool) -> Result<(), String> {
        let mut error = [0; 512];
        if !unsafe { ms_macos_record_pause(self.stream.0.as_ptr(), paused, error.as_mut_ptr()) } {
            return Err(message(&error));
        }
        if !paused {
            self.ready = false;
        }
        Ok(())
    }

    fn name(&self) -> &'static str {
        "ScreenCaptureKit"
    }
}

struct HostTime {
    nanos: i64,
    instant: Instant,
}

impl HostTime {
    fn now() -> Self {
        let before = Instant::now();
        let nanos = unsafe { ms_macos_record_host_time() };
        Self {
            nanos,
            instant: before + before.elapsed() / 2,
        }
    }

    fn at(&self, pts: i64) -> Result<Instant, String> {
        let delta = Duration::from_nanos(self.nanos.abs_diff(pts));
        if pts >= self.nanos {
            self.instant.checked_add(delta)
        } else {
            self.instant.checked_sub(delta)
        }
        .ok_or_else(|| "Invalid audio timestamp".into())
    }
}

pub(in crate::features::recording) struct Audio {
    stream: Rc<Stream>,
    sources: [bool; 2],
    mixer: Option<mixer::Mixer>,
    host: HostTime,
    samples: Vec<f32>,
    last: Instant,
    received: bool,
}

impl Audio {
    pub fn pause(&mut self, paused: bool) -> Result<(), String> {
        if !paused {
            self.host = HostTime::now();
            self.last = Instant::now();
        }
        let mut error = [0; 512];
        unsafe { ms_macos_record_check(self.stream.0.as_ptr(), error.as_mut_ptr()) }
            .then_some(())
            .ok_or_else(|| message(&error))
    }

    pub fn check_received(&self) -> Result<(), String> {
        if let Some(mixer) = &self.mixer {
            return mixer.check_received();
        }
        if !self.received {
            return Err("录音来源没有提供样本 / Audio source provided no samples".into());
        }
        Ok(())
    }

    pub fn drain(&mut self, encoder: &mut Encoder, clock: &Clock) -> Result<(), String> {
        if self.sources[0] {
            self.read(encoder, clock, false)?;
        }
        if self.sources[1] {
            self.read(encoder, clock, true)?;
        }
        if let Some(mixer) = &mut self.mixer {
            return mixer.drain(clock, Instant::now(), |samples, pts| {
                encoder.audio(samples, pts)
            });
        }
        if !clock.paused() && self.last.elapsed() > Duration::from_secs(3) {
            return Err("录音来源无响应 / Audio source stopped delivering samples".into());
        }
        Ok(())
    }

    fn read(
        &mut self,
        encoder: &mut Encoder,
        clock: &Clock,
        microphone: bool,
    ) -> Result<(), String> {
        for _ in 0..96 {
            let mut error = [0; 512];
            let mut pts = 0;
            let frames = unsafe {
                ms_macos_record_audio(
                    self.stream.0.as_ptr(),
                    microphone,
                    self.samples.as_mut_ptr(),
                    self.samples.len(),
                    &mut pts,
                    error.as_mut_ptr(),
                )
            };
            if frames < 0 {
                return Err(message(&error));
            }
            if frames == 0 {
                break;
            }
            let at = self.host.at(pts)?;
            let samples = &self.samples[..frames as usize * 2];
            if let Some(mixer) = &mut self.mixer {
                mixer.push(clock, at, microphone, samples)?;
            } else if submit(encoder, clock, at, samples)? {
                self.received = true;
                self.last = Instant::now();
            }
        }
        Ok(())
    }
}

#[test]
fn mixed_audio_opens_both_sources_only_for_video() {
    for (audio, sources) in [
        ("off", [false, false]),
        ("system", [true, false]),
        ("microphone", [false, true]),
        ("mixed", [true, true]),
    ] {
        let mut config = Recording {
            audio: audio.into(),
            ..Default::default()
        };
        assert_eq!(audio_sources(&config).unwrap(), sources);
        config.format = "gif".into();
        assert_eq!(audio_sources(&config).unwrap(), [false, false]);
    }
}
