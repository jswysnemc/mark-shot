//! 【文字识别】【公式视图】管理公式列表切换、可编辑 LaTeX 源码框与预览区域布局

use cosmic_text::FontSystem;
use tiny_skia::Rect;

use super::{formula::FormulaItem, layout::contains, titlebar_layout::rect};
use crate::{
    backend::window::KeyInput,
    ui::text_editor::{EditEvent, EditorStyle, TextEditor},
};

const PILL_HEIGHT: f32 = 24.0;
const PILL_GAP: f32 = 4.0;
const PREVIEW_HEIGHT: f32 = 34.0;
const SECTION_GAP: f32 = 6.0;

/// 【文字识别】【公式区域几何】记录多公式切换条、Unicode 预览区与 LaTeX 源码编辑框位置
pub(super) struct FormulaBodyLayout {
    pub pills: Vec<(usize, Rect)>,
    pub preview: Rect,
    pub editor_frame: Rect,
    pub editor: Rect,
}

impl FormulaBodyLayout {
    /// 【文字识别】【公式布局计算】按 body 区域与公式数量 count 计算紧凑分区矩形，无多余留白
    pub fn new(body: Rect, count: usize) -> Self {
        let mut y = body.top();
        let mut pills = Vec::new();
        if count > 1 {
            let mut x = body.left();
            for idx in 0..count {
                let width = if idx + 1 >= 10 { 36.0 } else { 30.0 };
                if x + width > body.right() {
                    break;
                }
                pills.push((idx, rect(x, y, width, PILL_HEIGHT)));
                x += width + PILL_GAP;
            }
            y += PILL_HEIGHT + SECTION_GAP;
        }
        let preview = rect(body.left(), y, body.width(), PREVIEW_HEIGHT);
        y += PREVIEW_HEIGHT + SECTION_GAP;
        let frame_h = (body.bottom() - y).max(24.0);
        let editor_frame = rect(body.left(), y, body.width(), frame_h);
        let editor = rect(
            editor_frame.x() + 5.0,
            editor_frame.y() + 4.0,
            (editor_frame.width() - 10.0).max(1.0),
            (editor_frame.height() - 8.0).max(1.0),
        );
        Self {
            pills,
            preview,
            editor_frame,
            editor,
        }
    }
}

/// 【文字识别】【公式交互状态】持有识别出的公式条目列表、当前活动索引与可编辑源码框
pub(super) struct FormulaView {
    pub items: Vec<FormulaItem>,
    pub selected: usize,
    pub editor: TextEditor,
    pub hovered_pill: Option<usize>,
}

impl FormulaView {
    /// 【文字识别】【创建公式视图】以非空 items 与 fonts 初始化首个公式的 LaTeX 编辑器
    pub fn new(items: Vec<FormulaItem>, fonts: &mut FontSystem) -> Self {
        let initial = items.first().map_or("", |item| item.latex.as_str());
        let editor = new_editor(initial, fonts);
        Self {
            items,
            selected: 0,
            editor,
            hovered_pill: None,
        }
    }

    /// 【文字识别】【公式总数】无参数，返回当前文档识别出的公式条数
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// 【文字识别】【当前源码】无参数，返回当前选中公式在编辑器中的最新 LaTeX 文本
    pub fn current_latex(&self) -> String {
        self.editor.text()
    }

    /// 【文字识别】【同步全部公式】无参数，将当前编辑器改动合并回列表并返回全部公式副本
    pub fn all_items_synced(&self) -> Vec<FormulaItem> {
        let mut all = self.items.clone();
        if let Some(current) = all.get_mut(self.selected) {
            current.latex = self.editor.text();
        }
        all
    }

    /// 【文字识别】【切换公式】保存当前编辑内容并切换到 index 对应公式，返回是否发生切换
    pub fn select(&mut self, index: usize, fonts: &mut FontSystem) -> bool {
        if index >= self.items.len() || index == self.selected {
            return false;
        }
        if let Some(current) = self.items.get_mut(self.selected) {
            current.latex = self.editor.text();
        }
        self.selected = index;
        self.editor = new_editor(&self.items[index].latex, fonts);
        true
    }

    /// 【文字识别】【命中公式项】按 body 与指针 position 返回命中的公式切换按钮编号
    pub fn hit_pill(&self, body: Rect, position: (f64, f64)) -> Option<usize> {
        let layout = FormulaBodyLayout::new(body, self.items.len());
        layout
            .pills
            .into_iter()
            .find_map(|(idx, bounds)| contains(bounds, position).then_some(idx))
    }

    /// 【文字识别】【编辑框区域】按 body 返回当前公式源码编辑器的视区矩形
    pub fn editor_rect(&self, body: Rect) -> Rect {
        FormulaBodyLayout::new(body, self.items.len()).editor
    }

    /// 【文字识别】【悬停更新】按 body 与 position 更新多公式切换按钮的悬停状态，返回是否改变
    pub fn hover(&mut self, body: Rect, position: (f64, f64)) -> bool {
        let next = self.hit_pill(body, position);
        if self.hovered_pill == next {
            false
        } else {
            self.hovered_pill = next;
            true
        }
    }

    /// 【文字识别】【键盘输入】将 input 转发给当前公式 LaTeX 源码编辑器并返回编辑事件
    pub fn key(&mut self, fonts: &mut FontSystem, input: &KeyInput) -> EditEvent {
        self.editor.key(fonts, input)
    }

    /// 【文字识别】【指针选择】将窗口坐标 position 映射为编辑框局部坐标并更新光标或选区
    pub fn pointer(
        &mut self,
        fonts: &mut FontSystem,
        body: Rect,
        position: (f64, f64),
        drag: bool,
        clicks: u8,
    ) {
        let rect = self.editor_rect(body);
        self.editor.resize(fonts, rect.width(), rect.height());
        self.editor.pointer(
            fonts,
            (
                position.0 - f64::from(rect.x()),
                position.1 - f64::from(rect.y()),
            ),
            drag,
            clicks,
        );
    }
}

/// 【文字识别】【源码编辑器】构造与正文配色一致、字号略紧凑的 LaTeX 源码编辑器
fn new_editor(text: &str, fonts: &mut FontSystem) -> TextEditor {
    let colors = super::palette::Palette::current();
    TextEditor::new_with_style(
        text,
        fonts,
        EditorStyle {
            size: 14.0,
            line_height: 20.0,
            colors: Some([colors.text, colors.text, colors.accent, colors.on_accent]),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::super::{
        document::OcrDocument,
        layout::Control,
        window::{ResultWindow, View},
    };
    use crate::backend::window::WindowContent;

    #[test]
    fn result_window_activates_table_and_formula_tabs_and_renders_formula_view() {
        let pixmap = tiny_skia::Pixmap::new(16, 16).unwrap();
        let doc = OcrDocument {
            text:
                "| Name | Value |\n| --- | --- |\n| E | 1 |\n\n$$E = mc^2$$\n\\[a^2 + b^2 = c^2\\]"
                    .into(),
            png: crate::utils::encode_png(&pixmap),
            lines: Vec::new(),
        };
        let mut window = ResultWindow::new(doc).expect("build result window");
        assert!(window.table.is_some());
        assert_eq!(window.formula.as_ref().map(|f| f.count()), Some(2));
        assert!(
            window
                .layout
                .titlebar
                .tabs
                .iter()
                .any(|(view, _)| *view == View::Formula)
        );
        window.control(Control::View(View::Formula));
        assert_eq!(window.view, View::Formula);
        let mut canvas = tiny_skia::Pixmap::new(640, 520).unwrap();
        window.draw(&mut canvas, 1.0);

        // 切换到第二个公式再切回，确认选中状态更新
        let switched = window
            .formula
            .as_mut()
            .unwrap()
            .select(1, &mut window.fonts);
        assert!(switched);
        assert_eq!(
            window.formula.as_ref().unwrap().current_latex(),
            "a^2 + b^2 = c^2"
        );
        window.control(Control::FormulaCopy);
        let menu = window.source_menu.as_ref().expect("formula copy menu");
        assert_eq!(menu.rows.len(), 5);
    }
}
