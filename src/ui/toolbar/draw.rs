//! 【截图工具栏】【面板绘制】复用原版图标、分组细线、握柄和按钮角色

use super::{Orientation, Toolbar, ToolbarButton, ToolbarItem, icons};
use crate::{renderer::Painter, theme::Rgba, types::Finish, ui::panel::UiPanel};
use tiny_skia::{Rect, Stroke};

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

/// 【截图工具栏】【圆角描边】按 rect、radius 和 color 绘制细边，不添加尖角装饰
fn border(p: &mut Painter, rect: Rect, radius: f32, color: Rgba) {
    if let Some(path) =
        crate::renderer::paths::rounded_rect_path(&rect, radius, true, true, true, true)
    {
        p.stroke_path(
            &path,
            color,
            &Stroke {
                width: 1.0,
                ..Stroke::default()
            },
        );
    }
}

/// 【截图工具栏】【内容绘制】将 toolbar 的本地按钮、分组和握柄绘入 p
fn content(p: &mut Painter, toolbar: &Toolbar) {
    let cfg = &crate::config::get().toolbar;
    if !toolbar.window_bar {
        let rect = Rect::from_xywh(0.5, 0.5, toolbar.size.0 - 1.0, toolbar.size.1 - 1.0).unwrap();
        p.fill_rounded(rect, 11.0, cfg.background.get());
        border(p, rect, 11.0, crate::theme::color::border());
    }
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
                1.25,
                crate::theme::toolbar::Palette::current().grip_dot,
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
            let separator = if toolbar.orientation == Orientation::Vertical {
                Rect::from_xywh(
                    cell.left() + (cell.width() - 16.0) / 2.0,
                    cell.top() + (cell.height() - 1.0) / 2.0,
                    16.0,
                    1.0,
                )
            } else {
                Rect::from_xywh(
                    cell.left() + (cell.width() - 1.0) / 2.0,
                    cell.top() + (cell.height() - 16.0) / 2.0,
                    1.0,
                    16.0,
                )
            };
            if let Some(separator) = separator {
                p.fill_rounded(
                    separator,
                    0.0,
                    crate::theme::toolbar::Palette::current().separator,
                );
            }
            continue;
        };
        let disabled = toolbar.disabled.contains(&index);
        let hovered = toolbar.hovered == Some(index) && !disabled;
        let selected = toolbar.selected == Some(index)
            || (toolbar.translating
                && toolbar.button_index(ToolbarButton::Integration(super::Integration::Translate))
                    == Some(index));
        let save = *button == ToolbarButton::SaveAs;
        let copy = *button == ToolbarButton::Finish(Finish::Copy);
        let cancel = *button == ToolbarButton::Cancel;
        let fill = if save {
            Some(if hovered {
                crate::theme::toolbar::Palette::current().primary_top
            } else {
                crate::theme::toolbar::Palette::current().primary_bottom
            })
        } else if hovered && cancel {
            Some(crate::theme::toolbar::Palette::current().danger_hover_fill)
        } else if hovered && copy {
            Some(crate::theme::toolbar::Palette::current().accent_hover_fill)
        } else if hovered {
            Some(crate::theme::toolbar::Palette::current().hover_fill)
        } else if selected {
            Some(crate::theme::toolbar::Palette::current().active_fill)
        } else if copy {
            Some(crate::theme::toolbar::Palette::current().accent_fill)
        } else {
            None
        };
        if let Some(fill) = fill {
            if save {
                p.fill_rounded_gradient(
                    cell,
                    6.0,
                    if hovered {
                        crate::theme::toolbar::Palette::current().primary_border
                    } else {
                        crate::theme::toolbar::Palette::current().primary_top
                    }
                    .into(),
                    fill.into(),
                );
            } else {
                p.fill_rounded(cell, 6.0, fill);
            }
            let edge = if save && hovered {
                crate::theme::toolbar::Palette::current().primary_hover_border
            } else if save {
                crate::theme::toolbar::Palette::current().primary_border
            } else if hovered && cancel {
                crate::theme::toolbar::Palette::current().danger_hover_border
            } else if hovered && copy {
                crate::theme::toolbar::Palette::current().accent_hover_border
            } else if hovered {
                crate::theme::toolbar::Palette::current().hover_border
            } else if selected {
                crate::theme::toolbar::Palette::current().active_border
            } else if copy {
                crate::theme::toolbar::Palette::current().accent_border
            } else {
                fill
            };
            border(p, cell, 6.0, edge);
        }
        let ink = if disabled {
            cfg.icon.get().with_alpha(90)
        } else if save {
            Rgba(255, 255, 255, 255)
        } else if hovered && cancel {
            crate::theme::toolbar::Palette::current().danger_hover_text
        } else if hovered && !copy {
            crate::theme::toolbar::Palette::current().hover_icon
        } else {
            cfg.icon.get()
        };
        // 1. 【简洁工具栏】【分区绘制】主图标与箭头各自居中，分界线与点击范围共用几何
        let cell = if let Some((icon, arrow)) = toolbar.split_cell(index) {
            let (cx, cy) = (
                arrow.x() + arrow.width() * 0.5,
                arrow.y() + arrow.height() * 0.5,
            );
            let line = if toolbar.orientation == Orientation::Vertical {
                Rect::from_xywh(cx - 6.0, arrow.top(), 12.0, 1.0)
            } else {
                Rect::from_xywh(arrow.left(), cy - 6.0, 1.0, 12.0)
            };
            if hovered || selected {
                p.fill_rounded(line.unwrap(), 0.5, ink.with_alpha(80));
            }
            p.icon(
                crate::ui::icons::CHEVRON_DOWN,
                14.0,
                cx - 7.0,
                cy - 7.0,
                if hovered || selected || disabled {
                    ink
                } else {
                    crate::theme::toolbar::Palette::current().muted_text
                },
            );
            icon
        } else {
            cell
        };
        let size = super::metrics::icon()
            .min(cell.width() - 4.0)
            .min(cell.height() - 4.0);
        let icon_rect = Rect::from_xywh(
            cell.left() + (cell.width() - size) / 2.0,
            cell.top() + (cell.height() - size) / 2.0,
            size,
            size,
        )
        .unwrap();
        if toolbar.compact.is_some() && *button == ToolbarButton::Tool(crate::tools::Tool::Marker) {
            crate::features::marker::draw_icon(
                p,
                toolbar.marker_shape,
                icon_rect,
                ink.color(),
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
        p.icon(svg, size, icon_rect.left(), icon_rect.top(), ink);
    }
}
