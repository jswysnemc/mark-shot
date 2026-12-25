//! 【截图工具栏】【面板绘制】统一绘制外框、握柄、分隔线、按钮外观与主图标及下拉箭头

use super::{
    Orientation, Toolbar, ToolbarButton, ToolbarItem, button,
    button::{ButtonFill, CARET_SIZE},
    icons,
};
use crate::{
    renderer::{Painter, paths::rounded_rect_path},
    theme::{Rgba, toolbar::Palette},
    ui::{menu_style::MenuStyle, panel::UiPanel},
};
use tiny_skia::{Rect, Stroke};

const PANEL_RADIUS: f32 = 11.0;
const BORDER_WIDTH: f32 = 1.0;
const GRIP_DOT_RADIUS: f32 = 1.2;
const SEPARATOR_LENGTH: f32 = 16.0;

/// 【截图工具栏】【缓存绘制】将 toolbar 绘入 p；只在外观或缓冲尺寸变化时重建缓存
pub fn draw_toolbar(p: &mut Painter, toolbar: &mut Toolbar) {
    let Some(rect) = toolbar.rect() else { return };
    let mut cache = toolbar.toolbar_pixmap.take();
    let look = toolbar.look();
    let redraw = toolbar.drawn_look.as_ref() != Some(&look);
    if toolbar.window_bar {
        p.panel_unframed(
            &mut cache,
            (rect.left(), rect.top()),
            toolbar.size,
            toolbar.opacity,
            redraw,
            |p| content(p, toolbar),
        );
    } else {
        p.panel(
            &mut cache,
            (rect.left(), rect.top()),
            toolbar.size,
            toolbar.opacity,
            redraw,
            |p| content(p, toolbar),
        );
    }
    toolbar.toolbar_pixmap = cache;
    toolbar.drawn_look = Some(look);
}

/// 【截图工具栏】【圆角描边】按 rect、radius 和 color 绘制圆角轮廓，不添加尖角装饰
fn stroke_outline(p: &mut Painter<'_>, rect: Rect, radius: f32, color: Rgba) {
    if let Some(path) = rounded_rect_path(&rect, radius, true, true, true, true) {
        p.stroke_path(
            &path,
            color,
            &Stroke {
                width: BORDER_WIDTH,
                ..Default::default()
            },
        );
    }
}

/// 【截图工具栏】【按钮描边】按 cell、radius 和 color 在单元格内侧绘制单像素边框，保持边缘锐利
fn stroke_button_border(p: &mut Painter<'_>, cell: Rect, radius: f32, color: Rgba) {
    let Some(border_rect) = Rect::from_xywh(
        cell.left() + 0.5,
        cell.top() + 0.5,
        (cell.width() - 1.0).max(0.1),
        (cell.height() - 1.0).max(0.1),
    ) else {
        return;
    };
    stroke_outline(p, border_rect, (radius - 0.5).max(0.0), color);
}

/// 【截图工具栏】【内容绘制】将 toolbar 的本地背景、握柄、分隔线与按钮绘入 p
fn content(p: &mut Painter<'_>, toolbar: &Toolbar) {
    let cfg = &crate::config::get().toolbar;
    let menu = MenuStyle::current();
    let palette = Palette::current();
    if !toolbar.window_bar {
        let rect = Rect::from_xywh(0.5, 0.5, toolbar.size.0 - 1.0, toolbar.size.1 - 1.0).unwrap();
        p.fill_rounded(rect, PANEL_RADIUS, cfg.background.get());
        stroke_outline(p, rect, PANEL_RADIUS, crate::theme::color::border());
    }

    // 1. 握柄沿用双列六点布局，保持轻量拖动提示
    let grip = toolbar.grip();
    for row in 0..3 {
        for column in 0..2 {
            let (dx, dy) = (column as f32 * 4.0 - 2.0, row as f32 * 4.0 - 4.0);
            let (dx, dy) = if toolbar.orientation == Orientation::Vertical {
                (dy, dx)
            } else {
                (dx, dy)
            };
            p.fill_circle(
                grip.left() + grip.width() / 2.0 + dx,
                grip.top() + grip.height() / 2.0 + dy,
                GRIP_DOT_RADIUS,
                palette.grip_dot,
            );
        }
    }

    for (index, item) in toolbar.items.iter().enumerate() {
        let Some(cell) = toolbar.cell(index) else {
            continue;
        };
        let ToolbarItem::Button(button) = item else {
            if toolbar.compact.is_some()
                && (cell.x() == toolbar.margin() && toolbar.orientation == Orientation::Horizontal
                    || cell.y() == toolbar.margin() && toolbar.orientation == Orientation::Vertical)
            {
                continue;
            }
            // 2. 分隔线使用与菜单一致的低对比色和圆角端点
            let separator = if toolbar.orientation == Orientation::Vertical {
                Rect::from_xywh(
                    cell.left() + (cell.width() - SEPARATOR_LENGTH) / 2.0,
                    cell.top() + (cell.height() - 1.0) / 2.0,
                    SEPARATOR_LENGTH,
                    1.0,
                )
            } else {
                Rect::from_xywh(
                    cell.left() + (cell.width() - 1.0) / 2.0,
                    cell.top() + (cell.height() - SEPARATOR_LENGTH) / 2.0,
                    1.0,
                    SEPARATOR_LENGTH,
                )
            };
            if let Some(separator) = separator {
                let color = crate::theme::matugen()
                    .toolbar
                    .separator
                    .unwrap_or(menu.separator);
                p.fill_rounded(separator, 0.5, color);
            }
            continue;
        };

        // 3. 按角色与交互状态解析按钮底板、描边、主图标和下拉箭头颜色
        let disabled = toolbar.disabled.contains(&index);
        let hovered = toolbar.hovered == Some(index) && !disabled;
        let selected = toolbar.selected == Some(index)
            || (toolbar.translating
                && toolbar.button_index(ToolbarButton::Integration(super::Integration::Translate))
                    == Some(index));
        let visual = button::visual(*button, disabled, hovered, selected, cfg.icon.get());
        let radius = button::radius(cell);
        if let Some(fill) = visual.fill {
            match fill {
                ButtonFill::Solid(color) => p.fill_rounded(cell, radius, color),
                ButtonFill::Gradient(top, bottom) => {
                    p.fill_rounded_gradient(cell, radius, top.color(), bottom.color());
                }
            }
        }
        if let Some(border) = visual.border {
            stroke_button_border(p, cell, radius, border);
        }

        // 4. 下拉按钮将主图标与箭头各自居中，无需内部竖线分隔
        let icon_cell = if let Some((icon_cell, arrow)) = toolbar.split_cell(index) {
            let (cx, cy) = (
                arrow.x() + arrow.width() * 0.5,
                arrow.y() + arrow.height() * 0.5,
            );
            p.icon(
                crate::ui::icons::CHEVRON_DOWN,
                CARET_SIZE,
                cx - CARET_SIZE * 0.5,
                cy - CARET_SIZE * 0.5,
                visual.caret,
            );
            icon_cell
        } else {
            cell
        };
        let size = super::metrics::icon()
            .min(icon_cell.width() - 4.0)
            .min(icon_cell.height() - 4.0)
            .max(1.0);
        let Some(icon_rect) = Rect::from_xywh(
            icon_cell.left() + (icon_cell.width() - size) / 2.0,
            icon_cell.top() + (icon_cell.height() - size) / 2.0,
            size,
            size,
        ) else {
            continue;
        };
        if toolbar.compact.is_some() && *button == ToolbarButton::Tool(crate::tools::Tool::Marker) {
            crate::features::marker::draw_icon(
                p,
                toolbar.marker_shape,
                icon_rect,
                visual.ink.color(),
                toolbar.marker_filled,
            );
            continue;
        }
        let svg = if toolbar.compact.is_some()
            && *button == ToolbarButton::Tool(crate::tools::Tool::Redact)
        {
            super::filter_menu::icon(toolbar.filter_mode)
        } else {
            icons::icon(*button)
        };
        p.icon(svg, size, icon_rect.left(), icon_rect.top(), visual.ink);
    }
}
