//! 【翻译设置】【原生绘制】服务卡片、分组参数与原生编辑器沿用真实配置和异步目录

use super::super::{widgets, window::Preferences};
use super::{
    fields::{Field, SERVICES},
    layout::{Hit, Layout, rect},
    state::FieldEditor,
};
use crate::{
    renderer::{Painter, text::TextStyle},
    theme::{Rgba, window::Palette},
    translation::request_options,
    ui::controls,
};
use cosmic_text::{Attrs, Buffer, Metrics, Shaping, Wrap};
use tiny_skia::Pixmap;

const EXTRA_PLACEHOLDER: &str = "{\n  \"temperature\": 0,\n  \"reasoning_effort\": \"off\"\n}";
const USER_PROMPT_PLACEHOLDER_ZH: &str =
    "留空使用内置 ID JSON；自定义例：\nTranslate to {{to}} and return JSON:\n{{segments}}";
const USER_PROMPT_PLACEHOLDER_EN: &str = "Leave empty for built-in ID JSON; example:\nTranslate to {{to}} and return JSON:\n{{segments}}";

/// 【翻译设置】【多行预览】按 text、width 和 fonts 返回按字符换行的只读字形缓冲
fn shape_preview(text: &str, width: f32, fonts: &mut crate::ui::fonts::UiFonts) -> Buffer {
    shape_text(text, width, 12.0, 18.0, fonts)
}

/// 【翻译设置】【通用排版】按字号与行高创建只读换行字形缓冲
fn shape_text(
    text: &str,
    width: f32,
    size: f32,
    line_height: f32,
    fonts: &mut crate::ui::fonts::UiFonts,
) -> Buffer {
    fonts.ensure_text(text);
    let mut buffer = Buffer::new(fonts, Metrics::new(size, line_height));
    buffer.set_size(Some(width.max(1.0)), None);
    buffer.set_wrap(Wrap::WordOrGlyph);
    buffer.set_text(
        text,
        &Attrs::new().family(cosmic_text::Family::SansSerif),
        Shaping::Advanced,
        None,
    );
    buffer.shape_until_scroll(fonts, false);
    buffer
}

/// 【翻译设置】【提示图标】按 row 和 chinese 返回标题右侧 ⓘ 图标矩形（仅悬浮该图标才触发提示）
pub(super) fn info_icon_rect(
    row: &super::layout::Row,
    chinese: bool,
    fonts: &mut crate::ui::fonts::UiFonts,
) -> tiny_skia::Rect {
    let (title, _) = row.field.caption(chinese);
    fonts.ensure_text(title);
    let width = crate::renderer::text::measure_line_width(title, 12.0, fonts);
    let left =
        (row.label.left() + width + 6.0).min((row.label.right() - 16.0).max(row.label.left()));
    rect(left, row.label.top() + 2.0, 16.0, 16.0)
}

/// 【翻译设置】【图标命中】按 layout、point、chinese 和 fonts 返回指针命中的 ⓘ 图标字段
pub(super) fn hovered_info(
    layout: &Layout,
    point: (f64, f64),
    chinese: bool,
    fonts: &mut crate::ui::fonts::UiFonts,
) -> Option<Field> {
    if !super::super::window::contains(layout.viewport, point) {
        return None;
    }
    for row in &layout.rows {
        if row.field.tooltip(chinese).is_none() {
            continue;
        }
        let icon = info_icon_rect(row, chinese, fonts);
        let pad = 3.0;
        if point.0 >= f64::from(icon.left() - pad)
            && point.0 <= f64::from(icon.right() + pad)
            && point.1 >= f64::from(icon.top() - pad)
            && point.1 <= f64::from(icon.bottom() + pad)
        {
            return Some(row.field);
        }
    }
    None
}

/// 【翻译设置】【页面绘制】将 state 按 scale 绘入 canvas；密钥默认遮蔽，滚动内容不覆盖导航和状态栏
pub(in crate::features::preferences) fn draw(
    state: &mut Preferences,
    canvas: &mut Pixmap,
    scale: f32,
) {
    let layout = Layout::new(state);
    let chinese = state.chinese();
    let palette = Palette::current();
    let hover = layout.hit(state.pointer);
    let hover_info = hovered_info(&layout, state.pointer, chinese, &mut state.fonts);
    let hover_tip = hover_info.and_then(|field| field.tooltip(chinese).map(|text| (field, text)));
    let expanded = state.dropdown.as_ref().map(|menu| menu.target);
    let values = state
        .translation
        .fields()
        .into_iter()
        .map(|field| {
            let value = state.translation.value(field);
            let text = if field.secret() && !value.as_str().unwrap_or_default().is_empty() {
                "••••••••".into()
            } else {
                value
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| value.to_string())
            };
            let text = if field == Field::Target {
                let language = if chinese {
                    crate::translation::language::UiLanguage::Chinese
                } else {
                    crate::translation::language::UiLanguage::English
                };
                let canonical = crate::translation::language::canonical(&text);
                let stable = crate::translation::language::OPTIONS
                    .iter()
                    .find(|option| {
                        canonical.is_some()
                            && crate::translation::language::canonical(option) == canonical
                    })
                    .copied()
                    .unwrap_or(&text);
                crate::translation::language::display_for(stable, language).to_owned()
            } else {
                text
            };
            (field, text)
        })
        .collect::<Vec<_>>();
    let model = values
        .iter()
        .find(|(field, _)| *field == Field::Model)
        .map(|(_, text)| text.as_str());
    let target = values
        .iter()
        .find(|(field, _)| *field == Field::Target)
        .map_or("", |(_, text)| text.as_str());
    let source_text = state.translation.preview.source.text(target);
    let preview_text = super::preview::draw::prepare(
        &mut state.translation.preview,
        &layout.preview,
        chinese,
        &mut state.fonts,
        &source_text,
    );
    let metadata = model.map_or_else(
        || {
            format!(
                "{} · {target}",
                if chinese {
                    "测试当前查看的服务"
                } else {
                    "Test viewed service"
                }
            )
        },
        |model| format!("{model} · {target}"),
    );
    let labels = layout
        .rows
        .iter()
        .map(|row| {
            let (title, help) = row.field.caption(chinese);
            format!("{title} {help}")
        })
        .collect::<Vec<_>>()
        .join(" ");
    let service_labels = SERVICES
        .iter()
        .map(|service| {
            let (title, detail) = service.caption(chinese);
            format!("{title} {detail}")
        })
        .collect::<Vec<_>>()
        .join(" ");
    let panel_labels = layout
        .panels
        .iter()
        .map(|(_, title)| *title)
        .collect::<Vec<_>>()
        .join(" ");
    state.fonts.ensure_text(&format!("{labels} {service_labels} {panel_labels} 查询模型 取消查询 选择模型 保存 显示 隐藏 使用默认值 恢复默认设置 Ctrl+Enter {}", values.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>().join(" ")));
    state.fonts.ensure_text("翻译测试 测试翻译 取消测试 复制详情 测试原文（可编辑） 恢复默认原文 测试成功 译文 测试失败 错误详情 测试中 测试结果 测试当前查看的服务 ✓ ! ⓘ");
    let mut multi_previews: Vec<(Field, Buffer, bool)> = Vec::new();
    for row in &layout.rows {
        if !row.field.multiline() {
            continue;
        }
        let editing = state
            .translation
            .editing
            .as_ref()
            .is_some_and(|(current, _)| *current == row.field);
        if editing {
            continue;
        }
        let raw = values
            .iter()
            .find(|(current, _)| *current == row.field)
            .map(|(_, text)| text.as_str())
            .unwrap_or_default();
        let (display, muted) = if raw.trim().is_empty() {
            match row.field {
                Field::Extra => (EXTRA_PLACEHOLDER, true),
                Field::UserPrompt => (
                    if chinese {
                        USER_PROMPT_PLACEHOLDER_ZH
                    } else {
                        USER_PROMPT_PLACEHOLDER_EN
                    },
                    true,
                ),
                _ => (
                    if chinese {
                        "使用默认设置"
                    } else {
                        "Use default"
                    },
                    true,
                ),
            }
        } else {
            (raw, false)
        };
        multi_previews.push((
            row.field,
            shape_preview(display, row.bounds.width() - 28.0, &mut state.fonts),
            muted,
        ));
    }
    let extra_status = layout
        .rows
        .iter()
        .find(|row| row.field == Field::Extra)
        .map(|_| {
            let current = match &state.translation.editing {
                Some((Field::Extra, editor)) => editor.text(),
                _ => values
                    .iter()
                    .find(|(current, _)| *current == Field::Extra)
                    .map(|(_, text)| text.clone())
                    .unwrap_or_default(),
            };
            if current.trim().is_empty() {
                None
            } else {
                Some(request_options::parse_extra(Some(&serde_json::Value::from(current))).is_ok())
            }
        })
        .flatten();
    let tip_buffer = hover_tip.and_then(|(field, text)| {
        let row = layout.rows.iter().find(|row| row.field == field)?;
        let (_, help) = field.caption(chinese);
        state.fonts.ensure_text(help);
        let icon = info_icon_rect(row, chinese, &mut state.fonts);
        let help_right = row.label.left()
            + crate::renderer::text::measure_line_width(help, 10.0, &mut state.fonts);
        let beside_left = icon.right().max(help_right) + 12.0;
        let right_space = row.bounds.left() - beside_left - 12.0;
        let max_width = if right_space >= 180.0 {
            right_space.min(360.0)
        } else {
            (layout.viewport.width() - 48.0).clamp(180.0, 340.0)
        };
        let buffer = shape_text(text, max_width, 11.0, 16.0, &mut state.fonts);
        let content_width = buffer
            .layout_runs()
            .fold(0.0f32, |acc, run| acc.max(run.line_w));
        let content_height = buffer
            .layout_runs()
            .map(|run| run.line_height)
            .sum::<f32>()
            .max(16.0);
        Some((
            field,
            icon,
            beside_left,
            buffer,
            content_width.ceil(),
            content_height.ceil(),
            right_space >= 180.0,
        ))
    });
    let info_rects: Vec<(Field, tiny_skia::Rect)> = layout
        .rows
        .iter()
        .filter(|row| row.field.tooltip(chinese).is_some())
        .map(|row| (row.field, info_icon_rect(row, chinese, &mut state.fonts)))
        .collect();
    let mut editor_rect = None;
    let mut multi_editor_rect = None;
    {
        let mut painter = Painter::new(canvas)
            .with_scale(scale)
            .with_icons(&state.icons)
            .with_text(&mut state.fonts, &mut state.cache);
        painter.clipped(Some(layout.viewport), |painter| {
            for (bounds, title) in &layout.panels {
                widgets::panel(painter, *bounds, title);
            }
            super::preview::draw::draw(
                painter,
                &layout.preview,
                &preview_text,
                &state.translation.preview,
                &metadata,
                chinese,
            );
            for row in &layout.rows {
                let (title, help) = row.field.caption(chinese);
                let title_limit = if row.field.tooltip(chinese).is_some() {
                    (row.label.width() - 22.0).max(40.0)
                } else {
                    row.label.width()
                };
                let title = controls::fit_label(painter, title, 12.0, title_limit);
                let help = controls::fit_label(painter, help, 10.0, row.help.width());
                painter.text(row.label, &title, TextStyle::new(12.0, palette.text));
                painter.text(row.help, &help, TextStyle::new(10.0, palette.muted));
                if let Some((_, icon)) = info_rects.iter().find(|(field, _)| *field == row.field) {
                    let color = if hover_info == Some(row.field) {
                        palette.accent
                    } else {
                        palette.muted
                    };
                    painter.text(*icon, "ⓘ", TextStyle::new(12.0, color).center());
                }
            }
            for (hit, bounds) in &layout.controls {
                let hovered = hover == Some(*hit) || state.translation.focus == Some(*hit);
                let mut enabled = true;
                let label: String = match *hit {
                    Hit::Source => continue,
                    Hit::ResetSource => if chinese {
                        "恢复默认原文"
                    } else {
                        "Reset sample"
                    }
                    .into(),
                    Hit::Test => match (chinese, state.translation.preview.busy()) {
                        (true, true) => "取消测试",
                        (true, false) => "测试翻译",
                        (false, true) => "Cancel test",
                        (false, false) => "Test translation",
                    }
                    .into(),
                    Hit::CopyTest => {
                        enabled = state.translation.preview.copyable();
                        if chinese {
                            "复制详情"
                        } else {
                            "Copy details"
                        }
                        .into()
                    }
                    Hit::Enable => {
                        if state.translation.root["provider"] == state.translation.service().id {
                            if chinese {
                                "当前已启用"
                            } else {
                                "Currently enabled"
                            }
                        } else {
                            if chinese {
                                "启用此服务"
                            } else {
                                "Enable service"
                            }
                        }
                        .into()
                    }
                    Hit::Auto => if state.translation.root["provider"] == "auto" {
                        if chinese {
                            "当前：自动选择"
                        } else {
                            "Current: automatic"
                        }
                    } else {
                        if chinese {
                            "使用自动选择"
                        } else {
                            "Use automatic selection"
                        }
                    }
                    .into(),
                    Hit::Reset => if chinese {
                        "恢复默认设置"
                    } else {
                        "Reset defaults"
                    }
                    .into(),
                    Hit::Field(field) => {
                        let is_editing = state
                            .translation
                            .editing
                            .as_ref()
                            .is_some_and(|(current, _)| *current == field);
                        if field.multiline() {
                            let border = if is_editing {
                                palette.accent
                            } else if field == Field::Extra && extra_status == Some(false) {
                                palette.error
                            } else if hovered {
                                palette.accent
                            } else {
                                palette.border
                            };
                            controls::frame(painter, *bounds, palette.base, border, 6.0);
                            if is_editing {
                                multi_editor_rect = Some(rect(
                                    bounds.left() + 8.0,
                                    bounds.top() + 6.0,
                                    bounds.width() - 26.0,
                                    bounds.height() - 12.0,
                                ));
                            } else if let Some((_, buffer, muted)) = multi_previews
                                .iter()
                                .find(|(current, _, _)| *current == field)
                            {
                                let clip = rect(
                                    bounds.left() + 6.0,
                                    bounds.top() + 6.0,
                                    bounds.width() - 24.0,
                                    bounds.height() - 12.0,
                                );
                                painter.clipped_scene(Some(clip), |painter| {
                                    painter.text_buffer(
                                        buffer,
                                        (bounds.left() + 8.0, bounds.top() + 6.0),
                                        if *muted {
                                            palette.muted.color()
                                        } else {
                                            palette.text.color()
                                        },
                                    )
                                });
                            }
                            if field == Field::Extra
                                && let Some(valid) = extra_status
                            {
                                let badge_color = if valid {
                                    Rgba(34, 197, 94, 255)
                                } else {
                                    palette.error
                                };
                                painter.text(
                                    rect(bounds.right() - 22.0, bounds.bottom() - 22.0, 16.0, 16.0),
                                    if valid { "✓" } else { "!" },
                                    TextStyle::new(12.0, badge_color).center(),
                                );
                            }
                            continue;
                        }
                        let masked = state
                            .translation
                            .editing
                            .as_ref()
                            .map(|(_, editor)| editor.masked_text())
                            .unwrap_or_default();
                        if is_editing {
                            widgets::field(
                                painter,
                                *bounds,
                                if field.secret() && !state.translation.reveal {
                                    &masked
                                } else {
                                    ""
                                },
                                true,
                                false,
                            );
                            if !field.secret() || state.translation.reveal {
                                editor_rect = Some(rect(
                                    bounds.left() + 8.0,
                                    bounds.top() + 3.0,
                                    bounds.width() - 16.0,
                                    bounds.height() - 6.0,
                                ));
                            }
                        } else {
                            let text = values
                                .iter()
                                .find(|(current, _)| *current == field)
                                .map(|(_, text)| text.as_str())
                                .unwrap_or_default();
                            if matches!(field, Field::Filter | Field::Disable) {
                                widgets::switch(painter, *bounds, text == "true", hovered);
                            } else if matches!(field, Field::Provider | Field::Target) {
                                widgets::select(
                                    painter,
                                    *bounds,
                                    text,
                                    hovered,
                                    expanded
                                        == Some(super::super::dropdown::Target::Translation(field)),
                                );
                            } else {
                                widgets::field(
                                    painter,
                                    *bounds,
                                    if text.is_empty() {
                                        if chinese {
                                            "使用默认值"
                                        } else {
                                            "Use default"
                                        }
                                    } else {
                                        text
                                    },
                                    hovered,
                                    false,
                                );
                            }
                        }
                        continue;
                    }
                    Hit::Apply => if chinese { "保存" } else { "Save" }.into(),
                    Hit::Reveal => match (chinese, state.translation.reveal) {
                        (true, true) => "隐藏",
                        (true, false) => "显示",
                        (false, true) => "Hide",
                        (false, false) => "Show",
                    }
                    .into(),
                    Hit::Query => match (chinese, state.translation.task.is_some()) {
                        (true, true) => "取消查询",
                        (true, false) => "查询模型",
                        (false, true) => "Cancel query",
                        (false, false) => "Fetch models",
                    }
                    .into(),
                    Hit::Models => {
                        enabled = !state.translation.models.is_empty();
                        if enabled {
                            widgets::select(
                                painter,
                                *bounds,
                                &format!(
                                    "{} ({})",
                                    if chinese {
                                        "选择模型"
                                    } else {
                                        "Select model"
                                    },
                                    state.translation.models.len()
                                ),
                                hovered,
                                expanded
                                    == Some(super::super::dropdown::Target::Translation(
                                        Field::Model,
                                    )),
                            );
                            continue;
                        }
                        format!(
                            "{} ({})",
                            if chinese {
                                "选择模型"
                            } else {
                                "Select model"
                            },
                            state.translation.models.len()
                        )
                    }
                };
                widgets::button(painter, *bounds, &label, false, hovered, enabled);
            }
        });
        if let Some(bar) = &layout.scrollbar {
            painter.fill_rounded(bar.track, 4.0, palette.alternate);
            painter.fill_rounded(bar.handle, 3.0, palette.muted);
        }
    }
    if let Some(rect) = editor_rect
        && rect.top() >= layout.viewport.top()
        && rect.bottom() <= layout.viewport.bottom()
        && let Some((_, FieldEditor::Single(editor))) = &mut state.translation.editing
    {
        editor.draw(
            &mut state.fonts,
            &mut state.cache,
            canvas,
            rect,
            scale,
            !state.search_focus,
        );
    }
    if let Some(area) = multi_editor_rect
        && area.intersect(&layout.viewport).is_some()
        && let Some((_, FieldEditor::Multi(editor))) = &mut state.translation.editing
    {
        editor.draw_clipped(
            &mut state.fonts,
            &mut state.cache,
            canvas,
            area,
            layout.viewport,
            scale,
            !state.search_focus,
        );
    }
    let area = layout.preview.source_input();
    if area.intersect(&layout.viewport).is_some()
        && let Some(editor) = &mut state.translation.preview.source.editor
    {
        editor.draw_clipped(
            &mut state.fonts,
            &mut state.cache,
            canvas,
            area,
            layout.viewport,
            scale,
            state.translation.preview.source.focused,
        );
    }
    if let Some((field, icon, beside_left, buffer, content_width, content_height, beside)) =
        &tip_buffer
        && let Some(row) = layout.rows.iter().find(|row| row.field == *field)
    {
        let box_width = content_width + 20.0;
        let box_height = content_height + 12.0;
        let (left, top) = if *beside {
            let row_mid = (row.label.top().min(row.bounds.top())
                + row.help.bottom().max(row.bounds.bottom()))
                / 2.0;
            let x = *beside_left;
            let y = (row_mid - box_height / 2.0).clamp(
                layout.viewport.top() + 6.0,
                (layout.viewport.bottom() - box_height - 6.0).max(layout.viewport.top() + 6.0),
            );
            (x, y)
        } else {
            let x = icon.left().clamp(
                layout.viewport.left() + 8.0,
                (layout.viewport.right() - box_width - 8.0).max(layout.viewport.left() + 8.0),
            );
            let above = row.label.top() - box_height - 6.0;
            let y = if above >= layout.viewport.top() + 8.0 {
                above
            } else {
                (row.help.bottom().max(row.bounds.bottom()) + 6.0).min(
                    (layout.viewport.bottom() - box_height - 8.0).max(layout.viewport.top() + 8.0),
                )
            };
            (x, y)
        };
        let bounds = rect(left, top, box_width, box_height);
        let shadow = rect(left, top + 2.0, box_width, box_height);
        let mut painter = Painter::new(canvas)
            .with_scale(scale)
            .with_icons(&state.icons)
            .with_text(&mut state.fonts, &mut state.cache);
        painter.fill_rounded(shadow, 6.0, Rgba(0, 0, 0, 80));
        controls::frame(&mut painter, bounds, palette.window, palette.border, 6.0);
        painter.text_buffer(buffer, (left + 10.0, top + 6.0), palette.text.color());
    }
}
