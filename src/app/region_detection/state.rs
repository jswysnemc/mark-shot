//! 【截图区域识别】【临时状态】只保存检测结果、悬停候选和当前点击手势

use super::{geometry::Space, task::Worker};
use crate::features::region_detection::{Cursor, Detector, window::Window};
use tiny_skia::Rect;

pub(super) struct Press {
    pub origin: (f64, f64),
    pub candidate: Option<Rect>,
    pub dismissed: bool,
}

#[derive(Default)]
pub(crate) struct State {
    pub(crate) deferred_windows: Option<Vec<crate::backend::window_detection::Window>>,
    #[cfg(any(target_os = "windows", test))]
    pub(super) native: Option<super::native::Native>,
    pub(super) space: Option<Space>,
    pub(super) windows: Vec<Window>,
    pub(super) detector: Option<Detector>,
    pub(super) cursor: Cursor,
    pub(super) scroll_steps: f64,
    pub(crate) hovered: Option<Rect>,
    pub(super) pressed: Option<Press>,
    pub(super) pointer_valid: bool,
    pub(super) worker: Option<Worker>,
}

impl State {
    /// 【截图区域识别】【层级可用】无参数，返回滚轮是否可以在包含层级之间切换候选区域
    pub(crate) fn layered(&self) -> bool {
        #[cfg(any(target_os = "windows", test))]
        if self.native.is_some() {
            return true;
        }
        self.detector.is_some()
    }
}
