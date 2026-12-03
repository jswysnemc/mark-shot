//! 【文字识别】【公式菜单】在公式页复制按钮下方弹出原生格式菜单，支持纯 LaTeX、行内与块级公式复制

use super::{
    formula::{self, FormulaFormat},
    source_menu::Kind,
    window::ResultWindow,
};
use crate::{backend::window::WindowAction, ui::context_menu::Row};

const SINGLE_FORMATS: [FormulaFormat; 4] = [
    FormulaFormat::RawLatex,
    FormulaFormat::InlineDollar,
    FormulaFormat::DisplayDollar,
    FormulaFormat::LatexBlock,
];

/// 【文字识别】【公式菜单打开】按 state 当前公式数量在复制按钮下方打开原生复制格式菜单，返回窗口动作
pub(super) fn open(state: &mut ResultWindow) -> WindowAction {
    let Some(formula) = &state.formula else {
        return WindowAction::None;
    };
    let mut rows: Vec<Row> = SINGLE_FORMATS
        .iter()
        .map(|format| Row {
            label: format.label(),
            shortcut: "",
            enabled: true,
        })
        .collect();
    if formula.count() > 1 {
        rows.push(Row {
            label: FormulaFormat::AllDisplay.label(),
            shortcut: "",
            enabled: true,
        });
    }
    let rect = state.layout.formula_copy;
    let action = super::source_menu::open_rows(
        state,
        (f64::from(rect.left()), f64::from(rect.bottom() + 4.0)),
        Kind::Formula,
        rows,
    );
    state.source_menu.as_mut().unwrap().control_anchor = Some(rect);
    action
}

/// 【文字识别】【公式格式交付】按 index 导出当前或全部公式并写入剪贴板，更新公式区复制反馈，返回重绘动作
pub(super) fn activate(state: &mut ResultWindow, index: usize) -> WindowAction {
    let Some(view) = &state.formula else {
        return WindowAction::None;
    };
    let format = match SINGLE_FORMATS.get(index).copied() {
        Some(fmt) => fmt,
        None if index == SINGLE_FORMATS.len() && view.count() > 1 => FormulaFormat::AllDisplay,
        None => return WindowAction::None,
    };
    let latex = view.current_latex();
    let all = view.all_items_synced();
    let text = formula::format_export(&latex, &all, format);
    state.copy_pane_text(&text, super::feedback::Pane::Formula);
    WindowAction::Redraw
}
