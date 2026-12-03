//! 【版本更新】【配置定义】保存自动检查更新、自动安装、检查周期与跳过版本偏好

use serde::{Deserialize, Serialize};

/// 【版本更新】【默认接口】无参数，返回 GitHub Releases 最新稳定版查询地址
pub const DEFAULT_ENDPOINT: &str =
    "https://api.github.com/repos/jswysnemc/mark-shot/releases/latest";

/// 【版本更新】【配置结构】描述跨平台版本检查与更新策略，默认仅检查并通知用户确认
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Update {
    pub check_enabled: bool,
    pub auto_install: bool,
    pub check_interval_hours: u64,
    pub skipped_version: String,
    pub endpoint: String,
}

impl Default for Update {
    /// 【版本更新】【默认配置】无参数，默认开启每 24 小时检查更新且不自动静默覆盖安装
    fn default() -> Self {
        Self {
            check_enabled: true,
            auto_install: false,
            check_interval_hours: 24,
            skipped_version: String::new(),
            endpoint: String::new(),
        }
    }
}

impl Update {
    /// 【版本更新】【有效间隔】无参数，返回被约束在 1 到 720 小时范围内的检查周期秒数
    pub fn interval_secs(&self) -> u64 {
        self.check_interval_hours.clamp(1, 720) * 3600
    }

    /// 【版本更新】【接口地址】无参数，按环境变量、配置文件、默认地址优先级返回发布检查接口
    pub fn resolved_endpoint(&self) -> String {
        if let Ok(value) = std::env::var("MARK_SHOT_UPDATE_URL")
            && !value.trim().is_empty()
        {
            return value.trim().to_owned();
        }
        if !self.endpoint.trim().is_empty() {
            return self.endpoint.trim().to_owned();
        }
        DEFAULT_ENDPOINT.to_owned()
    }
}
