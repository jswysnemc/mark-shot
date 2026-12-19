//! 【滚动截图】【控制面板】原版六类操作、状态行、圆角双预览与轻量工具栏

mod capture_marker;
mod chrome;
mod draw;
mod labels;
mod layout;
pub mod preview;
mod theme;
mod toolbar;

pub use draw::draw;
pub use labels::metric_text;
pub use layout::{PanelLayout, constrained_layout, hit_test, layout};
pub use toolbar::{button_icon, is_button_enabled};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelButton {
    ToggleAxis,
    TogglePause,
    Annotate,
    Save,
    Copy,
    Cancel,
}

/// 【滚动截图】【矩形命中】按 rect 与 point 返回点是否位于矩形内，无分配
pub(crate) fn contains(rect: tiny_skia::Rect, point: (f64, f64)) -> bool {
    point.0 >= rect.left() as f64
        && point.0 <= rect.right() as f64
        && point.1 >= rect.top() as f64
        && point.1 <= rect.bottom() as f64
}
