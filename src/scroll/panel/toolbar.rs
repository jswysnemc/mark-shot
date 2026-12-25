//! 【滚动截图】【操作工具栏】绘制捕获控制与结果操作分组、轻量分隔线、悬停反馈与主色保存按钮

use super::{PanelButton, PanelLayout, theme::PanelStyle};
use crate::{
    renderer::Painter, scroll::session::ScrollSession, theme::toolbar::Palette, ui::icons,
};
use shot_stitch::Axis;

const BUTTON_RADIUS: f32 = 9.0;
const MAX_ICON_SIZE: f32 = 17.0;

/// 【滚动截图】【工具栏绘制】按 session、layout 与交互状态绘制分隔线和六个按钮，无返回值
pub(super) fn draw(
    p: &mut Painter<'_>,
    session: &ScrollSession,
    layout: &PanelLayout,
    hovered: Option<PanelButton>,
    pressed: Option<PanelButton>,
    style: &PanelStyle,
) {
    let palette = Palette::current();
    if let Some(divider) = layout.divider {
        p.fill_rounded(divider, divider.width() * 0.5, style.divider);
    }
    for (button, rect) in &layout.buttons {
        let enabled = is_button_enabled(*button, session);
        let active = enabled && hovered == Some(*button);
        let down = active && pressed == Some(*button);
        let radius = (rect.height() * 0.27).clamp(4.0, BUTTON_RADIUS);
        let tint = if *button == PanelButton::Save {
            draw_save_button(p, *rect, radius, enabled, active, down, palette, style)
        } else {
            draw_ghost_button(
                p, *button, *rect, radius, enabled, active, down, session, palette, style,
            )
        };
        let size = (rect.height() * 0.5).clamp(10.0, MAX_ICON_SIZE);
        p.icon(
            button_icon(*button, session),
            size,
            rect.left() + (rect.width() - size) * 0.5,
            rect.top() + (rect.height() - size) * 0.5,
            tint,
        );
    }
}

/// 【滚动截图】【保存按钮】按 rect、radius、enabled、active、down、palette 与 style 绘制主色或禁用底板，返回图标前景色
#[allow(clippy::too_many_arguments)]
fn draw_save_button(
    p: &mut Painter<'_>,
    rect: tiny_skia::Rect,
    radius: f32,
    enabled: bool,
    active: bool,
    down: bool,
    palette: Palette,
    style: &PanelStyle,
) -> crate::theme::Rgba {
    if !enabled {
        p.fill_rounded(rect, radius, style.save_disabled_fill);
        return style.save_disabled_icon;
    }
    let fill = if down {
        palette.primary_bottom
    } else if active {
        palette.primary_hover_top
    } else {
        palette.primary_top
    };
    p.fill_rounded(rect, radius, fill);
    palette.primary_text
}

/// 【滚动截图】【轻量按钮】按 button、rect、radius、启用悬停按下状态、session、palette 与 style 绘制轻量底板，返回图标前景色
#[allow(clippy::too_many_arguments)]
fn draw_ghost_button(
    p: &mut Painter<'_>,
    button: PanelButton,
    rect: tiny_skia::Rect,
    radius: f32,
    enabled: bool,
    active: bool,
    down: bool,
    session: &ScrollSession,
    palette: Palette,
    style: &PanelStyle,
) -> crate::theme::Rgba {
    if !enabled {
        return palette.muted_text.with_alpha(105);
    }
    let (fill, tint) = if button == PanelButton::Cancel && (active || down) {
        let fill = if down {
            style.cancel_pressed_fill
        } else {
            palette.danger_hover_fill
        };
        (Some(fill), palette.danger_hover_text)
    } else if button == PanelButton::TogglePause && session.paused {
        let fill = if active || down {
            palette.accent_hover_fill
        } else {
            palette.active_fill
        };
        (Some(fill), palette.slider_end)
    } else if down {
        (Some(style.ghost_pressed), palette.text)
    } else if active {
        (Some(palette.control_hover_fill), palette.text)
    } else {
        (None, palette.text)
    };
    if let Some(fill) = fill {
        p.fill_rounded(rect, radius, fill);
    }
    tint
}

/// 【滚动截图】【按钮启用】按 button 和 session 返回操作可用状态，结果操作需要至少一帧
pub fn is_button_enabled(button: PanelButton, session: &ScrollSession) -> bool {
    match button {
        PanelButton::Annotate | PanelButton::Save | PanelButton::Copy => session.frame_count > 0,
        PanelButton::ToggleAxis | PanelButton::TogglePause | PanelButton::Cancel => true,
    }
}

/// 【滚动截图】【按钮图标】按 button 和 session 返回项目内 SVG 图标，无分配
pub fn button_icon(button: PanelButton, session: &ScrollSession) -> &'static str {
    match button {
        PanelButton::ToggleAxis => {
            if session.axis() == Axis::Vertical {
                icons::SCROLL
            } else {
                icons::SCROLL_HORIZONTAL
            }
        }
        PanelButton::TogglePause => {
            if session.paused {
                icons::SCROLL_RESUME
            } else {
                icons::SCROLL_PAUSE
            }
        }
        PanelButton::Annotate => icons::PEN,
        PanelButton::Save => icons::SAVE,
        PanelButton::Copy => icons::COPY,
        PanelButton::Cancel => icons::CLOSE,
    }
}
