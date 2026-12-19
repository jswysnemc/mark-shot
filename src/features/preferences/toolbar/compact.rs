//! 【工具栏设置】【简洁分组】按运行时规则整理简洁单栏单元，支持组与成员独立排序

use crate::{
    config::toolbar_layout::ToolbarLayout,
    tools::Tool,
    ui::toolbar::{
        ToolbarButton, ToolbarItem,
        compact::{Compact, Group},
    },
};
use tiny_skia::Rect;

const CELL: f32 = 32.0;
const STRIDE: f32 = 34.0;
const PAD: f32 = 5.0;
const TITLE: f32 = 16.0;
const GAP: f32 = 8.0;
const ROW_GAP: f32 = 8.0;

/// 【工具栏设置】【编辑单元】保存同组按钮或独立按钮，组信息用于展示和跨组移动
#[derive(Clone, Debug)]
pub(in crate::features::preferences) struct Unit {
    pub group: Option<Group>,
    pub buttons: Vec<ToolbarButton>,
}

impl Unit {
    /// 【工具栏设置】【分组可见】无参数，按运行时规则判断是否保留组标题和下拉形态
    pub fn shows_group(&self) -> bool {
        let Some(group) = self.group else {
            return false;
        };
        group == Group::More
            || group == Group::Filters
            || self.buttons.len() > 1
            || self.buttons.contains(&ToolbarButton::Tool(Tool::Marker))
    }

    /// 【工具栏设置】【分组标题】按 chinese 返回可见分组名称，独立按钮返回空值
    pub fn title(&self, chinese: bool) -> Option<&'static str> {
        self.shows_group().then(|| {
            self.group
                .expect("visible group has identity")
                .label(chinese)
        })
    }
}

/// 【工具栏设置】【单元计划】按运行时顺序保存组和独立按钮，任意编辑后重新规范化
#[derive(Clone, Debug)]
pub(in crate::features::preferences) struct Plan {
    pub units: Vec<Unit>,
}

impl Plan {
    /// 【工具栏设置】【配置计划】按 config 的简洁按钮生成分组单元，与运行时分组合并规则一致
    pub fn from_config(config: &ToolbarLayout) -> Self {
        Self::from_items(config.compact_items())
    }

    /// 【工具栏设置】【项目计划】按 items 调用运行时合并逻辑后拆回单元，忽略自动分隔线
    pub fn from_items(items: Vec<ToolbarItem>) -> Self {
        let (bar, layout) = Compact::build(items);
        let mut units = Vec::new();
        for (index, item) in bar.iter().enumerate() {
            let ToolbarItem::Button(button) = item else {
                continue;
            };
            if let Some(menu) = layout.menus.iter().find(|menu| menu.index == index) {
                units.push(Unit {
                    group: Some(menu.group),
                    buttons: menu.buttons.clone(),
                });
            } else {
                units.push(Unit {
                    group: Group::of(*button),
                    buttons: vec![*button],
                });
            }
        }
        Self { units }
    }

    /// 【工具栏设置】【扁平项目】无参数，按单元顺序展开全部按钮，返回可直接保存的工具栏项目
    pub fn flat_items(&self) -> Vec<ToolbarItem> {
        self.units
            .iter()
            .flat_map(|unit| unit.buttons.iter().copied().map(ToolbarItem::Button))
            .collect()
    }

    /// 【工具栏设置】【扁平按钮】无参数，按单元顺序展开全部按钮，返回去重判断使用的按钮列表
    pub fn flat_buttons(&self) -> Vec<ToolbarButton> {
        self.units
            .iter()
            .flat_map(|unit| unit.buttons.iter().copied())
            .collect()
    }

    /// 【工具栏设置】【项目定位】按扁平索引返回所属单元和组内位置，越界返回空值
    pub fn locate(&self, flat: usize) -> Option<(usize, usize)> {
        let mut start = 0;
        for (unit_index, unit) in self.units.iter().enumerate() {
            let end = start + unit.buttons.len();
            if flat < end {
                return Some((unit_index, flat - start));
            }
            start = end;
        }
        None
    }

    /// 【工具栏设置】【按钮定位】按 flat 返回扁平位置的按钮，越界返回空值
    pub fn button_at(&self, flat: usize) -> Option<ToolbarButton> {
        let (unit, member) = self.locate(flat)?;
        self.units.get(unit)?.buttons.get(member).copied()
    }

    /// 【工具栏设置】【按钮索引】按 button 返回其在扁平顺序中的位置，不存在返回空值
    pub fn find_flat(&self, button: ToolbarButton) -> Option<usize> {
        let mut start = 0;
        for unit in &self.units {
            if let Some(member) = unit.buttons.iter().position(|item| *item == button) {
                return Some(start + member);
            }
            start += unit.buttons.len();
        }
        None
    }

    /// 【工具栏设置】【分组索引】按 group 返回单元位置，不存在返回空值
    pub fn find_group(&self, group: Group) -> Option<usize> {
        self.units.iter().position(|unit| unit.group == Some(group))
    }

    /// 【工具栏设置】【重新规范】无参数，经运行时合并逻辑重建单元，固定清空与更多操作位置
    fn normalized(self) -> Self {
        Self::from_items(self.flat_items())
    }

    /// 【工具栏设置】【移除项目】按扁平索引删除按钮，空组自动消失并返回重新规范的计划
    pub fn remove_flat(mut self, flat: usize) -> Self {
        if let Some((unit, member)) = self.locate(flat)
            && let Some(entry) = self.units.get_mut(unit)
        {
            entry.buttons.remove(member);
            if entry.buttons.is_empty() {
                self.units.remove(unit);
            }
        }
        self.normalized()
    }

    /// 【工具栏设置】【移除单元】按单元索引删除整个组或独立按钮，返回重新规范的计划
    pub fn remove_unit(mut self, unit: usize) -> Self {
        if unit < self.units.len() {
            self.units.remove(unit);
        }
        self.normalized()
    }

    /// 【工具栏设置】【移动单元】把 from 单元移到 to 最终位置，返回重新规范的计划
    pub fn move_unit(mut self, from: usize, to: usize) -> Self {
        if from < self.units.len() {
            let unit = self.units.remove(from);
            let to = to.min(self.units.len());
            self.units.insert(to, unit);
        }
        self.normalized()
    }

    /// 【工具栏设置】【移动成员】把单元内 from 成员移到 to 最终位置，返回重新规范的计划
    pub fn move_member(mut self, unit: usize, from: usize, to: usize) -> Self {
        if let Some(entry) = self.units.get_mut(unit)
            && from < entry.buttons.len()
        {
            let button = entry.buttons.remove(from);
            let to = to.min(entry.buttons.len());
            entry.buttons.insert(to, button);
        }
        self.normalized()
    }

    /// 【工具栏设置】【添加按钮】按 button 加入已有同类分组，否则在 hint 位置创建新单元并返回计划
    pub fn add(mut self, button: ToolbarButton, hint: usize) -> Self {
        if let Some(group) = Group::of(button) {
            if let Some(unit) = self.units.iter_mut().find(|unit| unit.group == Some(group)) {
                unit.buttons.push(button);
            } else {
                let index = hint.min(self.units.len());
                self.units.insert(
                    index,
                    Unit {
                        group: Some(group),
                        buttons: vec![button],
                    },
                );
            }
        } else {
            let index = hint.min(self.units.len());
            self.units.insert(
                index,
                Unit {
                    group: None,
                    buttons: vec![button],
                },
            );
        }
        self.normalized()
    }
}

/// 【工具栏设置】【单元几何】保存组卡片、标题和成员按钮位置，供绘制、命中和拖动共用
pub(in crate::features::preferences) struct UnitLayout {
    pub unit: usize,
    pub frame: Rect,
    pub title: Option<Rect>,
    pub cells: Vec<Rect>,
}

/// 【工具栏设置】【紧凑布局】保存当前分组计划和实际几何，经典模式为空
pub(in crate::features::preferences) struct CompactLayout {
    pub plan: Plan,
    pub units: Vec<UnitLayout>,
}

/// 【工具栏设置】【紧凑排版】按 plan 和可用宽度排列组卡片与独立按钮，返回单元几何、扁平格子和总高度
pub(super) fn arrange(
    plan: Plan,
    left: f32,
    top: f32,
    width: f32,
) -> (CompactLayout, Vec<Rect>, f32) {
    let inner_left = left + 9.0;
    let max_right = left + width - 9.0;
    let available = (max_right - inner_left).max(STRIDE);
    let max_columns = (((available - PAD * 2.0 + 2.0) / STRIDE).floor() as usize).max(1);
    let mut x = inner_left;
    let mut y = top;
    let mut line_height = 0.0_f32;
    let mut units = Vec::new();
    let mut cells = Vec::new();
    for (unit_index, unit) in plan.units.iter().enumerate() {
        let count = unit.buttons.len().max(1);
        if unit.shows_group() {
            let columns = max_columns.min(count).max(1);
            let rows = count.div_ceil(columns);
            let card_width = columns as f32 * STRIDE + 8.0;
            let card_height = TITLE + rows as f32 * STRIDE + 2.0;
            if x + card_width > max_right && x > inner_left {
                y += line_height + ROW_GAP;
                x = inner_left;
                line_height = 0.0;
            }
            let frame = rect(x, y, card_width, card_height);
            let title = Some(rect(x + 6.0, y + 1.0, card_width - 12.0, TITLE - 2.0));
            let mut members = Vec::with_capacity(count);
            for index in 0..count {
                let column = index % columns;
                let row = index / columns;
                members.push(rect(
                    x + PAD + column as f32 * STRIDE,
                    y + TITLE + row as f32 * STRIDE,
                    CELL,
                    CELL,
                ));
            }
            cells.extend(members.iter().copied());
            units.push(UnitLayout {
                unit: unit_index,
                frame,
                title,
                cells: members,
            });
            x += card_width + GAP;
            line_height = line_height.max(card_height);
        } else {
            if x + CELL > max_right && x > inner_left {
                y += line_height + ROW_GAP;
                x = inner_left;
                line_height = 0.0;
            }
            let cell = rect(x, y + TITLE, CELL, CELL);
            units.push(UnitLayout {
                unit: unit_index,
                frame: cell,
                title: None,
                cells: vec![cell],
            });
            cells.push(cell);
            x += CELL + GAP;
            line_height = line_height.max(TITLE + CELL + 4.0);
        }
    }
    let height = if units.is_empty() {
        TITLE + CELL + 4.0
    } else {
        y + line_height - top
    };
    (CompactLayout { plan, units }, cells, height)
}

/// 【工具栏设置】【矩形构造】按 left、top、width、height 返回非空逻辑矩形
fn rect(left: f32, top: f32, width: f32, height: f32) -> Rect {
    Rect::from_xywh(left, top, width.max(1.0), height.max(1.0)).unwrap()
}
