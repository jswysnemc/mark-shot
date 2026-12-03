//! 【版本更新】【检查状态】持久化上次检查时间戳与已通知版本，控制后台周期检查节奏并避免重复打扰

use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

/// 【版本更新】【持久状态】记录上次联网检查时间及已提醒过的最新版本号
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct UpdateState {
    pub last_checked_unix: u64,
    pub last_notified_version: String,
    pub cached_latest_version: String,
    pub cached_release_url: String,
    pub cached_notes: String,
}

impl UpdateState {
    /// 【版本更新】【当前时间】无参数，返回当前 Unix 秒级时间戳
    pub fn now_unix() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_secs())
    }

    /// 【版本更新】【到期判定】按 now_unix 与 interval_secs 判断是否到达下一次自动检查时机，返回布尔值
    pub fn is_due(&self, now_unix: u64, interval_secs: u64) -> bool {
        now_unix.saturating_sub(self.last_checked_unix) >= interval_secs
    }

    /// 【版本更新】【状态路径】无参数，返回跨平台状态目录中的 update-state.json 路径
    pub fn default_path() -> Option<PathBuf> {
        dirs::state_dir()
            .or_else(dirs::data_local_dir)
            .map(|dir| dir.join("mark-shot").join("update-state.json"))
    }

    /// 【版本更新】【读取状态】按 path 读取已保存状态，文件缺失或损坏时返回默认空状态
    pub fn load_from(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// 【版本更新】【保存状态】将状态序列化写入 path，写入失败仅记录错误日志
    pub fn save_to(&self, path: &Path) {
        let written = path
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| {
                let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
                fs::write(path, text)
            });
        if let Err(error) = written {
            log::error!("【版本更新】【状态保存】{}: {error}", path.display());
        }
    }

    /// 【版本更新】【读取默认】无参数，从默认状态文件读取检查记录
    pub fn load() -> Self {
        Self::default_path()
            .map(|path| Self::load_from(&path))
            .unwrap_or_default()
    }

    /// 【版本更新】【保存默认】将当前状态写入默认状态文件，无返回值
    pub fn save(&self) {
        if let Some(path) = Self::default_path() {
            self.save_to(&path);
        }
    }
}
