//! 【界面主题】【工具栏配色】主副工具栏、属性与弹层共用原版明暗令牌

use super::{Mode, Rgba};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub panel_fill: Rgba,
    pub panel_border: Rgba,
    pub popup_fill: Rgba,
    pub popup_border: Rgba,
    pub separator: Rgba,
    pub grip_dot: Rgba,
    pub grip_dot_hover: Rgba,
    pub grip_dot_disabled: Rgba,
    pub grip_hover_fill: Rgba,
    pub text: Rgba,
    pub strong_text: Rgba,
    pub muted_text: Rgba,
    pub primary_text: Rgba,
    pub hover_fill: Rgba,
    pub hover_border: Rgba,
    pub hover_text: Rgba,
    pub hover_icon: Rgba,
    pub pressed_fill: Rgba,
    pub pressed_border: Rgba,
    pub active_fill: Rgba,
    pub active_border: Rgba,
    pub primary_top: Rgba,
    pub primary_bottom: Rgba,
    pub primary_border: Rgba,
    pub primary_hover_top: Rgba,
    pub primary_hover_bottom: Rgba,
    pub primary_hover_border: Rgba,
    pub accent_fill: Rgba,
    pub accent_border: Rgba,
    pub accent_hover_fill: Rgba,
    pub accent_hover_border: Rgba,
    pub danger_hover_text: Rgba,
    pub danger_hover_fill: Rgba,
    pub danger_hover_border: Rgba,
    pub control_fill: Rgba,
    pub control_hover_fill: Rgba,
    pub control_border: Rgba,
    pub focus_border: Rgba,
    pub list_fill: Rgba,
    pub list_border: Rgba,
    pub selection_fill: Rgba,
    pub soft_hover_fill: Rgba,
    pub soft_hover_border: Rgba,
    pub slider_groove: Rgba,
    pub slider_start: Rgba,
    pub slider_end: Rgba,
    pub slider_handle: Rgba,
    pub slider_handle_border: Rgba,
    pub slider_handle_hover_border: Rgba,
    pub tile_fill: Rgba,
    pub tile_border: Rgba,
    pub tile_hover_fill: Rgba,
    pub tile_hover_border: Rgba,
    pub tile_checked_top: Rgba,
    pub tile_checked_bottom: Rgba,
    pub tile_checked_border: Rgba,
    pub tile_checked_text: Rgba,
}

/// 【界面主题】【显式色判定】任一工具栏颜色被用户显式写入时，Palette::current 使用主题派生路径
fn toolbar_has_explicit(toolbar: &crate::config::Toolbar) -> bool {
    [
        toolbar.background,
        toolbar.icon,
        toolbar.icon_hovered,
        toolbar.icon_selected,
        toolbar.icon_to,
        toolbar.button_hovered,
        toolbar.button_selected,
        toolbar.separator,
    ]
    .iter()
    .any(|color| color.is_explicit())
}

impl Palette {
    /// 【界面主题】【当前配色】按当前配置主题生成工具栏配色；未自定义主题时保留原版明暗令牌
    pub fn current() -> Self {
        let mode = Mode::current();
        let config = crate::config::get();
        if !super::custom_colors() && !toolbar_has_explicit(&config.toolbar) {
            return Self::new(mode);
        }
        let mut palette = Self::from_theme(&super::color::theme(), &config.toolbar, mode);
        if let Some(separator) = super::matugen().toolbar.separator {
            palette.separator = separator;
        }
        palette
    }

    /// 【界面主题】【主题派生】从已解析主题与工具栏显式色生成完整 Palette，保留原版明暗尺寸与语义红色
    pub(crate) fn from_theme(
        theme: &crate::config::Theme,
        toolbar: &crate::config::Toolbar,
        mode: Mode,
    ) -> Self {
        let light = mode.resolved() == Mode::Light;
        let accent = toolbar.button_selected.get();
        let hover = toolbar.button_hovered.get();
        let hover_icon = toolbar.icon_hovered.get();
        let selected_icon = toolbar.icon_selected.get();
        let foreground = theme.foreground;
        let muted = theme.muted;
        let error = theme.error;
        Self {
            panel_fill: theme.background,
            panel_border: theme.border,
            popup_fill: theme.background,
            popup_border: theme.border,
            separator: toolbar.separator.get(),
            grip_dot: muted.with_alpha(145),
            grip_dot_hover: foreground.with_alpha(220),
            grip_dot_disabled: muted.with_alpha(56),
            grip_hover_fill: foreground.with_alpha(22),
            text: foreground,
            strong_text: foreground,
            muted_text: muted,
            primary_text: selected_icon,
            hover_fill: hover,
            hover_border: hover,
            hover_text: hover_icon,
            hover_icon,
            pressed_fill: hover,
            pressed_border: hover,
            active_fill: accent.with_alpha(if light { 36 } else { 58 }),
            active_border: accent.with_alpha(if light { 110 } else { 145 }),
            primary_top: accent,
            primary_bottom: accent,
            primary_border: accent,
            primary_hover_top: hover,
            primary_hover_bottom: hover,
            primary_hover_border: hover,
            accent_fill: accent.with_alpha(if light { 26 } else { 34 }),
            accent_border: accent.with_alpha(if light { 90 } else { 96 }),
            accent_hover_fill: accent.with_alpha(if light { 52 } else { 58 }),
            accent_hover_border: accent.with_alpha(150),
            danger_hover_text: error,
            danger_hover_fill: error.with_alpha(if light { 40 } else { 64 }),
            danger_hover_border: error.with_alpha(if light { 110 } else { 135 }),
            control_fill: theme.field,
            control_hover_fill: if light {
                Rgba(15, 23, 42, 18)
            } else {
                Rgba(255, 255, 255, 20)
            },
            control_border: theme.border,
            focus_border: accent.with_alpha(170),
            list_fill: theme.background,
            list_border: theme.border,
            selection_fill: accent.with_alpha(68),
            soft_hover_fill: accent.with_alpha(28),
            soft_hover_border: accent.with_alpha(84),
            slider_groove: theme.track,
            slider_start: accent,
            slider_end: accent,
            slider_handle: foreground,
            slider_handle_border: theme.border,
            slider_handle_hover_border: accent,
            tile_fill: theme.field,
            tile_border: theme.border,
            tile_hover_fill: accent.with_alpha(36),
            tile_hover_border: accent.with_alpha(92),
            tile_checked_top: accent,
            tile_checked_bottom: accent,
            tile_checked_border: accent,
            tile_checked_text: selected_icon,
        }
    }

    /// 【界面主题】【原版配色】按 mode 返回完整配色，尺寸与主题无关
    pub fn new(mode: Mode) -> Self {
        match mode {
            Mode::System => Self::new(mode.resolved()),
            Mode::Light => Self {
                panel_fill: Rgba(248, 250, 252, 242),
                panel_border: Rgba(15, 23, 42, 30),
                popup_fill: Rgba(255, 255, 255, 248),
                popup_border: Rgba(15, 23, 42, 26),
                separator: Rgba(100, 116, 139, 70),
                grip_dot: Rgba(100, 116, 139, 150),
                grip_dot_hover: Rgba(51, 65, 85, 220),
                grip_dot_disabled: Rgba(100, 116, 139, 60),
                grip_hover_fill: Rgba(100, 116, 139, 36),
                text: Rgba(51, 65, 85, 255),
                strong_text: Rgba(15, 23, 42, 255),
                muted_text: Rgba(100, 116, 139, 255),
                primary_text: Rgba(255, 255, 255, 255),
                hover_fill: Rgba(13, 148, 136, 255),
                hover_border: Rgba(20, 184, 166, 255),
                hover_text: Rgba(255, 255, 255, 255),
                hover_icon: Rgba(255, 255, 255, 255),
                pressed_fill: Rgba(15, 118, 110, 255),
                pressed_border: Rgba(13, 148, 136, 255),
                active_fill: Rgba(13, 148, 136, 36),
                active_border: Rgba(13, 148, 136, 110),
                primary_top: Rgba(16, 185, 129, 255),
                primary_bottom: Rgba(5, 150, 105, 255),
                primary_border: Rgba(52, 211, 153, 255),
                primary_hover_top: Rgba(52, 211, 153, 255),
                primary_hover_bottom: Rgba(16, 185, 129, 255),
                primary_hover_border: Rgba(110, 231, 183, 255),
                accent_fill: Rgba(13, 148, 136, 26),
                accent_border: Rgba(13, 148, 136, 90),
                accent_hover_fill: Rgba(13, 148, 136, 52),
                accent_hover_border: Rgba(13, 148, 136, 150),
                danger_hover_text: Rgba(185, 28, 28, 255),
                danger_hover_fill: Rgba(239, 68, 68, 40),
                danger_hover_border: Rgba(220, 38, 38, 110),
                control_fill: Rgba(15, 23, 42, 10),
                control_hover_fill: Rgba(15, 23, 42, 18),
                control_border: Rgba(15, 23, 42, 30),
                focus_border: Rgba(13, 148, 136, 170),
                list_fill: Rgba(255, 255, 255, 255),
                list_border: Rgba(15, 23, 42, 26),
                selection_fill: Rgba(13, 148, 136, 40),
                soft_hover_fill: Rgba(13, 148, 136, 22),
                soft_hover_border: Rgba(13, 148, 136, 80),
                slider_groove: Rgba(15, 23, 42, 30),
                slider_start: Rgba(13, 148, 136, 255),
                slider_end: Rgba(20, 184, 166, 255),
                slider_handle: Rgba(255, 255, 255, 255),
                slider_handle_border: Rgba(15, 23, 42, 90),
                slider_handle_hover_border: Rgba(13, 148, 136, 255),
                tile_fill: Rgba(241, 245, 249, 255),
                tile_border: Rgba(148, 163, 184, 90),
                tile_hover_fill: Rgba(13, 148, 136, 30),
                tile_hover_border: Rgba(13, 148, 136, 100),
                tile_checked_top: Rgba(94, 234, 212, 255),
                tile_checked_bottom: Rgba(45, 212, 191, 255),
                tile_checked_border: Rgba(13, 148, 136, 255),
                tile_checked_text: Rgba(4, 47, 46, 255),
            },
            Mode::Dark => Self {
                panel_fill: Rgba(26, 26, 30, 238),
                panel_border: Rgba(255, 255, 255, 26),
                popup_fill: Rgba(30, 30, 34, 246),
                popup_border: Rgba(255, 255, 255, 20),
                separator: Rgba(161, 161, 170, 64),
                grip_dot: Rgba(161, 161, 170, 145),
                grip_dot_hover: Rgba(212, 212, 218, 220),
                grip_dot_disabled: Rgba(161, 161, 170, 56),
                grip_hover_fill: Rgba(255, 255, 255, 22),
                text: Rgba(236, 236, 239, 255),
                strong_text: Rgba(250, 250, 252, 255),
                muted_text: Rgba(152, 152, 162, 255),
                primary_text: Rgba(255, 255, 255, 255),
                hover_fill: Rgba(59, 130, 246, 255),
                hover_border: Rgba(96, 165, 250, 255),
                hover_text: Rgba(255, 255, 255, 255),
                hover_icon: Rgba(255, 255, 255, 255),
                pressed_fill: Rgba(37, 99, 235, 255),
                pressed_border: Rgba(59, 130, 246, 255),
                active_fill: Rgba(76, 139, 245, 58),
                active_border: Rgba(96, 165, 250, 145),
                primary_top: Rgba(16, 185, 129, 255),
                primary_bottom: Rgba(5, 150, 105, 255),
                primary_border: Rgba(52, 211, 153, 255),
                primary_hover_top: Rgba(52, 211, 153, 255),
                primary_hover_bottom: Rgba(16, 185, 129, 255),
                primary_hover_border: Rgba(110, 231, 183, 255),
                accent_fill: Rgba(76, 139, 245, 34),
                accent_border: Rgba(76, 139, 245, 96),
                accent_hover_fill: Rgba(76, 139, 245, 58),
                accent_hover_border: Rgba(108, 160, 250, 150),
                danger_hover_text: Rgba(252, 165, 165, 255),
                danger_hover_fill: Rgba(239, 68, 68, 64),
                danger_hover_border: Rgba(252, 165, 165, 135),
                control_fill: Rgba(255, 255, 255, 16),
                control_hover_fill: Rgba(255, 255, 255, 20),
                control_border: Rgba(255, 255, 255, 24),
                focus_border: Rgba(76, 139, 245, 165),
                list_fill: Rgba(28, 28, 32, 255),
                list_border: Rgba(255, 255, 255, 20),
                selection_fill: Rgba(76, 139, 245, 68),
                soft_hover_fill: Rgba(76, 139, 245, 28),
                soft_hover_border: Rgba(76, 139, 245, 84),
                slider_groove: Rgba(255, 255, 255, 24),
                slider_start: Rgba(59, 130, 246, 255),
                slider_end: Rgba(96, 165, 250, 255),
                slider_handle: Rgba(255, 255, 255, 255),
                slider_handle_border: Rgba(24, 24, 27, 110),
                slider_handle_hover_border: Rgba(96, 165, 250, 255),
                tile_fill: Rgba(42, 42, 48, 230),
                tile_border: Rgba(255, 255, 255, 26),
                tile_hover_fill: Rgba(76, 139, 245, 36),
                tile_hover_border: Rgba(76, 139, 245, 92),
                tile_checked_top: Rgba(76, 139, 245, 255),
                tile_checked_bottom: Rgba(59, 130, 246, 255),
                tile_checked_border: Rgba(147, 197, 253, 255),
                tile_checked_text: Rgba(255, 255, 255, 255),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// 【主题令牌测试】【原版函数】逐项对照真实 Qt 函数输出的明暗 RGBA，所有角色必须一致，无参数、无返回值
    #[test]
    fn both_palettes_match_the_actual_qt_functions() {
        let reference: serde_json::Value =
            serde_json::from_str(include_str!("../../tests/fixtures/qt-theme.json")).unwrap();
        for mode in [Mode::Light] {
            let palette = Palette::new(mode);
            let expected = &reference[mode.name()]["toolbar"];
            for (name, color) in [
                ("accent_border", palette.accent_border),
                ("accent_fill", palette.accent_fill),
                ("accent_hover_border", palette.accent_hover_border),
                ("accent_hover_fill", palette.accent_hover_fill),
                ("active_border", palette.active_border),
                ("active_fill", palette.active_fill),
                ("control_border", palette.control_border),
                ("control_fill", palette.control_fill),
                ("control_hover_fill", palette.control_hover_fill),
                ("danger_hover_border", palette.danger_hover_border),
                ("danger_hover_fill", palette.danger_hover_fill),
                ("danger_hover_text", palette.danger_hover_text),
                ("focus_border", palette.focus_border),
                ("grip_dot", palette.grip_dot),
                ("grip_dot_disabled", palette.grip_dot_disabled),
                ("grip_dot_hover", palette.grip_dot_hover),
                ("grip_hover_fill", palette.grip_hover_fill),
                ("hover_border", palette.hover_border),
                ("hover_fill", palette.hover_fill),
                ("hover_icon", palette.hover_icon),
                ("hover_text", palette.hover_text),
                ("list_border", palette.list_border),
                ("list_fill", palette.list_fill),
                ("muted_text", palette.muted_text),
                ("panel_border", palette.panel_border),
                ("panel_fill", palette.panel_fill),
                ("popup_border", palette.popup_border),
                ("popup_fill", palette.popup_fill),
                ("pressed_border", palette.pressed_border),
                ("pressed_fill", palette.pressed_fill),
                ("primary_border", palette.primary_border),
                ("primary_bottom", palette.primary_bottom),
                ("primary_hover_border", palette.primary_hover_border),
                ("primary_hover_bottom", palette.primary_hover_bottom),
                ("primary_hover_top", palette.primary_hover_top),
                ("primary_text", palette.primary_text),
                ("primary_top", palette.primary_top),
                ("selection_fill", palette.selection_fill),
                ("separator", palette.separator),
                ("slider_end", palette.slider_end),
                ("slider_groove", palette.slider_groove),
                ("slider_handle", palette.slider_handle),
                ("slider_handle_border", palette.slider_handle_border),
                (
                    "slider_handle_hover_border",
                    palette.slider_handle_hover_border,
                ),
                ("slider_start", palette.slider_start),
                ("soft_hover_border", palette.soft_hover_border),
                ("soft_hover_fill", palette.soft_hover_fill),
                ("strong_text", palette.strong_text),
                ("text", palette.text),
                ("tile_border", palette.tile_border),
                ("tile_checked_border", palette.tile_checked_border),
                ("tile_checked_bottom", palette.tile_checked_bottom),
                ("tile_checked_text", palette.tile_checked_text),
                ("tile_checked_top", palette.tile_checked_top),
                ("tile_fill", palette.tile_fill),
                ("tile_hover_border", palette.tile_hover_border),
                ("tile_hover_fill", palette.tile_hover_fill),
            ] {
                assert_eq!(
                    serde_json::json!([color.0, color.1, color.2, color.3]),
                    expected[name],
                    "{}: {name}",
                    mode.name()
                );
            }
        }
    }
}
