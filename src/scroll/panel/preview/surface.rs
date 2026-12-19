//! 【滚动截图】【预览表面】绘制圆角舞台、全景轨道与未入帧骨架占位，替代平色灰槽

use super::super::theme::{PanelStyle, surface};
use crate::{renderer::Painter, theme::Rgba};
use tiny_skia::Rect;

pub(super) const SLOT_RADIUS: f32 = 6.0;
const STAGE_RADIUS: f32 = 10.0;
const SKELETON_BAR_HEIGHT: f32 = 5.0;
const RAIL_BAR_HEIGHT: f32 = 4.0;

/// 【滚动截图】【舞台表面】按 area 与 style 绘制圆角舞台底板和发丝边框，无返回值
pub(super) fn draw_stage(p: &mut Painter<'_>, area: Rect, style: &PanelStyle) {
    surface(p, area, STAGE_RADIUS, style.stage_fill, style.stage_border);
}

/// 【滚动截图】【轨道表面】按 overview 与 style 绘制全景轨道底板和发丝边框，无返回值
pub(super) fn draw_rail(p: &mut Painter<'_>, overview: Option<Rect>, style: &PanelStyle) {
    if let Some(rail) = overview {
        surface(p, rail, SLOT_RADIUS, style.rail_fill, style.rail_border);
    }
}

/// 【滚动截图】【空态占位】按 detail、overview 与 style 绘制轻量骨架行，无返回值
pub(super) fn draw_placeholder(
    p: &mut Painter<'_>,
    detail: Rect,
    overview: Option<Rect>,
    style: &PanelStyle,
) {
    surface(p, detail, SLOT_RADIUS, style.well_fill, style.well_border);
    draw_detail_skeleton(p, detail, style.skeleton);
    if let Some(rail) = overview {
        surface(p, rail, SLOT_RADIUS, style.rail_fill, style.rail_border);
        draw_rail_skeleton(p, rail, style.skeleton);
    }
}

/// 【滚动截图】【细节骨架】按 detail 与 color 绘制居中三行骨架条，空间不足时收敛为单行，无返回值
fn draw_detail_skeleton(p: &mut Painter<'_>, detail: Rect, color: Rgba) {
    let pad = (detail.width() * 0.12).clamp(12.0, 24.0);
    let width = detail.width() - pad * 2.0;
    if width < 24.0 {
        return;
    }
    let patterns = [0.58, 0.84, 0.46];
    let gap = 8.0;
    let total_height =
        SKELETON_BAR_HEIGHT * patterns.len() as f32 + gap * (patterns.len() - 1) as f32;
    if detail.height() < total_height + 12.0 {
        let width = (width * 0.62).max(8.0);
        if let Some(rect) = Rect::from_xywh(
            detail.left() + (detail.width() - width) * 0.5,
            detail.top() + (detail.height() - SKELETON_BAR_HEIGHT) * 0.5,
            width,
            SKELETON_BAR_HEIGHT,
        ) {
            p.fill_rounded(rect, SKELETON_BAR_HEIGHT * 0.5, color);
        }
        return;
    }
    let mut y = detail.top() + (detail.height() - total_height) * 0.5;
    for fraction in patterns {
        let width = (width * fraction).max(8.0);
        if let Some(rect) = Rect::from_xywh(detail.left() + pad, y, width, SKELETON_BAR_HEIGHT) {
            p.fill_rounded(rect, SKELETON_BAR_HEIGHT * 0.5, color);
        }
        y += SKELETON_BAR_HEIGHT + gap;
    }
}

/// 【滚动截图】【轨道骨架】按 rail 与 color 绘制居中迷你骨架条，横向轨道自动收敛为两行，无返回值
fn draw_rail_skeleton(p: &mut Painter<'_>, rail: Rect, color: Rgba) {
    let pad = (rail.width() * 0.18).clamp(5.0, 10.0);
    let width = rail.width() - pad * 2.0;
    if width < 8.0 || rail.height() < 14.0 {
        return;
    }
    let patterns = [0.62, 0.86, 0.48, 0.76, 0.54];
    let gap = 6.0;
    let max_rows = ((rail.height() - 8.0 + gap) / (RAIL_BAR_HEIGHT + gap))
        .floor()
        .max(1.0) as usize;
    let requested_rows = if rail.width() > rail.height() * 2.5 {
        2
    } else {
        patterns.len()
    };
    let rows = requested_rows.min(max_rows).max(1);
    let total_height = RAIL_BAR_HEIGHT * rows as f32 + gap * rows.saturating_sub(1) as f32;
    let mut y = rail.top() + (rail.height() - total_height) * 0.5;
    for fraction in patterns.into_iter().take(rows) {
        let width = (width * fraction).max(4.0);
        if let Some(rect) = Rect::from_xywh(rail.left() + pad, y, width, RAIL_BAR_HEIGHT) {
            p.fill_rounded(rect, RAIL_BAR_HEIGHT * 0.5, color);
        }
        y += RAIL_BAR_HEIGHT + gap;
    }
}
