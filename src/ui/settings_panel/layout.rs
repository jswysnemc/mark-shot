//! 【副工具栏】【紧凑换行】控件绘制与命中共享行列矩形，分隔线两侧保持对称紧凑间距

use super::{SettingsAction, SettingsPanel, SettingsWidget};
use crate::ui::panel::PanelItem;
use tiny_skia::Rect;

impl SettingsPanel {
    /// 【副工具栏】【排版同步】按 available_width 排列控件，返回几何是否变化，不修改控件值或标注
    pub fn arrange(&mut self, available_width: f32) -> bool {
        let old = (self.size, self.cells.clone());
        self.cells.clear();
        if let Some(layout) = self.text_layout {
            self.size = layout.size;
        } else {
            let padding = crate::theme::size::padding().max(7.0);
            let row = crate::ui::toolbar::metrics::properties_height();
            let height = (row * crate::config::get().settings_panel.item_height).round();
            let limit = available_width.max(160.0) - padding;
            let mut x = padding;
            let mut y = ((row - height) * 0.5).round();
            let mut right = padding;
            for (index, widget) in self.widgets.iter().enumerate() {
                let width = self.widget_width(widget).min((limit - padding).max(1.0));
                // 1. 【录屏工具】【分组换行】剩余采集选项和开始按钮无法同排时，从分隔线处换行
                if matches!(widget, SettingsWidget::Separator)
                    && matches!(
                        self.widgets.get(index + 1),
                        Some(SettingsWidget::Action {
                            action: SettingsAction::Recording(_) | SettingsAction::StartRecording,
                            ..
                        })
                    )
                    && x + self.recording_tail_width(index) > limit
                {
                    self.cells.push(Rect::from_xywh(x, y, 0.0, height).unwrap());
                    x = padding;
                    y += row;
                    continue;
                }
                // 2. 【副工具栏】【控件换行】普通控件超宽时换至下一行
                if x > padding && x + width > limit {
                    x = padding;
                    y += row;
                }
                self.cells
                    .push(Rect::from_xywh(x, y, width, height).unwrap());
                right = right.max(x + width);
                let next_is_sep =
                    matches!(self.widgets.get(index + 1), Some(SettingsWidget::Separator));
                let gap = if next_is_sep {
                    0.0
                } else {
                    widget.trailing_padding()
                };
                x += width + gap;
            }
            self.size = (right + padding, y + height + ((row - height) * 0.5).round());
        }
        let changed = old != (self.size, self.cells.clone());
        self.dirty |= changed;
        changed
    }

    /// 【录屏工具】【剩余宽度】按 index 返回从分隔线到开始按钮的单行宽度，分隔线两侧不叠加控件间距
    fn recording_tail_width(&self, index: usize) -> f32 {
        self.widgets[index..]
            .iter()
            .enumerate()
            .map(|(offset, item)| {
                let gap = match self.widgets.get(index + offset + 1) {
                    None | Some(SettingsWidget::Separator) => 0.0,
                    _ => item.trailing_padding(),
                };
                self.widget_width(item) + gap
            })
            .sum()
    }
}
