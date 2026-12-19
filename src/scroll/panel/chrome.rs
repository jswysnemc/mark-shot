//! 【滚动截图】【卡片与状态头】绘制圆角纸面底板、光晕语义状态点、状态文案与右对齐长度读数

use super::{
    PanelLayout,
    labels::{metric_parts, status_text},
    theme::{PanelStyle, status_tone, stroke_hairline},
};
use crate::{
    renderer::{
        Painter,
        text::{HAlign, TextStyle},
    },
    scroll::session::ScrollSession,
    theme::toolbar::Palette,
    ui::controls,
};
use cosmic_text::Weight;
use tiny_skia::Rect;

const CARD_RADIUS: f32 = 14.0;
const STATUS_SIZE: f32 = 12.0;
const METRIC_SIZE: f32 = 11.5;
const DELTA_SIZE: f32 = 10.5;
const DOT_CENTER_X: f32 = 4.5;
const DOT_RADIUS: f32 = 2.4;
const DOT_HALO_RADIUS: f32 = 4.5;
const TEXT_LEFT: f32 = 15.0;

/// 【滚动截图】【卡片底板】按 layout 与 style 绘制轻柔纵向色差底板和单物理像素边框，无返回值
pub(super) fn draw_card(p: &mut Painter<'_>, layout: &PanelLayout, style: &PanelStyle) {
    p.fill_rounded_gradient(
        layout.rect,
        CARD_RADIUS,
        style.card_top.color(),
        style.card_bottom.color(),
    );
    stroke_hairline(p, layout.rect, CARD_RADIUS, style.card_border);
}

/// 【滚动截图】【状态头部】按 layout、session 与 style 绘制语义圆点、状态文案及长度增量读数，无返回值
pub(super) fn draw_header(
    p: &mut Painter<'_>,
    layout: &PanelLayout,
    session: &ScrollSession,
    style: &PanelStyle,
) {
    let palette = Palette::current();
    let area = layout.status;
    let center_y = area.top() + area.height() * 0.5;
    let tone = status_tone(session, style, &palette);

    // 1. 绘制带柔和光晕的状态圆点，以低饱和外环区分等待、捕获与暂停
    p.fill_circle(
        area.left() + DOT_CENTER_X,
        center_y,
        DOT_HALO_RADIUS,
        tone.with_alpha(40),
    );
    p.fill_circle(area.left() + DOT_CENTER_X, center_y, DOT_RADIUS, tone);

    // 2. 右对齐绘制总长度与拼接增量，总长度受剩余空间约束并保持与状态文案的间距
    let (base, delta) = metric_parts(session);
    let delta_width = delta
        .as_deref()
        .map_or(0.0, |value| p.measure(value, DELTA_SIZE));
    let delta_gap = if delta.is_some() && !base.is_empty() {
        6.0
    } else {
        0.0
    };
    let max_metric_width = (area.width() * 0.58).max(1.0);
    let base_budget = (max_metric_width - delta_width - delta_gap).max(1.0);
    let base = if base.is_empty() {
        base
    } else {
        controls::fit_label(p, &base, METRIC_SIZE, base_budget)
    };
    let base_width = if base.is_empty() {
        0.0
    } else {
        p.measure(&base, METRIC_SIZE)
    };
    let metric_width = (delta_width + delta_gap + base_width).min(area.width());
    let metric_left = area.right() - metric_width;
    if let Some(delta) = delta.as_deref()
        && let Some(rect) = Rect::from_xywh(area.left(), area.top(), area.width(), area.height())
    {
        p.text(
            rect,
            delta,
            TextStyle {
                align: HAlign::Right,
                ..TextStyle::new(DELTA_SIZE, palette.slider_end).weight(Weight::SEMIBOLD)
            },
        );
    }
    if !base.is_empty() {
        let base_right = area.right() - delta_width - delta_gap;
        if let Some(rect) = Rect::from_xywh(
            area.left(),
            area.top(),
            (base_right - area.left()).max(1.0),
            area.height(),
        ) {
            p.text(
                rect,
                &base,
                TextStyle {
                    align: HAlign::Right,
                    ..TextStyle::new(METRIC_SIZE, palette.muted_text).weight(Weight::MEDIUM)
                },
            );
        }
    }

    // 3. 状态文案使用紧凑左边界并按可用宽度截断，避免窄面板下挤压读数
    let status_left = area.left() + TEXT_LEFT;
    let status_right = (metric_left - 10.0).max(status_left + 1.0);
    let status_width = (status_right - status_left).max(1.0);
    let label = controls::fit_label(p, status_text(&session.status), STATUS_SIZE, status_width);
    if let Some(rect) = Rect::from_xywh(status_left, area.top(), status_width, area.height()) {
        p.text(
            rect,
            &label,
            TextStyle::new(STATUS_SIZE, palette.strong_text).weight(Weight::SEMIBOLD),
        );
    }
}
