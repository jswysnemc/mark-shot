//! 【光标放大区】【阶段判断】初始框选与调整选区时显示像素预览，编辑标注时隐藏，取色保持独立职责

use super::EditorState;
use crate::{
    tools::Tool,
    types::{Mode, SelectionHandle},
};

/// 【光标放大区】【显示判断】按 state 的工具、选区手势及弹层返回是否显示；开关只控制支持的阶段，取色保留独立开关优先级
pub fn visible(state: &EditorState) -> bool {
    if crate::app::canvas_navigation::input::owns_pointer(state)
        || crate::app::capture_start::input::hit(state).is_some()
        || state.capture_start.pressed.is_some()
        || state.mode == Mode::Ocr
        || state.selection_translation.busy()
        || state.selection_translation.popup.is_some()
        || state.selection_size.interacting()
        || state.text_context_menu.is_some()
        || state.external_panel.kind.is_some()
        || state.font_panel.open
        || state.color_popover.open
        || state.model_popover.open
        || state.marker_popover.open
        || state.ruler_popover.open
        || state.number_popover.open
        || state.arrow_popover.open
        || state.line_popover.open
        || state.filter_popover.open
        || state.color_inspector.panel.is_some()
    {
        return false;
    }
    if state.picking() && state.ann_drag.is_none()
        || state
            .ann_drag
            .as_ref()
            .is_some_and(|drag| drag.handle == crate::types::SelectionHandle::ColorSampleTip)
    {
        return true;
    }
    if state.magnifier.hidden || state.fullscreen_scope || state.windowless {
        return false;
    }
    resizing_selection(state)
        || (state.selected_tool == Tool::Selection
            && (state.selection.zone.is_none()
                || state.input.mouse_down && state.selection.creating))
}

/// 【光标放大区】【调整阶段】按 state 返回是否正拖动选区八点改变尺寸，移动选区内部不算调整
fn resizing_selection(state: &EditorState) -> bool {
    state.input.mouse_down
        && matches!(
            state.selection.active_handle,
            SelectionHandle::TopLeft
                | SelectionHandle::Top
                | SelectionHandle::TopRight
                | SelectionHandle::Left
                | SelectionHandle::Right
                | SelectionHandle::BottomLeft
                | SelectionHandle::Bottom
                | SelectionHandle::BottomRight
        )
}
