//! 【截图工具栏】【图标映射】主侧栏共用统一画布、线宽和视觉尺寸的 SVG

use super::{Integration, ToolbarButton};
use crate::ui::icons;

pub const MORE: &str = include_str!("../../../assets/icons/mark-shot/more.svg");
pub const CLEAR: &str = include_str!("../../../assets/icons/mark-shot/clear.svg");
pub const UNDO: &str = include_str!("../../../assets/icons/mark-shot/undo.svg");
pub const REDO: &str = include_str!("../../../assets/icons/mark-shot/redo.svg");
pub const SCOPE: &str = include_str!("../../../assets/icons/mark-shot/capture-scope.svg");
pub const LAYOUT: &str = include_str!("../../../assets/icons/mark-shot/toolbar-layout.svg");
pub const OPEN: &str = include_str!("../../../assets/icons/mark-shot/open-with.svg");
pub const EXTENSIONS: &str = include_str!("../../../assets/icons/mark-shot/extensions.svg");
pub const TRANSLATE: &str = include_str!("../../../assets/icons/mark-shot/translate.svg");
pub const UPLOAD: &str = include_str!("../../../assets/icons/mark-shot/upload.svg");
pub const SETTINGS: &str = include_str!("../../../assets/icons/mark-shot/settings.svg");
pub const SAVE_AS: &str = include_str!("../../../assets/icons/mark-shot/save-as.svg");
pub const SCAN_CODE: &str = include_str!("../../../assets/icons/scan-code.svg");
pub const EXTRA: &[&str] = &[
    super::filter_menu::icon(crate::features::filter::FilterMode::Grayscale),
    super::filter_menu::icon(crate::features::filter::FilterMode::Invert),
    super::filter_menu::icon(crate::features::filter::FilterMode::Brighten),
    super::filter_menu::icon(crate::features::filter::FilterMode::Focus),
    super::filter_menu::icon(crate::features::filter::FilterMode::FocusEllipse),
    MORE,
    CLEAR,
    UNDO,
    REDO,
    SCOPE,
    LAYOUT,
    OPEN,
    EXTENSIONS,
    TRANSLATE,
    UPLOAD,
    SETTINGS,
    SAVE_AS,
    SCAN_CODE,
];

/// 【截图工具栏】【图标查找】返回 button 的内置 SVG；工具大小由主副工具栏统一控制
pub fn icon(button: ToolbarButton) -> &'static str {
    match button {
        ToolbarButton::Tool(tool) => icons::get_svg_for_tool(tool).0,
        ToolbarButton::Finish(finish) => icons::get_svg_for_finish(finish).0,
        ToolbarButton::SaveAs => SAVE_AS,
        ToolbarButton::Scroll => icons::SCROLL,
        ToolbarButton::Undo => UNDO,
        ToolbarButton::Redo => REDO,
        ToolbarButton::More => MORE,
        ToolbarButton::Clear => CLEAR,
        ToolbarButton::Scope => SCOPE,
        ToolbarButton::Layout => LAYOUT,
        ToolbarButton::Cancel => icons::CLOSE,
        ToolbarButton::Integration(integration) => match integration {
            Integration::OpenWith => OPEN,
            Integration::Extensions => EXTENSIONS,
            Integration::Translate => TRANSLATE,
            Integration::ScanCode => SCAN_CODE,
            Integration::OcrCopy => icons::OCR,
            Integration::Upload => UPLOAD,
            Integration::Settings => SETTINGS,
        },
    }
}
