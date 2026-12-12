//! 【简洁工具栏】【菜单内容】共用选择网格，形状标记展开为可以直接绘制的图形

use super::{ToolbarButton as B, ToolbarItem, catalog, compact::Dropdown, icons};
use crate::{
    features::filter::FilterMode,
    renderer::Painter,
    theme::Rgba,
    tools::Tool,
    types::MarkerShape,
    ui::{
        choice_popover::{ChoiceOption, ChoicePopover, draw_choice_popover},
        language::Language,
        panel::UiPanel,
    },
};
use tiny_skia::Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Entry {
    Button(B),
    Shape(MarkerShape),
    Filter(FilterMode),
}

impl Entry {
    /// 【简洁工具栏】【动作查找】无参数，返回菜单选项对应的工具栏按钮
    pub(crate) fn button(self) -> B {
        match self {
            Self::Button(button) => button,
            Self::Shape(_) => B::Tool(Tool::Marker),
            Self::Filter(_) => B::Tool(Tool::Redact),
        }
    }

    /// 【简洁工具栏】【选项名称】无参数，返回悬停说明，形状名称由共用网格翻译
    fn label(self) -> &'static str {
        match self {
            Self::Button(button) => catalog::entry(ToolbarItem::Button(button))
                .expect("菜单只包含已注册按钮")
                .label(Language::current() == Language::Chinese),
            Self::Shape(shape) => shape.label(),
            Self::Filter(mode) => super::filter_menu::label(mode),
        }
    }
}

pub(crate) struct Menu {
    pub index: usize,
    pub panel: ChoicePopover,
    pub entries: Vec<Entry>,
    pub pressed: Option<usize>,
    pub anchor: Rect,
}

impl Menu {
    /// 【简洁工具栏】【网格构造】按 dropdown、当前按钮 current、shape 和 filter 生成菜单，在 monitor 的 anchor 旁显示
    pub(crate) fn new(
        dropdown: &Dropdown,
        current: B,
        shape: MarkerShape,
        filter: FilterMode,
        monitor: usize,
        anchor: Rect,
    ) -> Self {
        let mut entries = Vec::new();
        for &button in &dropdown.buttons {
            match button {
                B::Tool(Tool::Marker) => entries.extend(MarkerShape::ALL.map(Entry::Shape)),
                B::Tool(Tool::Redact) => entries.extend(FilterMode::ALL.map(Entry::Filter)),
                _ => entries.push(Entry::Button(button)),
            }
        }
        let options = entries
            .iter()
            .map(|entry| ChoiceOption {
                label: entry.label(),
            })
            .collect();
        let mut panel = ChoicePopover::new(dropdown.group.title(), options);
        panel.active = entries.iter().position(|entry| match entry {
            Entry::Button(button) => *button == current,
            Entry::Filter(mode) => *mode == filter,
            Entry::Shape(kind) => current == B::Tool(Tool::Marker) && *kind == shape,
        });
        panel.open = true;
        panel.opacity = 1.0;
        panel.monitor_idx = monitor;
        Self {
            index: dropdown.index,
            panel,
            entries,
            pressed: None,
            anchor,
        }
    }

    /// 【简洁工具栏】【菜单尺寸】按 available 重新排列候选项，确保当前选项可见，无返回值
    pub(crate) fn resize(&mut self, available: (f32, f32)) {
        if matches!(self.entries.first(), Some(Entry::Filter(_))) {
            self.panel.layout = super::filter_menu::layout(available);
        } else {
            self.panel.resize(available);
        }
        if let Some(active) = self.panel.active {
            self.panel.ensure_visible(active);
        }
    }

    /// 【简洁工具栏】【菜单绘制】在 painter 中按 dirty 裁切图标与网格，不重复叠加半透明背景
    pub(crate) fn draw(&mut self, painter: &mut Painter<'_>, dirty: Option<Rect>) {
        painter.clipped_panel(self.panel.rect(), dirty, |p| {
            draw_choice_popover(p, &mut self.panel, |p, index, rect, color| {
                let size = rect.width().min(22.0);
                let x = rect.x() + (rect.width() - size) / 2.0;
                let y = rect.y() + (rect.height() - size) / 2.0;
                match self.entries[index] {
                    Entry::Filter(mode) => super::filter_menu::draw(p, mode, rect, color),
                    Entry::Shape(shape) => {
                        crate::features::marker::draw_icon(p, shape, rect, color, true)
                    }
                    Entry::Button(button) => {
                        let c = color.to_color_u8();
                        p.icon(
                            icons::icon(button),
                            size,
                            x,
                            y,
                            Rgba(c.red(), c.green(), c.blue(), c.alpha()),
                        );
                    }
                }
            });
        });
    }
}
