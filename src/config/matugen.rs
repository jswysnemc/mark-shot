//! 【Matugen】【生成配色】独立保存生成的颜色与明暗模式，不覆盖人工配置

use super::Theme;
use crate::theme::{Mode, Rgba};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct Palette {
    pub(super) ui: Ui,
    theme: Colors,
    pub(crate) toolbar: Toolbar,
    pub(crate) settings_panel: SettingsPanel,
    pub(crate) selection: Selection,
    pub(crate) annotations: Annotations,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub(super) struct Ui {
    pub(super) theme: Option<Mode>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct Toolbar {
    pub(crate) separator: Option<Rgba>,
    pub(crate) icon_to: Option<Rgba>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct SettingsPanel {
    pub(crate) separator: Option<Rgba>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct Selection {
    pub(crate) border: Option<Rgba>,
    pub(crate) dim: Option<Rgba>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct Annotations {
    pub(crate) handles: Handles,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct Handles {
    pub(crate) color: Option<Rgba>,
}

macro_rules! colors {
    ($($field:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
        #[serde(default)]
        struct Colors { $($field: Option<Rgba>,)+ }

        impl Colors {
            /// 【Matugen】【角色颜色】用生成颜色覆盖 theme 中对应角色，保留尺寸与未生成的颜色
            fn apply(self, theme: &mut Theme) {
                $(if let Some(color) = self.$field { theme.$field = color; })+
            }
        }
    };
}

colors!(
    background,
    foreground,
    muted,
    hover,
    accent,
    on_accent,
    error,
    border,
    border_on_light,
    field,
    track,
    caret,
    text_selection
);

impl Palette {
    /// 【Matugen】【空配色】无参数，返回片段是否缺失或不含可应用的配色字段
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// 【Matugen】【共享角色】按 self 更新 theme 中生成的颜色，无返回值
    pub(crate) fn apply(self, theme: &mut Theme) {
        self.theme.apply(theme);
    }
}
