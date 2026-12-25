//! 【界面主题】【进程状态】按需切换主题，不创建定时器或长期工作线程

use super::Rgba;
use crate::config::{self, Theme, interface_theme::Saved, matugen::Palette};
use serde::{Deserialize, Deserializer, Serialize};
use std::sync::{OnceLock, RwLock};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Light,
    Dark,
    System,
}

impl Mode {
    /// 【界面主题】【名称解析】按 value 解析明暗或系统偏好，未知名称使用浅色，返回配置模式
    pub fn parse(value: &str) -> Self {
        if value.trim().eq_ignore_ascii_case("system") {
            Self::System
        } else if value.trim().eq_ignore_ascii_case("dark") {
            Self::Dark
        } else {
            Self::Light
        }
    }

    /// 【界面主题】【亮度识别】按 background 识别旧配色，返回兼容主题；不使用截图像素
    pub fn from_background(background: Rgba) -> Self {
        let maximum = background.0.max(background.1).max(background.2) as u16;
        let minimum = background.0.min(background.1).min(background.2) as u16;
        if maximum + minimum > 255 {
            Self::Light
        } else {
            Self::Dark
        }
    }

    /// 【界面主题】【当前模式】返回进程切换值或启动配置，无参数，不访问磁盘
    pub fn current() -> Self {
        saved().mode.resolved()
    }

    /// 【界面主题】【系统解析】无参数，返回明确的明暗模式，系统模式使用平台偏好
    pub fn resolved(self) -> Self {
        if self == Self::System {
            super::system::current()
        } else {
            self
        }
    }

    /// 【界面主题】【反向模式】返回当前模式对应的另一主题，无其他参数
    pub fn opposite(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
            Self::System => self.resolved().opposite(),
        }
    }

    /// 【界面主题】【配置名称】返回稳定的小写配置值，无其他参数
    pub fn name(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::System => "system",
        }
    }
}

impl<'de> Deserialize<'de> for Mode {
    /// 【界面主题】【配置反序列化】从 deserializer 读取名称并返回模式，未知名称使用浅色
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(|value| Self::parse(&value))
    }
}

static SAVED: RwLock<Option<Saved>> = RwLock::new(None);
static LIGHT: OnceLock<Theme> = OnceLock::new();
static DARK: OnceLock<Theme> = OnceLock::new();

/// 【界面主题】【生效状态】返回已发布的配色状态；启动后的首次读取使用启动配置
pub(crate) fn saved() -> Saved {
    SAVED
        .read()
        .unwrap_or_else(|error| error.into_inner())
        .unwrap_or_else(|| {
            let config = config::get();
            Saved::new(&config.ui, config.matugen)
        })
}

/// 【界面主题】【生成配色】返回当前启用的 Matugen 配色，关闭时返回空配色
pub(crate) fn matugen() -> Palette {
    saved().matugen
}

/// 【界面主题】【自定义配色】返回生成配色或手动角色颜色是否生效
pub(crate) fn custom_colors() -> bool {
    config::get().theme_custom != 0 || !matugen().is_empty()
}

/// 【界面主题】【当前令牌】返回当前角色颜色和启动时的界面尺寸，不访问配置文件
pub(super) fn theme() -> Theme {
    let saved = saved();
    let mode = saved.mode.resolved();
    let cache = if mode == Mode::Dark { &DARK } else { &LIGHT };
    let mut theme = cache
        .get_or_init(|| config::interface_theme::with_mode(config::get(), mode))
        .clone();
    saved.matugen.apply(&mut theme);
    theme
}

/// 【界面主题】【继承切换】返回是否应使用当前运行时角色；独立解析的配置仍可使用自己的继承色
pub(super) fn overridden() -> bool {
    SAVED
        .read()
        .unwrap_or_else(|error| error.into_inner())
        .is_some()
        || !matugen().is_empty()
}

/// 【界面主题】【切换保存】保存相反的手动主题并关闭 Matugen，成功返回新模式
pub fn toggle() -> std::io::Result<Mode> {
    let mode = Mode::current().opposite();
    config::interface_theme::save(mode)?;
    apply_saved(Saved {
        mode,
        ..Saved::default()
    });
    log::info!("【界面主题】【切换保存】当前主题: {}", mode.name());
    Ok(mode)
}

/// 【界面主题】【外部更新】应用已保存的配色状态，返回可见外观是否变化，不写配置文件
pub(crate) fn apply_saved(next: Saved) -> bool {
    let previous = saved();
    *SAVED.write().unwrap_or_else(|error| error.into_inner()) = Some(next);
    previous.mode.resolved() != next.mode.resolved() || previous.matugen != next.matugen
}

/// 【界面主题】【快捷键识别】按 chord 使用统一动作配置识别切换快捷键，返回是否匹配
pub fn is_toggle(chord: crate::keys::Chord) -> bool {
    crate::keys::map().lookup(chord) == Some(crate::keys::Action::ToggleTheme)
}
