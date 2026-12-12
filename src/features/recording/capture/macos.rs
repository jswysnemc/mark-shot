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
        audio: i32,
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
    fn ms_macos_record_audio(
        stream: *mut c_void,
        samples: *mut f32,
        capacity: usize,
        age: *mut i64,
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
    pixels: Vec<u8>,
    size: (u32, u32),
    ready: bool,
}

impl Capture {
    pub fn open(target: &Input, config: &Recording) -> Result<Self, String> {
        let audio = match (config.format.as_str(), config.audio.as_str()) {
            ("gif", _) | (_, "off") => 0,
            (_, "system") => 1,
            (_, "microphone") => 2,
            _ => return Err("Unsupported recording audio source".into()),
        };
        capture::authorize()?;
        let (mut width, mut height) = (0, 0);
        let mut error = [0; 512];
        let ptr = unsafe {
            ms_macos_record_open(
                target.display,
                config.frame_rate(),
                config.cursor,
                audio,
                config.keep_controls_visible || config.show_hidden_notice,
                &mut width,
                &mut height,
                error.as_mut_ptr(),
            )
        };
        let stream = Stream(NonNull::new(ptr).ok_or_else(|| message(&error))?);
        Ok(Self {
            stream: Rc::new(stream),
            pixels: vec![0; width as usize * height as usize * 4],
            size: (width, height),
            ready: false,
        })
    }

    pub fn audio(&self) -> Audio {
        Audio {
            stream: self.stream.clone(),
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

pub(in crate::features::recording) struct Audio {
    stream: Rc<Stream>,
    samples: Vec<f32>,
    last: Instant,
    received: bool,
}

impl Audio {
    pub fn pause(&mut self, paused: bool) -> Result<(), String> {
        if !paused {
            self.last = Instant::now();
        }
        let mut error = [0; 512];
        unsafe { ms_macos_record_check(self.stream.0.as_ptr(), error.as_mut_ptr()) }
            .then_some(())
            .ok_or_else(|| message(&error))
    }

    pub fn received(&self) -> bool {
        self.received
    }

    pub fn drain(&mut self, encoder: &mut Encoder, clock: &Clock) -> Result<(), String> {
        if clock.paused() {
            return Ok(());
        }
        for _ in 0..96 {
            let mut error = [0; 512];
            let mut age = 0;
            let frames = unsafe {
                ms_macos_record_audio(
                    self.stream.0.as_ptr(),
                    self.samples.as_mut_ptr(),
                    self.samples.len(),
                    &mut age,
                    error.as_mut_ptr(),
                )
            };
            if frames < 0 {
                return Err(message(&error));
            }
            if frames == 0 {
                break;
            }
            let now = Instant::now();
            let at = now
                .checked_sub(Duration::from_micros(age.max(0) as u64))
                .ok_or("Invalid audio timestamp")?;
            if submit(encoder, clock, at, &self.samples[..frames as usize * 2])? {
                self.received = true;
                self.last = now;
            }
        }
        if self.last.elapsed() > Duration::from_secs(3) {
            return Err("录音来源无响应 / Audio source stopped delivering samples".into());
        }
        Ok(())
    }
}
