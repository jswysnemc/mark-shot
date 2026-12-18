//! 【界面主题】【窗口配色】结果窗口与历史窗口沿用原版设置界面明暗配色

use crate::theme::Rgba;

#[derive(Clone, Copy)]
pub struct Palette {
    pub window: Rgba,
    pub base: Rgba,
    pub error: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub border: Rgba,
    pub alternate: Rgba,
    pub accent: Rgba,
    pub on_accent: Rgba,
    pub pressed: Rgba,
    pub segment: Rgba,
    pub selected_segment: Rgba,
    pub more_icon: Rgba,
}

impl Palette {
    /// 【文字识别】【主题读取】按共享主题生成窗口配色；未自定义主题时返回原版明暗调色板
    pub fn current() -> Self {
        let mode = crate::theme::Mode::current();
        let config = crate::config::get();
        if config.theme_custom == 0 {
            return Self::new(mode == crate::theme::Mode::Light);
        }
        Self::from_theme(crate::theme::color::theme(), mode)
    }

    /// 【界面主题】【主题派生】从已解析的主题角色生成窗口层级配色，保留语义错误色
    pub(crate) fn from_theme(theme: &crate::config::Theme, mode: crate::theme::Mode) -> Self {
        let light = mode.resolved() == crate::theme::Mode::Light;
        let accent = theme.accent;
        Self {
            window: theme.background,
            base: theme.field,
            error: theme.error,
            text: theme.foreground,
            muted: theme.muted,
            border: theme.border,
            alternate: theme.track,
            accent,
            on_accent: theme.on_accent,
            pressed: accent.with_alpha(if light { 60 } else { 80 }),
            segment: theme.field,
            selected_segment: theme.background,
            more_icon: theme.muted,
        }
    }

    /// 【文字识别】【主题生成】按 light 返回原版设置界面调色板及 OCR 独有页签颜色，无其他参数
    pub fn new(light: bool) -> Self {
        if light {
            Self {
                window: Rgba(248, 250, 252, 255),
                base: Rgba(255, 255, 255, 255),
                error: Rgba(185, 28, 28, 255),
                text: Rgba(15, 23, 42, 255),
                muted: Rgba(100, 116, 139, 255),
                border: Rgba(203, 213, 225, 255),
                alternate: Rgba(226, 232, 240, 255),
                accent: Rgba(13, 148, 136, 255),
                on_accent: Rgba(255, 255, 255, 255),
                pressed: Rgba(204, 251, 241, 255),
                segment: Rgba(232, 232, 232, 255),
                selected_segment: Rgba(255, 255, 255, 255),
                more_icon: Rgba(71, 85, 105, 255),
            }
        } else {
            Self {
                window: Rgba(24, 24, 27, 255),
                base: Rgba(34, 34, 38, 255),
                error: Rgba(248, 113, 113, 255),
                text: Rgba(236, 236, 239, 255),
                muted: Rgba(152, 152, 162, 255),
                border: Rgba(56, 56, 64, 255),
                alternate: Rgba(46, 46, 52, 255),
                accent: Rgba(76, 139, 245, 255),
                on_accent: Rgba(255, 255, 255, 255),
                pressed: Rgba(30, 46, 71, 255),
                segment: Rgba(42, 42, 48, 255),
                selected_segment: Rgba(61, 61, 70, 255),
                more_icon: Rgba(196, 196, 204, 255),
            }
        }
    }
}
