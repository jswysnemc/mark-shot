//! 【截图历史】【通用控件】统一历史窗口与确认弹窗的按钮、复选框、焦点环和圆角描边

use super::theme::HistoryStyle;
use crate::{
    renderer::{Painter, paths::rounded_rect_path, text::TextStyle},
    theme::Rgba,
    ui::icons,
};
use cosmic_text::Weight;
use tiny_skia::{Rect, Stroke};

pub(super) const BUTTON_RADIUS: f32 = 8.0;
pub(super) const ICON_SIZE: f32 = 14.0;
pub(super) const ICON_GAP: f32 = 5.0;

/// 【截图历史】【按钮角色】区分主操作、普通幽灵、轻量危险、实心危险与关闭按钮
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ButtonKind {
    Primary,
    Neutral,
    DangerQuiet,
    DangerSolid,
    Close,
}

/// 【截图历史】【按钮状态】保存启用、悬停、按下、焦点与静默文字强调方式
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ButtonState {
    pub enabled: bool,
    pub hovered: bool,
    pub pressed: bool,
    pub focused: bool,
    pub muted_rest: bool,
}

/// 【截图历史】【圆角描边】在 painter 内按 rect、radius 与 color 绘制单像素内嵌描边，无返回值
pub(super) fn stroke_rounded(p: &mut Painter<'_>, rect: Rect, radius: f32, color: Rgba) {
    let Some(inset) = Rect::from_xywh(
        rect.left() + 0.5,
        rect.top() + 0.5,
        (rect.width() - 1.0).max(0.1),
        (rect.height() - 1.0).max(0.1),
    ) else {
        return;
    };
    if let Some(path) = rounded_rect_path(&inset, (radius - 0.5).max(0.0), true, true, true, true) {
        p.stroke_path(
            &path,
            color,
            &Stroke {
                width: 1.0,
                ..Default::default()
            },
        );
    }
}

/// 【截图历史】【圆角表面】按 rect、radius、fill 与 border 绘制底板和单像素边框，无返回值
pub(super) fn surface(p: &mut Painter<'_>, rect: Rect, radius: f32, fill: Rgba, border: Rgba) {
    p.fill_rounded(rect, radius, fill);
    stroke_rounded(p, rect, radius, border);
}

/// 【截图历史】【按钮外观】按 kind、state 与 style 解析底板、边框、前景色与字重
fn button_colors(
    kind: ButtonKind,
    state: ButtonState,
    style: &HistoryStyle,
) -> (Option<Rgba>, Option<Rgba>, Rgba, Weight) {
    if !state.enabled {
        let fill =
            matches!(kind, ButtonKind::Primary | ButtonKind::DangerSolid).then_some(style.well);
        return (fill, None, style.faint, Weight::MEDIUM);
    }
    match kind {
        ButtonKind::Primary => {
            let fill = if state.pressed {
                style.accent_pressed
            } else if state.hovered {
                style.accent_hover
            } else {
                style.accent
            };
            let border = state.focused.then_some(style.on_accent.with_alpha(220));
            (Some(fill), border, style.on_accent, Weight::SEMIBOLD)
        }
        ButtonKind::DangerSolid => {
            let fill = if state.pressed || state.hovered {
                style.danger_fill_hover
            } else {
                style.danger_fill
            };
            let border = state.focused.then_some(style.on_accent.with_alpha(220));
            (Some(fill), border, style.on_accent, Weight::SEMIBOLD)
        }
        ButtonKind::Neutral => {
            let fill = if state.pressed {
                Some(style.pressed)
            } else if state.hovered {
                Some(style.hover)
            } else {
                None
            };
            let border = if state.focused {
                Some(style.focus)
            } else if state.hovered {
                Some(style.hover_border)
            } else {
                None
            };
            (fill, border, style.text, Weight::MEDIUM)
        }
        ButtonKind::DangerQuiet => {
            let active = state.hovered || state.pressed;
            let fill = active.then_some(if state.pressed {
                style.danger_pressed
            } else {
                style.danger_hover
            });
            let border = if active {
                Some(style.danger_border)
            } else if state.focused {
                Some(style.focus)
            } else {
                None
            };
            let ink = if active {
                style.danger
            } else if state.muted_rest {
                style.muted
            } else {
                style.text
            };
            (fill, border, ink, Weight::MEDIUM)
        }
        ButtonKind::Close => {
            let fill = if state.pressed {
                Some(style.pressed)
            } else if state.hovered {
                Some(style.hover)
            } else {
                None
            };
            let border = if state.focused {
                Some(style.focus)
            } else if state.hovered {
                Some(style.hover_border)
            } else {
                None
            };
            let ink = if state.hovered || state.pressed {
                style.text
            } else {
                style.muted
            };
            (fill, border, ink, Weight::MEDIUM)
        }
    }
}

/// 【截图历史】【按钮绘制】按 bounds、label、icon、kind、state、font_size 与 style 绘制统一按钮，无返回值
pub(super) fn draw_button(
    p: &mut Painter<'_>,
    bounds: Rect,
    label: &str,
    icon: Option<&'static str>,
    kind: ButtonKind,
    state: ButtonState,
    font_size: f32,
    style: &HistoryStyle,
) {
    let (fill, border, ink, weight) = button_colors(kind, state, style);
    if let Some(fill) = fill {
        p.fill_rounded(bounds, BUTTON_RADIUS, fill);
    }
    if let Some(border) = border {
        stroke_rounded(p, bounds, BUTTON_RADIUS, border);
    }
    let text_style = TextStyle::new(font_size, ink).weight(weight);
    let text_width = if label.is_empty() {
        0.0
    } else {
        p.measure_styled(label, text_style)
    };
    let icon_width = if icon.is_some() { ICON_SIZE } else { 0.0 };
    let gap = if icon.is_some() && !label.is_empty() {
        ICON_GAP
    } else {
        0.0
    };
    let content_width = icon_width + gap + text_width;
    let start_x = bounds.left() + (bounds.width() - content_width) * 0.5;
    if let Some(icon) = icon {
        p.icon(
            icon,
            ICON_SIZE,
            start_x,
            bounds.top() + (bounds.height() - ICON_SIZE) * 0.5,
            ink,
        );
    }
    if !label.is_empty()
        && let Some(rect) = Rect::from_xywh(
            start_x + icon_width + gap,
            bounds.top(),
            (text_width + 1.0).max(1.0),
            bounds.height(),
        )
    {
        p.text(rect, label, text_style);
    }
}

/// 【截图历史】【复选框绘制】按 bounds、label、checked、hovered、focused 与 style 绘制开关行，无返回值
pub(super) fn draw_checkbox(
    p: &mut Painter<'_>,
    bounds: Rect,
    label: &str,
    checked: bool,
    hovered: bool,
    focused: bool,
    style: &HistoryStyle,
) {
    let size = 16.0;
    let Some(indicator) = Rect::from_xywh(
        bounds.left() + 2.0,
        bounds.top() + (bounds.height() - size) * 0.5,
        size,
        size,
    ) else {
        return;
    };
    let fill = if checked {
        if hovered {
            style.accent_hover
        } else {
            style.accent
        }
    } else {
        style.card
    };
    let border = if focused {
        style.focus
    } else if hovered || checked {
        style.accent
    } else {
        style.checkbox_border
    };
    surface(p, indicator, 4.5, fill, border);
    if checked {
        p.icon(
            icons::CHECK,
            11.0,
            indicator.left() + (size - 11.0) * 0.5,
            indicator.top() + (size - 11.0) * 0.5,
            style.on_accent,
        );
    }
    let text_left = indicator.right() + 7.0;
    if let Some(rect) = Rect::from_xywh(
        text_left,
        bounds.top(),
        (bounds.right() - text_left).max(1.0),
        bounds.height(),
    ) {
        p.text(
            rect,
            label,
            TextStyle::new(12.0, style.text).weight(Weight::MEDIUM),
        );
    }
}
