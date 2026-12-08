// Scrolling capture session: manages capture intervals, stitcher state, preview, and results.

use log::info;
use shot_image::Image;
use shot_stitch::{Axis, Config, Status, StitchResult, Stitcher};
use std::time::{Duration, Instant};
use tiny_skia::{Pixmap, PremultipliedColorU8, Rect};

use crate::scroll::frame;
use crate::scroll::preview;

const CAPTURE_INTERVAL_MS: u64 = 24;
const IDLE_INTERVAL_MS: u64 = 64;
const SIGNATURE_COLS: usize = 18;
const SIGNATURE_ROWS: usize = 24;
const PREVIEW_WIDTH: u32 = 132;
const IDLE_AFTER_MS: u128 = 1000;

pub struct ScrollSession {
    pub paused: bool,
    pub status: String,
    pub stitcher: Stitcher,
    pub region: Rect,
    pub monitor_idx: usize,
    last_signature: Vec<u8>,
    last_fingerprint: Option<u64>,
    last_capture_request: Option<Instant>,
    last_motion: std::time::Instant,
    settled: bool,
    preview: Option<Pixmap>,
    preview_revision: u64,
    pub frame_count: u32,
    pub total_height: i32,
    pub last_append: i32,
    pub capture_range: Option<(i32, i32)>,
}

impl ScrollSession {
    pub fn new(region: Rect, monitor_idx: usize) -> Result<Self, String> {
        if region.width() < 16.0 || region.height() < 16.0 {
            return Err("the scroll region is too small".into());
        }
        let stitcher = Stitcher::new(Config::default()).map_err(|e| e.to_string())?;
        Ok(Self {
            paused: false,
            status: "Waiting for scroll".into(),
            stitcher,
            region,
            monitor_idx,
            last_signature: Vec::new(),
            last_fingerprint: None,
            last_capture_request: None,
            last_motion: std::time::Instant::now(),
            settled: false,
            preview: None,
            preview_revision: u64::MAX,
            frame_count: 0,
            total_height: 0,
            last_append: 0,
            capture_range: None,
        })
    }

    fn capture_interval(&self, now: Instant) -> Duration {
        let idle = now.duration_since(self.last_motion).as_millis() >= IDLE_AFTER_MS;
        Duration::from_millis(if idle {
            IDLE_INTERVAL_MS
        } else {
            CAPTURE_INTERVAL_MS
        })
    }

    pub fn wants_capture(&self, now: Instant) -> bool {
        self.next_capture(now)
            .is_some_and(|remaining| remaining.is_zero())
    }

    /// Pace capture requests from their start. Capture and stitching may use
    /// part or all of the interval before the event loop is ready again.
    pub(crate) fn capture_requested(&mut self, now: Instant) {
        self.last_capture_request = Some(now);
    }

    /// 【滚动截图】【下一期限】以 now 返回下次捕获剩余时间，暂停时无期限，避免定时空闲重绘
    pub fn next_capture(&self, now: Instant) -> Option<Duration> {
        (!self.paused).then(|| {
            self.last_capture_request.map_or(Duration::ZERO, |start| {
                (start + self.capture_interval(now)).saturating_duration_since(now)
            })
        })
    }

    /// 【滚动截图】【暂停切换】按 paused 更新状态，恢复后清除重复帧签名并立即捕获，无返回值
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        self.status = if paused { "Paused" } else { "Capturing" }.into();
        if !paused {
            self.last_signature.clear();
            self.last_fingerprint = None;
            self.settled = false;
            self.last_motion = Instant::now();
            self.last_capture_request = None;
        }
    }

    /// 【滚动截图】【区域移动】按 region 更新裁切区域并清除签名，不重置已经拼接的原图，无返回值
    pub fn move_region(&mut self, region: Rect) {
        self.region = region;
        self.last_signature.clear();
        self.last_fingerprint = None;
        self.settled = false;
        self.status = "Region adjusted".into();
    }

    /// 【滚动截图】【静止判定】检查自上次画面变动以来是否已进入静止退避阶段，返回布尔值
    pub fn should_idle(&self, now: Instant) -> bool {
        self.frame_count > 0
            && !self.paused
            && now.duration_since(self.last_motion).as_millis() >= IDLE_AFTER_MS
    }

    /// 【滚动截图】【捕获消费】按 rect 消费完整 capture，连续静止帧跳过裁切，首次静止帧仍送入拼接器补齐尾行，返回是否变化
    pub(crate) fn push_capture(
        &mut self,
        capture: crate::types::MonitorFrame,
        rect: (u32, u32, u32, u32),
    ) -> Result<bool, String> {
        let signature = frame::capture_signature(&capture, rect, SIGNATURE_COLS, SIGNATURE_ROWS)?;
        let fingerprint = frame::capture_fingerprint(&capture, rect)?;
        if self.duplicate(&signature, fingerprint) {
            if self.settled {
                log::debug!("【滚动截图】【重复帧】");
                return Ok(false);
            }
            self.settled = true;
        } else {
            self.last_motion = Instant::now();
            self.settled = false;
        }
        let image = frame::crop(&capture, rect)?;
        // 1. 【滚动截图】【峰值边界】拼接增长阶段不再持有完整输出帧
        drop(capture);
        Ok(self.push_signed(image, signature, fingerprint))
    }

    /// 【滚动截图】【图像接收】将 image 交给拼接器，返回是否变化；连续静止帧跳过，首次静止帧允许补齐不足步长的尾行
    pub fn push(&mut self, image: Image) -> bool {
        // 1. 【滚动截图】【重复复核】采样点相同仍检查全部像素，避免宽背景窄正文移动被跳过
        let signature = frame::signature(&image, SIGNATURE_COLS, SIGNATURE_ROWS);
        let fingerprint = super::frame_fingerprint::image(&image);
        if self.duplicate(&signature, fingerprint) {
            if self.settled {
                return false;
            }
            self.settled = true;
        } else {
            self.last_motion = Instant::now();
            self.settled = false;
        }
        self.push_signed(image, signature, fingerprint)
    }

    /// 【滚动截图】【重复判断】按 signature、fingerprint 返回是否与上次捕获相同，不修改拼接锚点
    fn duplicate(&self, signature: &[u8], fingerprint: u64) -> bool {
        self.last_fingerprint == Some(fingerprint)
            && frame::is_duplicate(&self.last_signature, signature)
    }

    /// 【滚动截图】【有效帧拼接】按 signature、fingerprint 记忆 image 并更新会话，返回是否增长，拼接失败时暂停
    fn push_signed(&mut self, image: Image, signature: Vec<u8>, fingerprint: u64) -> bool {
        self.last_signature = signature;
        self.last_fingerprint = Some(fingerprint);

        let started = Instant::now();
        let outcome = match self.stitcher.push(image) {
            Ok(outcome) => outcome,
            Err(e) => {
                log::error!("stitcher failed: {e}");
                self.status = "Capture error".into();
                self.paused = true;
                return false;
            }
        };
        log::debug!(
            "【滚动截图】【帧对齐】{:?} position={} added={} elapsed_ms={:.1}",
            outcome.status,
            outcome.position,
            outcome.added,
            started.elapsed().as_secs_f32() * 1000.0,
        );
        self.apply(outcome)
    }

    /// 【滚动截图】【结果接收】按 outcome 更新预览范围、统计与补采提示，返回界面是否需要刷新
    fn apply(&mut self, outcome: StitchResult) -> bool {
        let previous_range = self.capture_range;
        if outcome.status != Status::NoMatch && outcome.frame_length > 0 {
            self.capture_range = Some((outcome.position, outcome.frame_length));
        }
        let stats = self.stitcher.stats();
        self.frame_count = stats.frame_count.max(0) as u32;
        self.total_height = stats.total_height;
        self.last_append = stats.last_append;
        self.status = match outcome.status {
            Status::FirstFrame => "Capturing".into(),
            Status::Appended => "Capturing".into(),
            Status::NoProgress => "Waiting for scroll".into(),
            Status::NoMatch => "No overlap; scroll back slowly".into(),
        };
        matches!(outcome.status, Status::FirstFrame | Status::Appended)
            || previous_range != self.capture_range
    }

    pub fn axis(&self) -> Axis {
        self.stitcher.axis()
    }

    pub fn can_toggle_axis(&self) -> bool {
        !self.stitcher.axis_locked()
    }

    pub fn toggle_axis(&mut self) -> bool {
        let next = match self.stitcher.axis() {
            Axis::Vertical => Axis::Horizontal,
            Axis::Horizontal => Axis::Vertical,
        };
        match self.stitcher.set_axis(next) {
            Ok(true) => {
                self.last_signature.clear();
                self.last_fingerprint = None;
                self.settled = false;
                self.status = "Waiting for scroll".into();
                info!("【滚动截图】【方向切换】捕获方向={next:?}");
                true
            }
            Ok(false) => false,
            Err(e) => {
                log::error!("【滚动截图】【方向切换】{e}");
                false
            }
        }
    }

    /// 【滚动截图】【缩略预览】无参数，返回当前修订的小图缓存，仅读取原图视图，不创建完整长图快照
    pub fn preview(&mut self) -> Option<&Pixmap> {
        let revision = self.stitcher.revision();
        if self.preview.is_none() || revision != self.preview_revision {
            self.preview = self
                .stitcher
                .image_view()
                .and_then(|image| preview::thumbnail(image, PREVIEW_WIDTH));
            self.preview_revision = revision;
        }
        self.preview.as_ref()
    }

    pub fn result(&mut self) -> Option<Image> {
        self.stitcher.full_image().ok().flatten()
    }

    /// 【滚动截图】【原图借用】无参数，返回当前拼接像素的只读显示视图，不保存完整修订快照
    pub fn source(&self) -> Option<shot_stitch::StitchedView<'_>> {
        self.stitcher.image_view()
    }

    pub fn length_label(&self) -> String {
        let (width, height) = self.stitcher.dimensions();
        let length = match self.stitcher.axis() {
            Axis::Vertical => height,
            Axis::Horizontal => width,
        };
        if length <= 0 {
            return String::new();
        }
        format!("{length} px")
    }

    pub fn last_append(&self) -> i32 {
        self.last_append
    }
}

pub fn to_pixmap(image: &Image) -> Option<Pixmap> {
    let (w, h) = (image.width(), image.height());
    if w <= 0 || h <= 0 {
        return None;
    }
    let mut pixmap = Pixmap::new(w as u32, h as u32)?;
    let dst = pixmap.pixels_mut();
    for y in 0..h {
        let row = image.row(y);
        for x in 0..w {
            let pixel = row[x as usize];
            let r = ((pixel >> 16) & 255) as u8;
            let g = ((pixel >> 8) & 255) as u8;
            let b = (pixel & 255) as u8;
            dst[(y as u32 * w as u32 + x as u32) as usize] =
                PremultipliedColorU8::from_rgba(r, g, b, 255)
                    .unwrap_or(PremultipliedColorU8::TRANSPARENT);
        }
    }
    Some(pixmap)
}
