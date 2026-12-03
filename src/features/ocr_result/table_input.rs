//! 【文字识别】【单元格事务】支持单格编辑与多行多格矩形选区、表头整行整列选择及 Ctrl+C/Ctrl+A 复制

use super::{
    export::{self, Format},
    table_view::{DragMode, TableView},
};
use crate::{
    backend::window::KeyInput,
    keys::Key,
    ui::text_editor::{EditEvent, EditorStyle, TextEditor},
};
use cosmic_text::FontSystem;
use tiny_skia::Rect;

impl TableView {
    /// 【文字识别】【编辑完成】按 commit 提交或丢弃当前单元格草稿，返回是否关闭编辑器；保留当前选择
    pub fn finish(&mut self, commit: bool) -> bool {
        if self.editor.is_none() {
            return false;
        }
        if commit {
            self.sync();
        }
        self.editor = None;
        self.editor_offset = 0.0;
        true
    }

    /// 【文字识别】【编辑开启】用 fonts 打开当前单元格的单行草稿，选择全部原文并收敛为单格选区，返回是否成功
    pub(super) fn begin_edit(&mut self, fonts: &mut FontSystem) -> bool {
        let Some((row, column)) = self.active else {
            return false;
        };
        self.selection_anchor = Some((row, column));
        if self.editor.is_some() {
            return true;
        }
        let colors = super::palette::Palette::current();
        let mut editor = TextEditor::new_single_line_with_style(
            &self.table.rows[row][column],
            fonts,
            EditorStyle {
                size: super::table_grid_layout::CELL_FONT,
                line_height: 18.0,
                colors: Some([colors.text, colors.text, colors.accent, colors.on_accent]),
            },
        );
        editor.select_all(fonts);
        self.editor = Some(editor);
        self.editor_offset = 0.0;
        true
    }

    /// 【文字识别】【全选表格】选中当前表格全部行列，返回是否发生选区变更
    pub fn select_all(&mut self) -> bool {
        let rows = self.table.rows.len();
        let cols = self.table.columns();
        if rows == 0 || cols == 0 {
            return false;
        }
        self.finish(true);
        self.selection_anchor = Some((0, 0));
        self.active = Some((rows - 1, cols - 1));
        true
    }

    /// 【文字识别】【输入矩形】返回 body 中当前单元格的表面逻辑文字矩形，无活动单元格时返回空值
    pub(super) fn input_rect(&self, body: Rect) -> Option<Rect> {
        let (row, column) = self.active?;
        let local = self.text_rect(body, row, column);
        Rect::from_xywh(
            body.x() + local.x(),
            body.y() + local.y(),
            local.width(),
            local.height(),
        )
    }

    /// 【文字识别】【表格鼠标】在 body 内处理单击/拖选多行多格、点击表头选整行整列及双击编辑，无返回值
    pub fn pointer(
        &mut self,
        fonts: &mut FontSystem,
        body: Rect,
        position: (f64, f64),
        drag: bool,
        clicks: u8,
    ) {
        let rows = self.table.rows.len();
        let cols = self.table.columns();
        if rows == 0 || cols == 0 {
            return;
        }

        // 1. 【文字识别】【表格鼠标】处于单格编辑态且拖拽时，继续在当前单元格编辑器内选字
        if drag && self.editor.is_some() {
            if let Some(rect) = self.input_rect(body)
                && let Some(editor) = &mut self.editor
            {
                editor.resize(fonts, rect.width(), rect.height());
                editor.pointer(
                    fonts,
                    (
                        position.0 - f64::from(rect.x()) + f64::from(self.editor_offset),
                        position.1 - f64::from(rect.y()),
                    ),
                    true,
                    clicks,
                );
            }
            return;
        }

        // 2. 【文字识别】【表格鼠标】非编辑态拖拽时，按起始拖拽模式扩展多行/多列/矩形选区
        if drag {
            let Some((row, col)) = self.cell_clamped(body, position) else {
                return;
            };
            match self.drag_mode {
                Some(DragMode::Rows) => {
                    self.active = Some((row, cols - 1));
                }
                Some(DragMode::Columns) => {
                    self.active = Some((rows - 1, col));
                }
                Some(DragMode::Cells) | None => {
                    if self.selection_anchor.is_none() {
                        self.selection_anchor = self.active.or(Some((row, col)));
                    }
                    self.active = Some((row, col));
                }
            }
            self.ensure_visible(body);
            return;
        }

        // 3. 【文字识别】【表格鼠标】按下时先检查角区全选、行号整行与列号整列命中
        if let Some((mode, index)) = self.header_hit(body, position) {
            self.finish(true);
            match mode {
                DragMode::Cells => {
                    self.drag_mode = None;
                    self.select_all();
                }
                DragMode::Rows => {
                    self.drag_mode = Some(DragMode::Rows);
                    self.selection_anchor = Some((index, 0));
                    self.active = Some((index, cols - 1));
                }
                DragMode::Columns => {
                    self.drag_mode = Some(DragMode::Columns);
                    self.selection_anchor = Some((0, index));
                    self.active = Some((rows - 1, index));
                }
            }
            return;
        }

        let Some(cell) = self.cell_at(body, position) else {
            self.drag_mode = None;
            self.finish(true);
            return;
        };
        self.drag_mode = Some(DragMode::Cells);
        if self.active != Some(cell) {
            self.finish(true);
            self.active = Some(cell);
        }
        if self.editor.is_none() {
            self.selection_anchor = Some(cell);
        }
        if clicks >= 2 && self.editor.is_none() {
            self.begin_edit(fonts);
            return;
        }
        if let Some(rect) = self.input_rect(body)
            && let Some(editor) = &mut self.editor
        {
            editor.resize(fonts, rect.width(), rect.height());
            editor.pointer(
                fonts,
                (
                    position.0 - f64::from(rect.x()) + f64::from(self.editor_offset),
                    position.1 - f64::from(rect.y()),
                ),
                false,
                clicks,
            );
        }
    }

    /// 【文字识别】【表格按键】处理选区扩展、Ctrl+A 全选、Ctrl+C 复制选区多行 TSV 及单元格编辑，返回事件
    pub fn key(&mut self, fonts: &mut FontSystem, body: Rect, input: &KeyInput) -> EditEvent {
        let Some((row, column)) = self.active else {
            return EditEvent::None;
        };
        let rows = self.table.rows.len();
        let cols = self.table.columns();
        if rows == 0 || cols == 0 {
            return EditEvent::None;
        }

        // 1. 【文字识别】【表格按键】非编辑态响应 Ctrl+A 全选整表与 Ctrl+C 复制选中多行多格（TSV）
        if self.editor.is_none() && input.mods.ctrl && !input.mods.alt && !input.mods.logo {
            if !input.mods.shift && input.key == Some(Key::Char('a')) {
                self.select_all();
                return EditEvent::Redraw;
            }
            if input.key == Some(Key::Char('c')) {
                if let Some(sub) = self.selected_table(false) {
                    return EditEvent::Copy(export::text(&sub, Format::Tsv));
                }
                return EditEvent::None;
            }
        }

        if !input.mods.ctrl && !input.mods.alt {
            if input.key == Some(Key::Escape) {
                return if self.finish(false) {
                    EditEvent::Redraw
                } else {
                    EditEvent::None
                };
            }
            if input.key == Some(Key::Enter) {
                return if self.finish(true) {
                    EditEvent::Redraw
                } else {
                    EditEvent::None
                };
            }
            if input.key == Some(Key::Tab) {
                self.finish(true);
                let total = rows * cols;
                let index = row * cols + column;
                let next = if input.mods.shift {
                    (index + total - 1) % total
                } else {
                    (index + 1) % total
                };
                let cell = (next / cols, next % cols);
                self.active = Some(cell);
                self.selection_anchor = Some(cell);
                self.ensure_visible(body);
                return EditEvent::Redraw;
            }
            if input.key == Some(Key::F(2)) {
                self.begin_edit(fonts);
                return EditEvent::Redraw;
            }
        }

        // 2. 【文字识别】【表格按键】非编辑态方向键支持 Shift 跨行跨列扩选，普通方向键移动并收拢选区
        if self.editor.is_none() {
            let next = match input.key {
                Some(Key::Left) => Some((row, column.saturating_sub(1))),
                Some(Key::Right) => Some((row, (column + 1).min(cols - 1))),
                Some(Key::Up) => Some((row.saturating_sub(1), column)),
                Some(Key::Down) => Some(((row + 1).min(rows - 1), column)),
                _ => None,
            };
            if let Some(next) = next {
                if input.mods.shift {
                    if self.selection_anchor.is_none() {
                        self.selection_anchor = Some((row, column));
                    }
                } else {
                    self.selection_anchor = Some(next);
                }
                self.active = Some(next);
                self.ensure_visible(body);
                return EditEvent::Redraw;
            }
            let text = input.text.chars().any(|ch| !ch.is_control());
            if !text
                || input.mods.logo
                || (input.mods.ctrl && !input.mods.alt)
                || (input.mods.alt && !input.mods.ctrl)
            {
                return EditEvent::None;
            }
            self.begin_edit(fonts);
        }
        self.editor
            .as_mut()
            .map_or(EditEvent::None, |editor| editor.key(fonts, input))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{features::ocr_result::table::Table, keys::Mods};

    fn sample_table() -> Table {
        Table {
            rows: vec![
                vec!["A1".into(), "B1".into(), "C1".into()],
                vec!["A2".into(), "B2".into(), "C2".into()],
                vec!["A3".into(), "B3".into(), "C3".into()],
            ],
        }
    }

    #[test]
    fn shift_arrows_and_ctrl_c_copy_multiple_rows_and_columns() {
        let mut fonts = crate::fonts::ocr_ui::new();
        let mut view = TableView::new(sample_table(), &mut fonts);
        let body = Rect::from_xywh(0.0, 0.0, 500.0, 240.0).unwrap();
        view.active = Some((0, 0));
        view.selection_anchor = Some((0, 0));

        // Shift+Down 与 Shift+Right 跨两行两列扩选
        let shift = Mods {
            shift: true,
            ..Mods::default()
        };
        view.key(
            &mut fonts,
            body,
            &KeyInput {
                key: Some(Key::Down),
                text: String::new(),
                mods: shift,
            },
        );
        view.key(
            &mut fonts,
            body,
            &KeyInput {
                key: Some(Key::Right),
                text: String::new(),
                mods: shift,
            },
        );
        assert_eq!(view.selected_range(), Some(((0, 0), (1, 1))));

        // Ctrl+C 复制 2x2 选区为多行 TSV
        let event = view.key(
            &mut fonts,
            body,
            &KeyInput {
                key: Some(Key::Char('c')),
                text: String::new(),
                mods: Mods {
                    ctrl: true,
                    ..Mods::default()
                },
            },
        );
        assert_eq!(event, EditEvent::Copy("A1\tB1\nA2\tB2".into()));
    }

    #[test]
    fn ctrl_a_selects_full_table_and_drag_selects_multiple_rows() {
        let mut fonts = crate::fonts::ocr_ui::new();
        let mut view = TableView::new(sample_table(), &mut fonts);
        let body = Rect::from_xywh(0.0, 0.0, 500.0, 240.0).unwrap();
        let grid = view.grid(body);

        // 鼠标从第 1 行第 1 列拖拽到第 3 行第 2 列
        let (c0_left, _) = grid.column(0);
        let (c1_left, _) = grid.column(1);
        let start = (
            f64::from(grid.viewport.x() + c0_left + 8.0),
            f64::from(grid.viewport.y() + 10.0),
        );
        let end = (
            f64::from(grid.viewport.x() + c1_left + 8.0),
            f64::from(grid.viewport.y() + 28.0 * 2.0 + 10.0),
        );
        view.pointer(&mut fonts, body, start, false, 1);
        view.pointer(&mut fonts, body, end, true, 1);
        assert_eq!(view.selected_range(), Some(((0, 0), (2, 1))));
        let sub = view.selected_table(true).expect("multi-cell selection");
        assert_eq!(sub.rows.len(), 3);
        assert_eq!(sub.columns(), 2);

        // Ctrl+A 选中整表并复制全部三行
        view.key(
            &mut fonts,
            body,
            &KeyInput {
                key: Some(Key::Char('a')),
                text: String::new(),
                mods: Mods {
                    ctrl: true,
                    ..Mods::default()
                },
            },
        );
        assert_eq!(view.selected_range(), Some(((0, 0), (2, 2))));
        let copied = view.key(
            &mut fonts,
            body,
            &KeyInput {
                key: Some(Key::Char('c')),
                text: String::new(),
                mods: Mods {
                    ctrl: true,
                    ..Mods::default()
                },
            },
        );
        assert_eq!(
            copied,
            EditEvent::Copy("A1\tB1\tC1\nA2\tB2\tC2\nA3\tB3\tC3".into())
        );
    }
}
