//! 【简洁工具栏】【滤镜菜单】主按钮和效果选项共用图标，名称直接显示在对应图标下方

use crate::{
    features::filter::FilterMode,
    renderer::{Painter, text::TextStyle},
    theme::Rgba,
    ui::{choice_popover::ChoiceLayout, icons, language::Language},
};
use tiny_skia::{Color, Rect};

/// 【简洁工具栏】【效果图标】根据 mode 返回当前效果的矢量图标
pub(crate) const fn icon(mode: FilterMode) -> &'static str {
    match mode {
        FilterMode::Pixelate => icons::REDACT,
        FilterMode::Blur => icons::BLURRED,
        FilterMode::Grayscale => {
            include_str!("../../../assets/icons/mark-shot/filter-grayscale.svg")
        }
        FilterMode::Invert => include_str!("../../../assets/icons/mark-shot/filter-invert.svg"),
        FilterMode::Brighten => include_str!("../../../assets/icons/mark-shot/filter-brighten.svg"),
        FilterMode::Focus => include_str!("../../../assets/icons/mark-shot/filter-focus.svg"),
        FilterMode::FocusEllipse => {
            include_str!("../../../assets/icons/mark-shot/filter-ellipse.svg")
        }
    }
}

/// 【简洁工具栏】【效果名称】按 mode 和当前语言返回选项名称，两种聚焦效果分别标注形状
pub(crate) fn label(mode: FilterMode) -> &'static str {
    if Language::current() != Language::Chinese {
        return mode.label();
    }
    match mode {
        FilterMode::Pixelate => "马赛克",
        FilterMode::Blur => "模糊",
        FilterMode::Grayscale => "灰度",
        FilterMode::Invert => "反色",
        FilterMode::Brighten => "提亮",
        FilterMode::Focus => "矩形聚焦",
        FilterMode::FocusEllipse => "椭圆聚焦",
    }
}

/// 【简洁工具栏】【效果排版】按 available 空间和语言预留图文宽度，返回可滚动的网格
pub(super) fn layout(available: (f32, f32)) -> ChoiceLayout {
    let cell = if Language::current() == Language::Chinese {
        56.0
    } else {
        72.0
    };
    ChoiceLayout::tiles(FilterMode::ALL.len(), available, cell)
}

/// 【简洁工具栏】【效果绘制】在 painter 的 cell 内用 color 绘制 mode 图标和名称，无返回值
pub(super) fn draw(painter: &mut Painter<'_>, mode: FilterMode, cell: Rect, color: Color) {
    let c = color.to_color_u8();
    let size = super::metrics::icon().clamp(18.0, 24.0).min(cell.width());
    let top = cell.y() + (cell.height() - size - 19.0) / 2.0;
    painter.icon(
        icon(mode),
        size,
        cell.x() + (cell.width() - size) / 2.0,
        top,
        Rgba(c.red(), c.green(), c.blue(), c.alpha()),
    );
    let name = label(mode);
    painter.ensure_ui_text(name);
    if let Some(area) = Rect::from_xywh(cell.x(), top + size + 3.0, cell.width(), 16.0) {
        painter.text(area, name, TextStyle::new(11.0, color).center());
    }
}
