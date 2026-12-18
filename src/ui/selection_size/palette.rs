//! 【选区尺寸】【界面配色】暗色保留原版半透明底板，亮色直接复用工具栏令牌

use crate::theme::{Mode, Rgba, toolbar::Palette};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    pub text: Rgba,
    pub muted: Rgba,
    pub hover: Rgba,
    pub fill: Rgba,
    pub border: Rgba,
    pub separator: Rgba,
    pub accent: Rgba,
    pub editor_text: Rgba,
    pub editor_fill: Rgba,
    pub editor_border: Rgba,
    pub editor_selection: Rgba,
}

impl Colors {
    /// 【选区尺寸】【当前配色】按当前主题返回共用字段与弹层颜色，无参数，不改变输入状态
    pub fn current() -> Self {
        let mode = Mode::current();
        let config = crate::config::get();
        if config.theme_custom == 0 {
            return Self::new(mode);
        }
        let theme = crate::theme::color::theme();
        let palette = Palette::current();
        Self {
            text: theme.foreground,
            muted: theme.muted,
            hover: theme
                .foreground
                .with_alpha(if mode == Mode::Light { 18 } else { 24 }),
            fill: theme.background,
            border: theme.border,
            separator: palette.separator,
            accent: theme.accent,
            editor_text: theme.foreground,
            editor_fill: theme.field,
            editor_border: theme.accent.with_alpha(170),
            editor_selection: theme.accent.with_alpha(110),
        }
    }

    /// 【选区尺寸】【配色映射】按 mode 返回原版颜色，暗色使用独立底板，亮色复用统一工具栏
    pub fn new(mode: Mode) -> Self {
        let palette = Palette::new(mode);
        match mode {
            Mode::System => Self::new(mode.resolved()),
            Mode::Dark => Self {
                text: Rgba(236, 236, 239, 255),
                muted: Rgba(152, 152, 162, 255),
                hover: Rgba(255, 255, 255, 24),
                fill: Rgba(24, 24, 27, 236),
                border: Rgba(255, 255, 255, 26),
                separator: Rgba(255, 255, 255, 32),
                accent: Rgba(76, 139, 245, 255),
                editor_text: Rgba(250, 250, 252, 255),
                editor_fill: Rgba(255, 255, 255, 20),
                editor_border: Rgba(76, 139, 245, 170),
                editor_selection: Rgba(76, 139, 245, 110),
            },
            Mode::Light => Self {
                text: palette.text,
                muted: palette.muted_text,
                hover: palette.control_hover_fill,
                fill: palette.panel_fill,
                border: palette.panel_border,
                separator: palette.separator,
                accent: palette.hover_fill,
                editor_text: palette.strong_text,
                editor_fill: palette.control_fill,
                editor_border: palette.focus_border,
                editor_selection: palette.selection_fill,
            },
        }
    }
}
