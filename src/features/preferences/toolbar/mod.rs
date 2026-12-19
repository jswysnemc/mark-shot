//! 【工具栏设置】【页面状态】只保存页面交互状态，业务配置通过统一设置事务写入

pub(super) mod animation;
pub(super) mod compact;
pub(super) mod drag;
pub(super) mod draw;
pub(super) mod input;
pub(super) mod layout;
mod shortcuts;
#[cfg(test)]
mod tests;

use crate::{
    config::toolbar_layout::{Profile, ToolbarLayout, Variant},
    renderer::Icons,
};

#[derive(Default)]
pub(super) struct Editor {
    pub profile: Profile,
    pub config: ToolbarLayout,
    pub selected: Option<usize>,
    pub selected_group: Option<usize>,
    pub drag: Option<drag::Drag>,
    pub animation: animation::Animation,
    pub recording: Option<&'static str>,
    pub keyboard: Option<layout::Hit>,
    pub pressed: Option<layout::Hit>,
    pub scroll: usize,
    pub scrollbar_drag: Option<crate::ui::scrollbar::Drag>,
    pub icons: Icons,
}

impl Editor {
    /// 【工具栏设置】【页面构造】按 values 载入有效布局，图标延迟到首次打开页面解析，返回状态
    pub fn new(values: &serde_json::Value) -> Self {
        let config = serde_json::from_value(values["toolbar_layout"].clone()).unwrap_or_default();
        let profile = Self::profile_for(&config);
        Self {
            config,
            profile,
            ..Default::default()
        }
    }

    /// 【工具栏设置】【模式同步】无参数，按当前布局变体选择默认编辑栏，简洁单栏使用独立单栏配置
    pub fn sync_profile(&mut self) {
        let profile = Self::profile_for(&self.config);
        if self.profile != profile {
            self.profile = profile;
            self.selected = None;
            self.selected_group = None;
            self.drag = None;
            self.keyboard = None;
            self.pressed = None;
        }
    }

    /// 【工具栏设置】【默认栏位】按 config 的布局变体返回默认编辑栏，无副作用
    fn profile_for(config: &ToolbarLayout) -> Profile {
        if config.variant == Variant::Compact {
            Profile::Compact
        } else {
            Profile::Main
        }
    }

    /// 【工具栏设置】【图标准备】无参数，仅首次打开页面解析实际工具栏 SVG，不创建其他资源
    pub fn prepare(&mut self) {
        if self.icons.is_empty() {
            for entry in crate::ui::toolbar::catalog::ENTRIES {
                let svg = crate::ui::toolbar::icons::icon(entry.button);
                if let Ok(tree) = usvg::Tree::from_str(svg, &usvg::Options::default()) {
                    self.icons.insert(svg, tree);
                }
            }
        }
    }

    /// 【工具栏设置】【取消手势】无参数，清除拖动与按下状态，不改变已保存按钮顺序
    pub fn cancel(&mut self) {
        self.drag = None;
        self.pressed = None;
        self.scrollbar_drag = None;
        self.recording = None;
        self.animation = animation::Animation::default();
    }
}
