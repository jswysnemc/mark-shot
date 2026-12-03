//! 【门户录制】【恢复令牌】按显示器保存录制授权，避免每次录制都弹出屏幕共享确认

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// 【门户录制】【令牌路径】返回状态目录中的录制恢复令牌文件，无参数
fn path() -> Option<PathBuf> {
    Some(
        dirs::state_dir()?
            .join("mark-shot")
            .join("recording-tokens.json"),
    )
}

/// 【门户录制】【读取文件】读取令牌表，文件缺失或损坏时返回空表
fn load(path: &Path) -> BTreeMap<String, String> {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// 【门户录制】【写入文件】先写同目录临时文件再原子重命名，避免中断破坏其他显示器的令牌，失败只记录日志
fn save(path: &Path, tokens: &BTreeMap<String, String>) {
    let written = path
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| {
            let text = serde_json::to_string_pretty(tokens).map_err(std::io::Error::other)?;
            let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
            fs::write(&tmp, text)?;
            fs::rename(&tmp, path)
        });
    if let Err(e) = written {
        log::error!("【门户录制】【令牌保存】{}: {e}", path.display());
    }
}

fn read_at(path: &Path, key: &str) -> Option<String> {
    load(path).remove(key)
}

fn write_at(path: &Path, key: &str, token: &str) {
    let mut tokens = load(path);
    tokens.insert(key.to_owned(), token.to_owned());
    save(path, &tokens);
}

fn forget_at(path: &Path, key: &str) {
    let mut tokens = load(path);
    if tokens.remove(key).is_some() {
        save(path, &tokens);
    }
}

/// 【门户录制】【读取授权】按显示器 key 返回已保存的恢复令牌
pub(super) fn read(key: &str) -> Option<String> {
    read_at(&path()?, key)
}

/// 【门户录制】【保存授权】按显示器 key 保存门户返回的新恢复令牌
pub(super) fn write(key: &str, token: &str) {
    if let Some(path) = path() {
        write_at(&path, key, token);
    }
}

/// 【门户录制】【失效清理】删除显示器 key 的恢复令牌
pub(super) fn forget(key: &str) {
    if let Some(path) = path() {
        forget_at(&path, key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_kept_per_display() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("recording-tokens.json");
        assert_eq!(read_at(&path, "DP-1"), None);

        write_at(&path, "DP-1", "first");
        write_at(&path, "HDMI-A-1", "other");
        write_at(&path, "DP-1", "second");
        assert_eq!(read_at(&path, "DP-1").as_deref(), Some("second"));
        assert_eq!(read_at(&path, "HDMI-A-1").as_deref(), Some("other"));

        forget_at(&path, "DP-1");
        assert_eq!(read_at(&path, "DP-1"), None);
        assert_eq!(read_at(&path, "HDMI-A-1").as_deref(), Some("other"));
    }

    #[test]
    fn corrupt_file_reads_as_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recording-tokens.json");
        fs::write(&path, "not json").unwrap();
        assert_eq!(read_at(&path, "DP-1"), None);
        write_at(&path, "DP-1", "fresh");
        assert_eq!(read_at(&path, "DP-1").as_deref(), Some("fresh"));
    }
}
