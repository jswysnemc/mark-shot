//! 【截图历史】【窗口布局】响应式单双行头部、卡片分区、固定页脚与统一行高

use super::{
    splitter, text,
    widgets::{ICON_GAP, ICON_SIZE},
};
use crate::ui::language::Language;
use tiny_skia::Rect;

pub(super) const ROW: f32 = 44.0;
pub(super) const LIST_INSET: f32 = 5.0;
pub(super) const PANE_GAP: f32 = 10.0;
pub(super) const DEFAULT_LEFT_WIDTH: f32 = 264.0;
pub(super) const SPLITTER_WIDTH: f32 = 8.0;
pub(super) const CLOSE_SIZE: f32 = 28.0;
const OUTER: f32 = 16.0;
const TOP: f32 = 12.0;
const BOTTOM: f32 = 12.0;
const HEADER_HEIGHT: f32 = 32.0;
const TITLE_ROW_HEIGHT: f32 = 28.0;
const CONTROL_HEIGHT: f32 = 30.0;
const FOOTER_HEIGHT: f32 = 30.0;
const FOOTER_GAP: f32 = 10.0;
const HEADER_GAP: f32 = 10.0;
const TOOLBAR_GAP: f32 = 6.0;
const TOOLBAR_FONT: f32 = 12.0;
const SUMMARY_BADGE_SPACE: f32 = 44.0;
const DELETE_GAP: f32 = 8.0;
const BUTTON_MIN_WIDTH: f32 = 54.0;
const ACTIONS: [Control; 6] = [
    Control::Copy,
    Control::Edit,
    Control::Reselect,
    Control::Pin,
    Control::Save,
    Control::Delete,
];
const METRICS: [(f32, f32); 4] = [(10.0, 4.0), (8.0, 3.0), (6.0, 2.0), (5.0, 2.0)];

/// 【截图历史】【矩形命中】判断 point 是否落在左闭右开的逻辑矩形 rect 内，返回命中布尔值
pub(super) fn contains(rect: Rect, point: (f64, f64)) -> bool {
    point.0 >= f64::from(rect.left())
        && point.0 < f64::from(rect.right())
        && point.1 >= f64::from(rect.top())
        && point.1 < f64::from(rect.bottom())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Control {
    Close,
    Enabled,
    Copy,
    Edit,
    Reselect,
    Pin,
    Save,
    Delete,
    Clear,
}

impl Control {
    /// 【截图历史】【按钮文本】按当前界面语言返回按钮名称，不使用字符图标或表情符号
    pub fn label(self) -> &'static str {
        text::control_label(self, Language::current())
    }
}

/// 【截图历史】【布局结果】保存标题区、操作按钮、卡片分区、页脚状态与是否使用单行头部
pub(super) struct Layout {
    pub size: (f32, f32),
    pub summary: Rect,
    pub status: Option<Rect>,
    pub list: Rect,
    pub preview: Rect,
    pub splitter: Rect,
    pub buttons: Vec<(Control, Rect)>,
    pub single_row: bool,
}

/// 【截图历史】【布局矩形】返回 x、y、width、height 的区域；调用方保证正尺寸
pub(super) fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::from_xywh(x, y, width, height).unwrap()
}

/// 【截图历史】【文字估算】按 label 与字号估算排版宽度，避免布局依赖字体加载
fn text_estimate(label: &str, size: f32) -> f32 {
    label
        .chars()
        .map(|ch| {
            if ch == ' ' {
                size * 0.30
            } else if ch.is_ascii_uppercase() {
                size * 0.66
            } else if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
                size * 0.54
            } else if ch.is_ascii_punctuation() {
                size * 0.42
            } else {
                size
            }
        })
        .sum()
}

/// 【截图历史】【按钮宽度】按 label、是否带图标与水平留白返回操作按钮逻辑宽度
fn button_width(label: &str, icon: bool, padding: f32) -> f32 {
    let text_width = text_estimate(label, TOOLBAR_FONT);
    let icon_width = if icon { ICON_SIZE + ICON_GAP } else { 0.0 };
    (text_width + icon_width + padding * 2.0)
        .ceil()
        .max(BUTTON_MIN_WIDTH)
}

/// 【截图历史】【操作组度量】按 language 与可用宽度选择能容纳按钮的留白和间距，返回总宽与逐项宽度
fn fit_actions(language: Language, available: f32) -> (f32, f32, Vec<(Control, f32)>) {
    let mut fallback = None;
    for (padding, gap) in METRICS {
        let widths: Vec<_> = ACTIONS
            .into_iter()
            .map(|control| {
                let label = text::control_label(control, language);
                (control, button_width(label, true, padding))
            })
            .collect();
        let total = widths.iter().map(|(_, width)| *width).sum::<f32>()
            + gap * (ACTIONS.len() - 1) as f32
            + DELETE_GAP;
        if total <= available {
            return (gap, total, widths);
        }
        fallback = Some((gap, total, widths));
    }
    fallback.unwrap_or_else(|| (2.0, 0.0, Vec::new()))
}

impl Layout {
    /// 【截图历史】【默认布局】按 size 使用默认左栏宽度创建响应式布局，返回布局结果
    pub fn new(size: (u32, u32)) -> Self {
        Self::with_options(size, DEFAULT_LEFT_WIDTH)
    }

    /// 【截图历史】【响应式重排】按 size 与 left_width 返回单行或双行头部、卡片分区和固定页脚布局
    pub fn with_options(size: (u32, u32), left_width: f32) -> Self {
        let (width, height) = (size.0.max(440) as f32, size.1.max(320) as f32);
        let language = Language::current();
        let inner_width = width - OUTER * 2.0;
        let summary_estimate =
            text_estimate(text::window_title(language), 15.0) + SUMMARY_BADGE_SPACE;
        let single_available = inner_width - summary_estimate - 12.0 - CLOSE_SIZE - 12.0;
        let single = (single_available > 0.0)
            .then(|| fit_actions(language, single_available))
            .filter(|(_, total, widths)| !widths.is_empty() && *total <= single_available);
        let (single_row, gap, action_total, action_widths) = match single {
            Some((gap, total, widths)) => (true, gap, total, widths),
            None => {
                let (gap, total, widths) = fit_actions(language, inner_width);
                (false, gap, total, widths)
            }
        };

        let close_y = TOP
            + if single_row {
                (HEADER_HEIGHT - CLOSE_SIZE) * 0.5
            } else {
                (TITLE_ROW_HEIGHT - CLOSE_SIZE) * 0.5
            };
        let close = rect(width - OUTER - CLOSE_SIZE, close_y, CLOSE_SIZE, CLOSE_SIZE);
        let mut buttons = vec![(Control::Close, close)];

        // 1. 宽窗口把标题与操作栏合并为一行，空间不足时自动切换为双行头部
        let (summary, action_y, body_top) = if single_row {
            let right = close.x() - 10.0;
            let start = right - action_total;
            (
                rect(OUTER, TOP, (start - 12.0 - OUTER).max(60.0), HEADER_HEIGHT),
                TOP + (HEADER_HEIGHT - CONTROL_HEIGHT) * 0.5,
                TOP + HEADER_HEIGHT + HEADER_GAP,
            )
        } else {
            let toolbar_y = TOP + TITLE_ROW_HEIGHT + TOOLBAR_GAP;
            (
                rect(
                    OUTER,
                    TOP,
                    (inner_width - CLOSE_SIZE - 10.0).max(60.0),
                    TITLE_ROW_HEIGHT,
                ),
                toolbar_y,
                toolbar_y + CONTROL_HEIGHT + HEADER_GAP,
            )
        };
        if single_row {
            let right = close.x() - 10.0;
            let mut x = right - action_total;
            for (index, (control, width)) in action_widths.iter().take(5).enumerate() {
                buttons.push((*control, rect(x, action_y, *width, CONTROL_HEIGHT)));
                x += *width;
                if index < 4 {
                    x += gap;
                }
            }
            let (delete, delete_width) = action_widths[5];
            buttons.push((
                delete,
                rect(right - delete_width, action_y, delete_width, CONTROL_HEIGHT),
            ));
        } else {
            let right = width - OUTER;
            let mut x = OUTER;
            for (index, (control, width)) in action_widths.iter().take(5).enumerate() {
                buttons.push((*control, rect(x, action_y, *width, CONTROL_HEIGHT)));
                x += *width;
                if index < 4 {
                    x += gap;
                }
            }
            let minimum_delete = x + gap + DELETE_GAP;
            let (delete, delete_width) = action_widths[5];
            let delete_x = if minimum_delete + delete_width <= right {
                right - delete_width
            } else {
                minimum_delete
            };
            buttons.push((
                delete,
                rect(delete_x, action_y, delete_width, CONTROL_HEIGHT),
            ));
        }

        // 2. 主体使用卡片式左右分区并保留可拖拽间隔，宽窗口优先给预览更多空间
        let footer_y = height - BOTTOM - FOOTER_HEIGHT;
        let body_bottom = (footer_y - FOOTER_GAP).max(body_top + 80.0);
        let body = rect(
            OUTER,
            body_top,
            inner_width,
            (body_bottom - body_top).max(80.0),
        );
        let list_width = splitter::clamp(left_width, body.width());
        let list = rect(body.x(), body.y(), list_width, body.height());
        let preview_x = list.right() + PANE_GAP;
        let preview = rect(
            preview_x,
            body.y(),
            (body.right() - preview_x).max(1.0),
            body.height(),
        );
        let splitter_rect = rect(
            list.right() + PANE_GAP * 0.5 - SPLITTER_WIDTH * 0.5,
            body.y(),
            SPLITTER_WIDTH,
            body.height(),
        );

        // 3. 页脚固定放置记录开关、居中状态提示与清空按钮，状态出现不挤压主区域
        let enabled_label = text::control_label(Control::Enabled, language);
        let enabled_width = (16.0 + 7.0 + text_estimate(enabled_label, 12.0) + 14.0)
            .ceil()
            .max(120.0);
        let enabled = rect(OUTER, footer_y + 3.0, enabled_width, 24.0);
        let clear_label = text::control_label(Control::Clear, language);
        let clear_width = (ICON_SIZE + ICON_GAP + text_estimate(clear_label, 12.0) + 20.0)
            .ceil()
            .max(78.0);
        let clear = rect(
            width - OUTER - clear_width,
            footer_y + 1.0,
            clear_width,
            28.0,
        );
        buttons.push((Control::Enabled, enabled));
        buttons.push((Control::Clear, clear));
        let status_left = enabled.right() + 14.0;
        let status_right = clear.left() - 14.0;
        let status = (status_right - status_left >= 60.0).then(|| {
            rect(
                status_left,
                footer_y,
                status_right - status_left,
                FOOTER_HEIGHT,
            )
        });
        Self {
            size: (width, height),
            summary,
            status,
            list,
            preview,
            splitter: splitter_rect,
            buttons,
            single_row,
        }
    }

    /// 【截图历史】【控件命中】查找 position 对应父窗口控件，不包含独立对话框区域
    pub fn control(&self, position: (f64, f64)) -> Option<Control> {
        self.buttons
            .iter()
            .find(|(_, rect)| contains(*rect, position))
            .map(|(control, _)| *control)
    }

    /// 【截图历史】【列表视口】返回列表卡片内缩后的行内容区，供绘制、滚动条和命中共用
    pub fn list_view(&self) -> Rect {
        rect(
            self.list.x() + LIST_INSET,
            self.list.y() + LIST_INSET,
            (self.list.width() - LIST_INSET * 2.0).max(1.0),
            (self.list.height() - LIST_INSET * 2.0).max(1.0),
        )
    }

    /// 【截图历史】【可见行数】返回列表视口中的完整行数；最少显示一行
    pub fn rows(&self) -> usize {
        (self.list_view().height() / ROW).floor().max(1.0) as usize
    }

    /// 【截图历史】【调整大小】返回 position 是否在窗口右下角的调整区域
    pub fn resize_at(&self, position: (f64, f64)) -> bool {
        position.0 >= self.size.0 as f64 - 18.0 && position.1 >= self.size.1 as f64 - 18.0
    }
}

#[cfg(test)]
mod tests;
