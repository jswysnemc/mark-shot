//! 【下拉与菜单】【统一样式】统一应用内全部下拉框与弹出菜单的悬停胶囊、选中态及行间留白

use crate::{
    config::Theme,
    renderer::{Painter, paths::rounded_rect_path},
    theme::{Mode, Rgba},
};
use tiny_skia::{Rect, Stroke};

pub const POPUP_RADIUS: f32 = 9.5;
pub const ITEM_RADIUS: f32 = 6.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuStyle {
    pub popup_fill: Rgba,
    pub popup_border: Rgba,
    pub popup_shadow: Rgba,
    pub text: Rgba,
    pub muted_text: Rgba,
    pub disabled_text: Rgba,
    pub accent: Rgba,
    pub selected_fill: Rgba,
    pub selected_border: Rgba,
    pub selected_text: Rgba,
    pub hover_fill: Rgba,
    pub hover_border: Rgba,
    pub hover_text: Rgba,
    pub selected_hover_fill: Rgba,
    pub selected_hover_border: Rgba,
    pub danger_text: Rgba,
    pub danger_hover_fill: Rgba,
    pub danger_hover_border: Rgba,
    pub danger_hover_text: Rgba,
    pub separator: Rgba,
}

impl MenuStyle {
    /// 【下拉与菜单】【当前主题】未自定义主题时保留原版明暗令牌，否则按当前配置主题生成菜单配色
    pub fn current() -> Self {
        let mode = Mode::current();
        if !crate::theme::custom_colors() {
            return Self::new(mode);
        }
        Self::from_theme(&crate::theme::color::theme(), mode)
    }

    /// 【下拉与菜单】【主题派生】根据已解析的 theme 和明暗模式 mode 返回菜单配色
    pub(crate) fn from_theme(theme: &Theme, mode: Mode) -> Self {
        let mode = mode.resolved();
        let base = Self::new(mode);
        let light = mode == Mode::Light;
        let accent = theme.accent;
        let error = theme.error;
        // 1. 内置强调色是半透明底色，图标和选中文字各自沿用对应的前景色
        let (accent_icon, selected_text) = if accent == Theme::for_mode(mode).accent {
            (base.accent, base.selected_text)
        } else {
            let ink = accent.with_alpha(255);
            (ink, ink)
        };
        // 2. 选中和悬停底色继续按明暗模式设置透明度
        Self {
            popup_fill: theme.background,
            popup_border: theme.border,
            popup_shadow: base.popup_shadow,
            text: theme.foreground,
            muted_text: theme.muted,
            disabled_text: theme.muted.with_alpha(130),
            accent: accent_icon,
            selected_fill: accent.with_alpha(if light { 24 } else { 34 }),
            selected_border: accent.with_alpha(if light { 76 } else { 88 }),
            selected_text,
            hover_fill: theme.hover.with_alpha(if light { 22 } else { 28 }),
            hover_border: theme.border,
            hover_text: theme.foreground,
            selected_hover_fill: accent.with_alpha(if light { 42 } else { 52 }),
            selected_hover_border: accent.with_alpha(if light { 118 } else { 132 }),
            danger_text: error,
            danger_hover_fill: error.with_alpha(if light { 26 } else { 48 }),
            danger_hover_border: error.with_alpha(if light { 84 } else { 110 }),
            danger_hover_text: error,
            separator: theme.border,
        }
    }

    /// 【下拉与菜单】【主题令牌】按 mode 生成选中态与悬停态明确分离的配色表，返回 MenuStyle
    pub fn new(mode: Mode) -> Self {
        match mode.resolved() {
            Mode::Dark => Self {
                popup_fill: Rgba(30, 30, 34, 250),
                popup_border: Rgba(255, 255, 255, 24),
                popup_shadow: Rgba(0, 0, 0, 96),
                text: Rgba(236, 236, 239, 255),
                muted_text: Rgba(152, 152, 162, 255),
                disabled_text: Rgba(104, 104, 114, 255),
                accent: Rgba(76, 139, 245, 255),
                selected_fill: Rgba(76, 139, 245, 34),
                selected_border: Rgba(76, 139, 245, 88),
                selected_text: Rgba(130, 177, 255, 255),
                hover_fill: Rgba(255, 255, 255, 18),
                hover_border: Rgba(255, 255, 255, 24),
                hover_text: Rgba(250, 250, 252, 255),
                selected_hover_fill: Rgba(76, 139, 245, 52),
                selected_hover_border: Rgba(108, 160, 250, 132),
                danger_text: Rgba(248, 113, 113, 255),
                danger_hover_fill: Rgba(239, 68, 68, 48),
                danger_hover_border: Rgba(248, 113, 113, 110),
                danger_hover_text: Rgba(252, 165, 165, 255),
                separator: Rgba(255, 255, 255, 20),
            },
            _ => Self {
                popup_fill: Rgba(255, 255, 255, 252),
                popup_border: Rgba(15, 23, 42, 28),
                popup_shadow: Rgba(15, 23, 42, 18),
                text: Rgba(30, 41, 59, 255),
                muted_text: Rgba(100, 116, 139, 255),
                disabled_text: Rgba(148, 163, 184, 255),
                accent: Rgba(13, 148, 136, 255),
                selected_fill: Rgba(13, 148, 136, 24),
                selected_border: Rgba(13, 148, 136, 76),
                selected_text: Rgba(15, 118, 110, 255),
                hover_fill: Rgba(15, 23, 42, 15),
                hover_border: Rgba(15, 23, 42, 24),
                hover_text: Rgba(15, 23, 42, 255),
                selected_hover_fill: Rgba(13, 148, 136, 42),
                selected_hover_border: Rgba(13, 148, 136, 118),
                danger_text: Rgba(220, 38, 38, 255),
                danger_hover_fill: Rgba(239, 68, 68, 26),
                danger_hover_border: Rgba(220, 38, 38, 84),
                danger_hover_text: Rgba(185, 28, 28, 255),
                separator: Rgba(15, 23, 42, 20),
            },
        }
    }
}

/// 【下拉与菜单】【胶囊内缩】按 row 与 v_inset 返回上下留出清晰空隙的视觉胶囊矩形，保持点击热区不变
pub fn pill_rect(row: Rect, v_inset: f32) -> Rect {
    let inset = v_inset.clamp(0.0, (row.height() - 2.0).max(0.0) * 0.5);
    Rect::from_xywh(
        row.left() + 0.5,
        row.top() + inset,
        (row.width() - 1.0).max(1.0),
        (row.height() - inset * 2.0).max(1.0),
    )
    .unwrap_or(row)
}

/// 【下拉与菜单】【细边描边】在 painter 中对 rect 绘制 radius 圆角的一像素边框，无返回值
pub fn stroke_rounded(painter: &mut Painter<'_>, rect: Rect, radius: f32, color: Rgba) {
    if let Some(path) = rounded_rect_path(&rect, radius, true, true, true, true) {
        painter.stroke_path(
            &path,
            color,
            &Stroke {
                width: 1.0,
                ..Default::default()
            },
        );
    }
}

/// 【下拉与菜单】【浮层外框】在 bounds 内绘制统一的圆角浮层卡片与一像素外描边，无返回值
pub fn draw_popup_frame(painter: &mut Painter<'_>, bounds: Rect, radius: f32) {
    let style = MenuStyle::current();
    let Some(frame) = Rect::from_xywh(
        bounds.left() + 0.5,
        bounds.top() + 0.5,
        (bounds.width() - 1.0).max(1.0),
        (bounds.height() - 1.0).max(1.0),
    ) else {
        return;
    };
    painter.fill_rounded(frame, radius, style.popup_fill);
    stroke_rounded(painter, frame, radius, style.popup_border);
}

/// 【下拉与菜单】【条目胶囊】按 selected、hovered 与 danger 绘制带上下空隙的条目背景，返回对应前景文字颜色
pub fn draw_row_pill(
    painter: &mut Painter<'_>,
    row: Rect,
    v_inset: f32,
    radius: f32,
    selected: bool,
    hovered: bool,
    danger: bool,
) -> Rgba {
    let style = MenuStyle::current();
    let pill = pill_rect(row, v_inset);
    // 1. 危险项悬停、已选叠加悬停、纯已选与纯悬停四态分离，避免相邻两项同色粘连
    if danger && hovered {
        painter.fill_rounded(pill, radius, style.danger_hover_fill);
        stroke_rounded(painter, pill, radius, style.danger_hover_border);
        style.danger_hover_text
    } else if danger {
        style.danger_text
    } else if selected && hovered {
        painter.fill_rounded(pill, radius, style.selected_hover_fill);
        stroke_rounded(painter, pill, radius, style.selected_hover_border);
        style.selected_text
    } else if selected {
        painter.fill_rounded(pill, radius, style.selected_fill);
        stroke_rounded(painter, pill, radius, style.selected_border);
        style.selected_text
    } else if hovered {
        painter.fill_rounded(pill, radius, style.hover_fill);
        stroke_rounded(painter, pill, radius, style.hover_border);
        style.hover_text
    } else {
        style.text
    }
}
