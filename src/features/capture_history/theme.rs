//! 【截图历史】【局部配色】为历史窗口定义卡片、列表、预览与控件令牌，保持明暗主题一致

use crate::theme::{Mode, Rgba, window::Palette};

/// 【截图历史】【界面样式】保存窗口卡片、列表行、预览底板与操作按钮的语义颜色
pub(super) struct HistoryStyle {
    pub window: Rgba,
    pub card: Rgba,
    pub card_border: Rgba,
    pub well: Rgba,
    pub well_border: Rgba,
    pub preview_image_border: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub faint: Rgba,
    pub accent: Rgba,
    pub accent_hover: Rgba,
    pub accent_pressed: Rgba,
    pub on_accent: Rgba,
    pub focus: Rgba,
    pub hover: Rgba,
    pub hover_border: Rgba,
    pub pressed: Rgba,
    pub selected: Rgba,
    pub selected_border: Rgba,
    pub danger: Rgba,
    pub danger_hover: Rgba,
    pub danger_pressed: Rgba,
    pub danger_border: Rgba,
    pub danger_fill: Rgba,
    pub danger_fill_hover: Rgba,
    pub badge_fill: Rgba,
    pub badge_border: Rgba,
    pub scrollbar: Rgba,
    pub checkbox_border: Rgba,
    pub splitter: Rgba,
}

impl HistoryStyle {
    /// 【截图历史】【当前样式】按当前主题返回历史窗口局部配色，无参数
    pub(super) fn current() -> Self {
        let palette = Palette::current();
        if Mode::current() == Mode::Dark {
            Self::dark(palette)
        } else {
            Self::light(palette)
        }
    }

    /// 【截图历史】【浅色令牌】按 palette 返回浅色纸面卡片与低对比边框配色，无其他参数
    fn light(palette: Palette) -> Self {
        Self {
            window: palette.window,
            card: palette.base,
            card_border: Rgba(15, 23, 42, 20),
            well: Rgba(241, 245, 249, 255),
            well_border: Rgba(15, 23, 42, 12),
            preview_image_border: Rgba(15, 23, 42, 26),
            text: palette.text,
            muted: palette.muted,
            faint: Rgba(148, 163, 184, 185),
            accent: palette.accent,
            accent_hover: Rgba(15, 118, 110, 255),
            accent_pressed: Rgba(17, 94, 89, 255),
            on_accent: palette.on_accent,
            focus: Rgba(13, 148, 136, 210),
            hover: Rgba(15, 23, 42, 12),
            hover_border: Rgba(15, 23, 42, 24),
            pressed: Rgba(15, 23, 42, 22),
            selected: Rgba(13, 148, 136, 24),
            selected_border: Rgba(13, 148, 136, 72),
            danger: palette.error,
            danger_hover: Rgba(239, 68, 68, 24),
            danger_pressed: Rgba(239, 68, 68, 36),
            danger_border: Rgba(220, 38, 38, 86),
            danger_fill: Rgba(220, 38, 38, 255),
            danger_fill_hover: Rgba(185, 28, 28, 255),
            badge_fill: Rgba(13, 148, 136, 20),
            badge_border: Rgba(13, 148, 136, 48),
            scrollbar: Rgba(100, 116, 139, 110),
            checkbox_border: Rgba(100, 116, 139, 140),
            splitter: Rgba(13, 148, 136, 170),
        }
    }

    /// 【截图历史】【深色令牌】按 palette 返回深色石墨卡片与柔和层次配色，无其他参数
    fn dark(palette: Palette) -> Self {
        Self {
            window: palette.window,
            card: palette.base,
            card_border: Rgba(255, 255, 255, 18),
            well: Rgba(26, 26, 31, 255),
            well_border: Rgba(255, 255, 255, 14),
            preview_image_border: Rgba(255, 255, 255, 26),
            text: palette.text,
            muted: palette.muted,
            faint: Rgba(120, 120, 130, 185),
            accent: palette.accent,
            accent_hover: Rgba(96, 155, 250, 255),
            accent_pressed: Rgba(59, 130, 246, 255),
            on_accent: palette.on_accent,
            focus: Rgba(125, 170, 255, 220),
            hover: Rgba(255, 255, 255, 15),
            hover_border: Rgba(255, 255, 255, 24),
            pressed: Rgba(255, 255, 255, 26),
            selected: Rgba(76, 139, 245, 36),
            selected_border: Rgba(76, 139, 245, 92),
            danger: palette.error,
            danger_hover: Rgba(239, 68, 68, 44),
            danger_pressed: Rgba(239, 68, 68, 60),
            danger_border: Rgba(248, 113, 113, 96),
            danger_fill: Rgba(220, 38, 38, 255),
            danger_fill_hover: Rgba(185, 28, 28, 255),
            badge_fill: Rgba(76, 139, 245, 28),
            badge_border: Rgba(76, 139, 245, 76),
            scrollbar: Rgba(255, 255, 255, 56),
            checkbox_border: Rgba(255, 255, 255, 64),
            splitter: Rgba(96, 155, 250, 180),
        }
    }
}
