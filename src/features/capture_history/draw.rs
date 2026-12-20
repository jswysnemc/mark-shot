//! 【截图历史】【窗口绘制】组合卡片底板、空态占位、预览圆角图像与列表内容

use super::{chrome, image, list_draw, text, theme::HistoryStyle, widgets, window::HistoryWindow};
use crate::{
    renderer::{Painter, text::TextStyle},
    ui::{fonts::UiFonts, language::Language},
};
use cosmic_text::{SwashCache, Weight};
use tiny_skia::{LineCap, LineJoin, PathBuilder, Pixmap, Rect, Stroke};

const CARD_RADIUS: f32 = 12.0;
const WELL_PADDING: f32 = 10.0;
const WELL_RADIUS: f32 = 9.0;
const PREVIEW_PADDING: f32 = 14.0;
const PREVIEW_IMAGE_RADIUS: f32 = 8.0;

/// 【截图历史】【卡片底板】按 canvas、bounds、scale 与 style 绘制圆角卡片和发丝边框，无返回值
fn card(canvas: &mut Pixmap, bounds: Rect, scale: f32, style: &HistoryStyle) {
    let mut painter = Painter::new(canvas).with_scale(scale);
    widgets::surface(
        &mut painter,
        bounds,
        CARD_RADIUS,
        style.card,
        style.card_border,
    );
}

/// 【截图历史】【历史绘制】按 state 与 scale 绘制 canvas；只读取已有缓存，不初始化 OCR 或执行磁盘读取
pub(super) fn draw(state: &mut HistoryWindow, canvas: &mut Pixmap, scale: f32) {
    let style = HistoryStyle::current();
    canvas.fill(style.window.color());
    card(canvas, state.layout.list, scale, &style);
    card(canvas, state.layout.preview, scale, &style);
    chrome::draw(state, canvas, scale);
    list_draw::draw(state, canvas, scale);
    draw_preview(state, canvas, scale, &style);
}

/// 【截图历史】【预览区域】按 state、canvas、scale 与 style 绘制内嵌预览底板、圆角图像或空态说明，无返回值
fn draw_preview(state: &mut HistoryWindow, canvas: &mut Pixmap, scale: f32, style: &HistoryStyle) {
    let preview = state.layout.preview;
    let padding = WELL_PADDING
        .min((preview.width() - 2.0) * 0.5)
        .min((preview.height() - 2.0) * 0.5)
        .max(0.0);
    let Some(well) = Rect::from_xywh(
        preview.x() + padding,
        preview.y() + padding,
        (preview.width() - padding * 2.0).max(1.0),
        (preview.height() - padding * 2.0).max(1.0),
    ) else {
        return;
    };
    {
        let mut painter = Painter::new(canvas).with_scale(scale);
        widgets::surface(
            &mut painter,
            well,
            WELL_RADIUS,
            style.well,
            style.well_border,
        );
    }
    let inner = Rect::from_xywh(
        well.x() + PREVIEW_PADDING,
        well.y() + PREVIEW_PADDING,
        (well.width() - PREVIEW_PADDING * 2.0).max(1.0),
        (well.height() - PREVIEW_PADDING * 2.0).max(1.0),
    )
    .unwrap_or(well);
    if let Some(entry) = state.model.selected()
        && let Some(preview) = state.model.preview(&entry.name)
    {
        if let Some(draw) = image::rounded(canvas, preview, inner, scale, PREVIEW_IMAGE_RADIUS) {
            let mut painter = Painter::new(canvas).with_scale(scale);
            widgets::stroke_rounded(
                &mut painter,
                draw,
                PREVIEW_IMAGE_RADIUS,
                style.preview_image_border,
            );
        }
        return;
    }
    let language = Language::current();
    let (title, hint) = if state.model.entries.is_empty() {
        (
            text::preview_empty_title(language).to_string(),
            Some(text::preview_empty_hint(state.settings.enabled, language)),
        )
    } else if state
        .model
        .selected()
        .is_some_and(|entry| state.model.failed.contains(&entry.name))
    {
        (
            text::preview_unavailable_title(language).to_string(),
            Some(text::preview_unavailable_hint(language)),
        )
    } else {
        (text::preview_loading(language).to_string(), None)
    };
    draw_placeholder(
        canvas,
        inner,
        scale,
        &title,
        hint,
        &mut state.fonts,
        &mut state.cache,
        style,
    );
}

/// 【截图历史】【空态占位】按 inner、scale、title、hint 与 style 绘制线框图片图标和说明文字，无返回值
#[allow(clippy::too_many_arguments)]
fn draw_placeholder(
    canvas: &mut Pixmap,
    inner: Rect,
    scale: f32,
    title: &str,
    hint: Option<&str>,
    fonts: &mut UiFonts,
    cache: &mut SwashCache,
    style: &HistoryStyle,
) {
    let mut painter = Painter::new(canvas)
        .with_scale(scale)
        .with_text(fonts, cache);
    painter.ensure_ui_text(title);
    if let Some(hint) = hint {
        painter.ensure_ui_text(hint);
    }
    let cx = inner.x() + inner.width() * 0.5;
    let cy = inner.y() + inner.height() * 0.5;
    let icon_top = cy - 38.0;
    // 1. 简化图片线框作为占位图示，采用低对比描边避免抢占文字层级
    let ink = style.muted.with_alpha(105);
    if let Some(frame) = Rect::from_xywh(cx - 25.0, icon_top, 50.0, 38.0) {
        widgets::stroke_rounded(&mut painter, frame, 8.0, ink);
        painter.fill_circle(cx - 10.0, icon_top + 12.0, 3.2, ink);
        let mut path = PathBuilder::new();
        path.move_to(cx - 15.0, icon_top + 29.0);
        path.line_to(cx - 4.0, icon_top + 17.0);
        path.line_to(cx + 4.0, icon_top + 25.0);
        path.line_to(cx + 10.0, icon_top + 19.0);
        path.line_to(cx + 18.0, icon_top + 29.0);
        if let Some(path) = path.finish() {
            painter.stroke_path(
                &path,
                ink,
                &Stroke {
                    width: 1.6,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..Default::default()
                },
            );
        }
    }
    let title_y = icon_top + 50.0;
    if let Some(area) = Rect::from_xywh(inner.x(), title_y, inner.width(), 18.0) {
        painter.text(
            area,
            title,
            TextStyle::new(13.0, style.text)
                .weight(Weight::SEMIBOLD)
                .center(),
        );
    }
    if let Some(hint) = hint
        && let Some(area) = Rect::from_xywh(inner.x(), title_y + 21.0, inner.width(), 16.0)
    {
        painter.text(area, hint, TextStyle::new(11.5, style.muted).center());
    }
}
