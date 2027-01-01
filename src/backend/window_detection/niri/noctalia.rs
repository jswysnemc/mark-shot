//! 【niri 窗口识别】【Noctalia】仅排除明确不预留工作区的停靠栏，避免干扰顶栏高度推算

use super::{layout, model::Layer};
use serde::Deserialize;
use std::{collections::BTreeMap, path::Path};

#[derive(Default, Deserialize)]
struct Settings {
    #[serde(default)]
    dock: Dock,
}

#[derive(Default, Deserialize)]
struct Dock {
    reserve_space: Option<bool>,
    #[serde(default)]
    monitor: BTreeMap<String, Monitor>,
}

#[derive(Default, Deserialize)]
struct Monitor {
    r#match: Option<String>,
    reserve_space: Option<bool>,
}

impl Dock {
    /// 【Noctalia】【配置合并】将新一层配置 next 中显式设置的字段覆盖到当前设置，无返回值
    fn merge(&mut self, next: Self) {
        self.reserve_space = next.reserve_space.or(self.reserve_space);
        for (name, value) in next.monitor {
            let current = self.monitor.entry(name).or_default();
            if value.r#match.is_some() {
                current.r#match = value.r#match;
            }
            current.reserve_space = value.reserve_space.or(current.reserve_space);
        }
    }

    /// 【Noctalia】【独占区】按输出名称 output 返回是否预留空间，自动隐藏本身不改变独占区
    fn reserves(&self, output: &str) -> bool {
        self.monitor
            .iter()
            .find(|(name, rule)| rule.r#match.as_deref().unwrap_or(name) == output)
            .and_then(|(_, rule)| rule.reserve_space)
            .or(self.reserve_space)
            .unwrap_or(true)
    }
}

/// 【Noctalia】【面板筛选】按 config 目录及可选的 state 文件过滤 layers，限制配置读取总量，无返回值
pub(super) fn filter_from(layers: &mut Vec<Layer>, config: &Path, state: Option<&Path>) {
    // 1. 【Noctalia】【加载顺序】用户配置按文件名排序，最后应用图形界面保存的覆盖项
    let mut files = std::fs::read_dir(config)
        .into_iter()
        .flatten()
        .flatten()
        .take(128)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
        .collect::<Vec<_>>();
    files.sort();
    let mut dock = Dock::default();
    let mut budget = 1024 * 1024;
    for path in files.iter().map(|file| file.as_path()).chain(state) {
        if let Some(text) = layout::bounded_text(path, &mut budget)
            && let Ok(settings) = toml::from_str::<Settings>(&text)
        {
            dock.merge(settings.dock);
        }
    }
    // 2. 【Noctalia】【保守过滤】只处理已知停靠栏，不影响其他桌面或同一输出的顶栏
    layers.retain(|layer| {
        layer.namespace != "noctalia-dock"
            || layer
                .output
                .as_deref()
                .is_none_or(|output| dock.reserves(output))
    });
}

/// 【Noctalia】【按需探测】仅在 layers 包含停靠栏时读取对应配置并移除非独占层，无返回值
pub(super) fn filter_layers(layers: &mut Vec<Layer>) {
    if !layers
        .iter()
        .any(|layer| layer.namespace == "noctalia-dock")
    {
        return;
    }
    let root = |name| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(std::path::PathBuf::from)
    };
    let config = root("NOCTALIA_CONFIG_HOME").unwrap_or_else(layout::config_home);
    let state = root("NOCTALIA_STATE_HOME")
        .or_else(dirs::state_dir)
        .map(|path| path.join("noctalia/settings.toml"));
    filter_from(layers, &config.join("noctalia"), state.as_deref());
}
