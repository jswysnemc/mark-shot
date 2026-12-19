//! 【滚动截图】【面板配色】为控制面板定义局部明暗令牌与发丝描边，保持与工具栏主色一致

use crate::{
    renderer::{Painter, paths::rounded_rect_path},
    scroll::session::ScrollSession,
    theme::{Mode, Rgba, toolbar::Palette},
};
use tiny_skia::{Rect, Stroke};

/// 【滚动截图】【面板样式】保存卡片、舞台、轨道与骨架占位的明暗配色，不修改全局主题
pub(super) struct PanelStyle {
    pub(super) card_top: Rgba,
    pub(super) card_bottom: Rgba,
    pub(super) card_border: Rgba,
    pub(super) stage_fill: Rgba,
    pub(super) stage_border: Rgba,
    pub(super) well_fill: Rgba,
    pub(super) well_border: Rgba,
    pub(super) rail_fill: Rgba,
    pub(super) rail_border: Rgba,
    pub(super) skeleton: Rgba,
    pub(super) image_border: Rgba,
    pub(super) divider: Rgba,
    pub(super) ghost_hover: Rgba,
    pub(super) ghost_pressed: Rgba,
    pub(super) save_disabled_fill: Rgba,
    pub(super) save_disabled_icon: Rgba,
    pub(super) cancel_pressed_fill: Rgba,
    pub(super) status_neutral: Rgba,
    pub(super) status_warn: Rgba,
    pub(super) status_error: Rgba,
}

impl PanelStyle {
    /// 【滚动截图】【当前样式】按进程当前明暗模式返回面板局部配色，无参数
    pub(super) fn current() -> Self {
        if Mode::current() == Mode::Dark {
            Self::dark()
        } else {
            Self::light()
        }
    }

    /// 【滚动截图】【浅色令牌】返回浅色纸面卡片、柔和舞台与低对比轨道的配色，无参数
    fn light() -> Self {
        Self {
            card_top: Rgba(255, 255, 255, 255),
            card_bottom: Rgba(249, 250, 252, 255),
            card_border: Rgba(15, 23, 42, 28),
            stage_fill: Rgba(243, 245, 248, 255),
            stage_border: Rgba(15, 23, 42, 16),
            well_fill: Rgba(235, 239, 244, 255),
            well_border: Rgba(15, 23, 42, 18),
            rail_fill: Rgba(228, 233, 240, 255),
            rail_border: Rgba(15, 23, 42, 20),
            skeleton: Rgba(148, 163, 184, 54),
            image_border: Rgba(15, 23, 42, 34),
            divider: Rgba(15, 23, 42, 26),
            ghost_hover: Rgba(15, 23, 42, 18),
            ghost_pressed: Rgba(15, 23, 42, 30),
            save_disabled_fill: Rgba(226, 232, 240, 255),
            save_disabled_icon: Rgba(148, 163, 184, 255),
            cancel_pressed_fill: Rgba(239, 68, 68, 52),
            status_neutral: Rgba(148, 163, 184, 255),
            status_warn: Rgba(245, 158, 11, 255),
            status_error: Rgba(239, 68, 68, 255),
        }
    }

    /// 【滚动截图】【深色令牌】返回深色石墨卡片、分层舞台与轨道配色，无参数
    fn dark() -> Self {
        Self {
            card_top: Rgba(34, 34, 39, 255),
            card_bottom: Rgba(25, 25, 29, 255),
            card_border: Rgba(255, 255, 255, 28),
            stage_fill: Rgba(39, 39, 45, 255),
            stage_border: Rgba(255, 255, 255, 16),
            well_fill: Rgba(47, 47, 54, 255),
            well_border: Rgba(255, 255, 255, 18),
            rail_fill: Rgba(53, 53, 61, 255),
            rail_border: Rgba(255, 255, 255, 24),
            skeleton: Rgba(148, 163, 184, 68),
            image_border: Rgba(255, 255, 255, 36),
            divider: Rgba(255, 255, 255, 24),
            ghost_hover: Rgba(255, 255, 255, 20),
            ghost_pressed: Rgba(255, 255, 255, 32),
            save_disabled_fill: Rgba(55, 55, 63, 255),
            save_disabled_icon: Rgba(120, 126, 138, 255),
            cancel_pressed_fill: Rgba(239, 68, 68, 72),
            status_neutral: Rgba(148, 163, 184, 255),
            status_warn: Rgba(251, 191, 36, 255),
            status_error: Rgba(248, 113, 113, 255),
        }
    }
}

/// 【滚动截图】【发丝描边】按 rect、radius 与 color 用单物理像素宽度描边，无返回值
pub(super) fn stroke_hairline(p: &mut Painter<'_>, rect: Rect, radius: f32, color: Rgba) {
    let width = 1.0 / p.scale().max(0.1);
    let Some(inset) = rect.inset(width * 0.5, width * 0.5) else {
        return;
    };
    let Some(path) = rounded_rect_path(
        &inset,
        (radius - width * 0.5).max(0.0),
        true,
        true,
        true,
        true,
    ) else {
        return;
    };
    p.stroke_path(
        &path,
        color,
        &Stroke {
            width,
            ..Default::default()
        },
    );
}

/// 【滚动截图】【圆角表面】按 rect、radius、fill 与 border 绘制圆角底板及发丝描边，无返回值
pub(super) fn surface(p: &mut Painter<'_>, rect: Rect, radius: f32, fill: Rgba, border: Rgba) {
    p.fill_rounded(rect, radius, fill);
    stroke_hairline(p, rect, radius, border);
}

/// 【滚动截图】【状态语义色】按 session、style 与 palette 返回状态圆点颜色，进行中沿用工具栏强调色
pub(super) fn status_tone(session: &ScrollSession, style: &PanelStyle, palette: &Palette) -> Rgba {
    if session.status == "Capture error" {
        style.status_error
    } else if session.paused || session.status.starts_with("No overlap") {
        style.status_warn
    } else if session.frame_count == 0 && session.status == "Waiting for scroll" {
        style.status_neutral
    } else {
        palette.slider_end
    }
}
