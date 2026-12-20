//! 【截图历史】【记录绘制】绘制圆角缩略图、日期尺寸两行与选中/悬停圆角行，独立裁切列表

use super::{
    chrome, image, layout::rect, text, theme::HistoryStyle, widgets, window::HistoryWindow,
};
use crate::{
    renderer::{Painter, text::TextStyle},
    ui::{controls, language::Language},
};
use cosmic_text::Weight;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

const SCROLLBAR_SPACE: f32 = 8.0;
const THUMB_WIDTH: f32 = 46.0;
const THUMB_HEIGHT: f32 = 32.0;
const THUMB_X: f32 = 8.0;
const TEXT_X: f32 = 64.0;
const ROW_RADIUS: f32 = 8.0;
const THUMB_RADIUS: f32 = 6.0;

/// 【截图历史】【列表绘制】将 state 的可见行绘制到 canvas，scale 为设备比例，临时视口保证末行不覆盖页脚
pub(super) fn draw(state: &mut HistoryWindow, canvas: &mut Pixmap, scale: f32) {
    let viewport = state.layout.list_view();
    let Some(mut list) = Pixmap::new(
        (viewport.width() * scale).ceil().max(1.0) as u32,
        (viewport.height() * scale).ceil().max(1.0) as u32,
    ) else {
        return;
    };
    let scrollbar = state.scrollbar();
    let width = viewport.width()
        - if scrollbar.is_some() {
            SCROLLBAR_SPACE
        } else {
            0.0
        };
    let rows = state.layout.rows();
    let style = HistoryStyle::current();
    let language = Language::current();
    {
        let mut painter = Painter::new(&mut list)
            .with_scale(scale)
            .with_text(&mut state.fonts, &mut state.cache);
        if language == Language::Chinese {
            painter.ensure_ui_text("月日");
        }
        for (row, index) in state
            .model
            .visible
            .iter()
            .skip(state.model.scroll)
            .take(rows)
            .enumerate()
        {
            let entry = &state.model.entries[*index];
            let bounds = chrome::row_rect(row, width);
            let selected = state.model.selected.as_deref() == Some(&entry.name);
            if selected {
                widgets::surface(
                    &mut painter,
                    bounds,
                    ROW_RADIUS,
                    style.selected,
                    style.selected_border,
                );
            } else if state.hovered_row == Some(state.model.scroll + row) {
                painter.fill_rounded(bounds, ROW_RADIUS, style.hover);
            }
            let thumb = rect(
                THUMB_X,
                row as f32 * super::layout::ROW + (super::layout::ROW - THUMB_HEIGHT) * 0.5,
                THUMB_WIDTH,
                THUMB_HEIGHT,
            );
            widgets::surface(
                &mut painter,
                thumb,
                THUMB_RADIUS,
                style.well,
                style.well_border,
            );
            let title = text::timestamp(entry.created, language);
            let size = format!("{} × {}", entry.width, entry.height);
            let text_width = (bounds.right() - 10.0 - TEXT_X).max(1.0);
            let title = controls::fit_label(&mut painter, &title, 12.0, text_width);
            painter.text(
                rect(TEXT_X, bounds.y() + 5.0, text_width, 16.0),
                &title,
                TextStyle::new(12.0, style.text).weight(Weight::MEDIUM),
            );
            let size = controls::fit_label(&mut painter, &size, 11.0, text_width);
            painter.text(
                rect(TEXT_X, bounds.y() + 21.0, text_width, 14.0),
                &size,
                TextStyle::new(11.0, style.muted),
            );
        }
        if let Some(bar) = scrollbar {
            painter.fill_rounded(
                rect(
                    bar.handle.x() - viewport.x(),
                    bar.handle.y() - viewport.y(),
                    bar.handle.width(),
                    bar.handle.height(),
                ),
                3.0,
                style.scrollbar,
            );
        }
    }
    // 1. 缩略图在文字与占位底座之后合成，以圆角蒙版覆盖占位底板
    for (row, index) in state
        .model
        .visible
        .iter()
        .skip(state.model.scroll)
        .take(rows)
        .enumerate()
    {
        let entry = &state.model.entries[*index];
        if let Some(thumbnail) = state.model.thumbnail(&entry.name) {
            let thumb = rect(
                THUMB_X,
                row as f32 * super::layout::ROW + (super::layout::ROW - THUMB_HEIGHT) * 0.5,
                THUMB_WIDTH,
                THUMB_HEIGHT,
            );
            image::rounded(&mut list, thumbnail, thumb, scale, THUMB_RADIUS);
        }
    }
    canvas.draw_pixmap(
        (viewport.x() * scale).round() as i32,
        (viewport.y() * scale).round() as i32,
        list.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}
