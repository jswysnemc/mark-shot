//! 【文字识别】【公式绘制】绘制公式页标题栏、多公式切换条、Unicode 可读预览条与 LaTeX 源码编辑框

use tiny_skia::{Pixmap, Rect};

use super::{
    formula::preview_unicode,
    formula_view::FormulaBodyLayout,
    layout::Control,
    titlebar_draw::{self, DrawState},
    window::ResultWindow,
};
use crate::{
    renderer::{Painter, text::TextStyle},
    theme::Rgba,
    ui::controls,
};

/// 【文字识别】【公式表头绘制】在 painter 上绘制“公式”标题、公式数量统计与右侧复制格式按钮
pub(super) fn draw_header(
    layout: &super::layout::Layout,
    language: crate::ui::language::Language,
    formula_count: Option<usize>,
    copy_label: &str,
    buttons: &DrawState,
    painter: &mut Painter<'_>,
) {
    let colors = super::palette::Palette::current();
    painter.clipped(Some(layout.formula_header.title), |painter| {
        painter.text(
            layout.formula_header.title,
            language.text("Formula"),
            TextStyle::new(13.0, colors.text).weight(cosmic_text::Weight(600)),
        );
    });
    if let Some(count_num) = formula_count {
        let count = count_num.to_string();
        let summary = if count_num == 1 {
            language.text("1 formula").to_owned()
        } else {
            language.format("%1 formulas", &[&count])
        };
        painter.clipped(Some(layout.formula_header.summary), |painter| {
            painter.text(
                layout.formula_header.summary,
                &summary,
                TextStyle::new(12.0, colors.muted),
            );
        });
    }
    titlebar_draw::button(
        painter,
        buttons,
        Control::FormulaCopy,
        layout.formula_copy,
        copy_label,
        None,
        13.0,
    );
}

/// 【文字识别】【公式主体绘制】绘制多公式切换条、Unicode 预览条与可编辑 LaTeX 源码区
pub(super) fn draw_body(state: &mut ResultWindow, canvas: &mut Pixmap, scale: f32, focused: bool) {
    let Some(formula) = state.formula.as_mut() else {
        return;
    };
    let colors = super::palette::Palette::current();
    let body = state.layout.table_body;
    let layout = FormulaBodyLayout::new(body, formula.count());
    let preview_text = preview_unicode(&formula.editor.text());
    crate::fonts::ocr_ui::ensure_text(&mut state.fonts, &preview_text);

    // 1. 【文字识别】【公式主体绘制】绘制切换按钮、预览圆角卡片与源码编辑框外框
    {
        let mut painter = Painter::new(canvas)
            .with_scale(scale)
            .with_text(&mut state.fonts, &mut state.cache);

        for (idx, pill) in &layout.pills {
            let active = *idx == formula.selected;
            let hovered = formula.hovered_pill == Some(*idx);
            let fill = if active {
                colors.selected_segment
            } else if hovered {
                colors.alternate
            } else {
                colors.segment
            };
            let ink = if active || hovered {
                colors.text
            } else {
                colors.muted
            };
            controls::frame(&mut painter, *pill, fill, colors.border, 6.0);
            painter.text(
                *pill,
                &format!("#{}", idx + 1),
                TextStyle::new(12.0, ink).center(),
            );
        }

        controls::frame(
            &mut painter,
            layout.preview,
            colors.alternate,
            colors.border,
            6.0,
        );
        let preview_inner = Rect::from_xywh(
            layout.preview.x() + 8.0,
            layout.preview.y() + 4.0,
            (layout.preview.width() - 16.0).max(1.0),
            (layout.preview.height() - 8.0).max(1.0),
        )
        .unwrap();
        let fitted = controls::fit_label(&mut painter, &preview_text, 13.0, preview_inner.width());
        painter.clipped(Some(preview_inner), |painter| {
            painter.text(preview_inner, &fitted, TextStyle::new(13.0, colors.text));
        });

        let border = if focused {
            colors.accent
        } else {
            colors.border
        };
        controls::frame(
            &mut painter,
            layout.editor_frame,
            Rgba(0, 0, 0, 0),
            border,
            6.0,
        );
    }

    // 2. 【文字识别】【公式主体绘制】渲染可编辑 LaTeX 源码编辑器
    formula.editor.draw(
        &mut state.fonts,
        &mut state.cache,
        canvas,
        layout.editor,
        scale,
        focused,
    );
}
