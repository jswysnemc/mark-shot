//! 【简洁工具栏】【工具分组】保留已启用按钮的相对顺序，组内只展示最近使用的工具

use super::{Integration, Toolbar, ToolbarButton as B, ToolbarItem as Item};
use crate::{tools::Tool, ui::language::Language};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    Filters,
    Brush,
    Lines,
    Shapes,
    Text,
    Inspect,
    Recognize,
    More,
}

impl Group {
    /// 【简洁工具栏】【按钮归类】按 button 返回工具组，独立按钮返回空值
    pub(crate) fn of(button: B) -> Option<Self> {
        Some(match button {
            B::Tool(Tool::Redact) => Self::Filters,
            B::Tool(Tool::Pen | Tool::Highlighter | Tool::Laser) => Self::Brush,
            B::Tool(Tool::Arrow | Tool::Line | Tool::NumeratedArrow) => Self::Lines,
            B::Tool(Tool::Rectangle | Tool::Circle | Tool::Marker) => Self::Shapes,
            B::Tool(Tool::Text | Tool::Number) => Self::Text,
            B::Tool(Tool::Magnifier | Tool::Ruler | Tool::Eyedropper) => Self::Inspect,
            B::Tool(Tool::Ocr)
            | B::Integration(
                Integration::OcrCopy | Integration::ScanCode | Integration::Translate,
            ) => Self::Recognize,
            B::Tool(Tool::Recording) | B::Integration(_) | B::Scope | B::Layout | B::More => {
                Self::More
            }
            B::Tool(Tool::Selection | Tool::Pick)
            | B::Scroll
            | B::Undo
            | B::Redo
            | B::Clear
            | B::Cancel
            | B::SaveAs
            | B::Finish(_) => {
                return None;
            }
        })
    }

    /// 【简洁工具栏】【分组标题】无参数，返回当前语言的菜单名称
    pub(crate) fn title(self) -> &'static str {
        self.label(Language::current() == Language::Chinese)
    }

    /// 【简洁工具栏】【分组名称】按 chinese 返回分组标题，设置页与运行时共用同一名称
    pub(crate) fn label(self, chinese: bool) -> &'static str {
        let (cn, en) = match self {
            Self::Filters => ("马赛克与滤镜", "Mosaic and filters"),
            Self::Brush => ("画笔", "Brushes"),
            Self::Lines => ("线条与箭头", "Lines"),
            Self::Shapes => ("形状", "Shapes"),
            Self::Text => ("文字与序号", "Labels"),
            Self::Inspect => ("测量与取色", "Inspect"),
            Self::Recognize => ("识别与翻译", "Recognize"),
            Self::More => super::catalog::MORE.labels,
        };
        if chinese { cn } else { en }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Selection,
    Annotation,
    History,
    Capture,
    Output,
}

/// 【简洁工具栏】【分区】按 button 的用途返回分区，合并同类工具后仅在分区之间保留分隔线
fn section(button: B) -> Section {
    match button {
        B::Tool(Tool::Selection | Tool::Pick) => Section::Selection,
        B::Undo | B::Redo | B::Clear => Section::History,
        B::Finish(crate::types::Finish::Pin)
        | B::Scroll
        | B::Integration(_)
        | B::Tool(Tool::Ocr)
        | B::More => Section::Capture,
        B::Finish(_) | B::SaveAs | B::Cancel => Section::Output,
        _ => Section::Annotation,
    }
}

#[derive(Debug, PartialEq)]
pub(crate) struct Dropdown {
    pub index: usize,
    pub group: Group,
    pub buttons: Vec<B>,
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Compact {
    pub source: Vec<Item>,
    pub menus: Vec<Dropdown>,
}

impl Compact {
    /// 【简洁工具栏】【生成单栏】按 source 合并同类按钮，返回主栏项目和下拉菜单，原始配置保持不变
    pub(crate) fn build(source: Vec<Item>) -> (Vec<Item>, Self) {
        let mut items = Vec::new();
        let mut menus: Vec<Dropdown> = Vec::new();
        let mut more = Vec::new();
        let mut previous = None;
        let has_undo = source.contains(&Item::Button(B::Undo));
        let has_clear = source.contains(&Item::Button(B::Clear));
        // 1. 【简洁工具栏】【合并按钮】同组首次出现时保留位置，低频操作单独收集
        for &item in &source {
            let Item::Button(button) = item else { continue };
            // 清空固定在撤销右侧，跳过源顺序中的原位置
            if button == B::Clear && has_undo {
                continue;
            }
            let current = section(button);
            let separator = previous.is_some_and(|last| last != current);
            if let Some(group) = Group::of(button) {
                if group == Group::More {
                    more.push(button);
                    continue;
                }
                if let Some(menu) = menus.iter_mut().find(|menu| menu.group == group) {
                    menu.buttons.push(button);
                    continue;
                }
                menus.push(Dropdown {
                    index: items.len() + usize::from(separator),
                    group,
                    buttons: vec![button],
                });
            }
            if separator {
                items.push(Item::Seperator);
            }
            previous = Some(current);
            items.push(item);
            // 清空紧跟撤销按钮，与历史操作保持同一分区
            if button == B::Undo && has_clear {
                items.push(Item::Button(B::Clear));
            }
        }
        // 2. 【简洁工具栏】【默认工具】只有单个工具时省略箭头，形状标记和滤镜保留变体菜单
        menus.retain(|menu| {
            menu.group == Group::Filters
                || menu.buttons.len() > 1
                || menu.buttons.contains(&B::Tool(Tool::Marker))
        });
        for menu in &menus {
            for preferred in [Tool::Arrow, Tool::Ocr] {
                if menu.buttons.contains(&B::Tool(preferred)) {
                    items[menu.index] = Item::Button(B::Tool(preferred));
                }
            }
        }
        // 3. 【简洁工具栏】【更多操作】菜单放在完成按钮之前，保持复制、保存和关闭相邻
        if !more.is_empty() {
            let mut index = items
                .iter()
                .rposition(|item| {
                    matches!(item,
                        Item::Button(button) if section(*button) != Section::Output
                    )
                })
                .map_or(0, |i| i + 1);
            if index > 0
                && let Item::Button(last) = items[index - 1]
                && section(last) != Section::Capture
            {
                items.insert(index, Item::Seperator);
                index += 1;
            }
            items.insert(index, Item::Button(B::More));
            if index == 0 && items.len() > 1 {
                items.insert(1, Item::Seperator);
            }
            menus.push(Dropdown {
                index,
                group: Group::More,
                buttons: more,
            });
        }
        (items, Self { source, menus })
    }
}

impl Toolbar {
    /// 【简洁工具栏】【来源刷新】按 source 更新可用菜单并保留其他组的最近选择，返回布局是否改变
    pub(crate) fn set_compact(&mut self, source: Vec<Item>) -> bool {
        if self
            .compact
            .as_ref()
            .is_some_and(|layout| layout.source == source)
        {
            return false;
        }
        let (mut items, layout) = Compact::build(source);
        if self.compact.is_some() {
            for menu in &layout.menus {
                if menu.group != Group::More && let Some(item) = self.items.iter().find(|item| {
                    matches!(item, Item::Button(button) if menu.buttons.contains(button))
                }) {
                    items[menu.index] = *item;
                }
            }
        }
        self.items = items;
        self.compact = Some(layout);
        true
    }

    /// 【简洁工具栏】【动作定位】根据 button 返回实际按钮或所属折叠组的位置，未启用时返回空值
    pub(crate) fn button_index(&self, button: B) -> Option<usize> {
        self.items
            .iter()
            .position(|item| *item == Item::Button(button))
            .or_else(|| {
                self.compact
                    .as_ref()?
                    .menus
                    .iter()
                    .find(|menu| menu.buttons.contains(&button))
                    .map(|menu| menu.index)
            })
    }

    /// 【简洁工具栏】【菜单索引】按 index 返回对应的下拉菜单，经典布局和独立按钮返回空值
    pub(crate) fn dropdown(&self, index: usize) -> Option<&Dropdown> {
        self.compact
            .as_ref()?
            .menus
            .iter()
            .find(|menu| menu.index == index)
    }

    /// 【简洁工具栏】【工具同步】按 tool 更新组内主按钮和选中态，保留其余组上次选择，无返回值
    pub(crate) fn sync_compact_tool(&mut self, tool: Tool) {
        let Some(compact) = &self.compact else { return };
        let button = B::Tool(tool);
        let item = Item::Button(button);
        let selected = if let Some(menu) = compact
            .menus
            .iter()
            .find(|menu| menu.buttons.contains(&button))
        {
            if menu.group != Group::More && self.items[menu.index] != item {
                self.items[menu.index] = item;
                self.dirty = true;
            }
            Some(menu.index)
        } else {
            self.items.iter().position(|candidate| *candidate == item)
        };
        if self.selected != selected {
            self.selected = selected;
            self.dirty = true;
        }
    }
}
