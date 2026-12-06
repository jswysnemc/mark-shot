//! 【截图另存为】【目录记忆】按配置身份持久化上次成功保存目录，缺失或禁用时回退默认目录

use std::{
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const MAX_STATE_BYTES: u64 = 8192;

/// 【截图另存为】【状态路径】无参数，返回当前配置文件对应目录记忆文件路径，目录不可用时返回空值
fn state_path() -> Option<PathBuf> {
    let config = crate::config::preferences::path().ok()?;
    let identity = crc32fast::hash(config.to_string_lossy().as_bytes());
    let root = dirs::state_dir().or_else(dirs::data_local_dir)?;
    Some(
        root.join("mark-shot/save-as-last-dir")
            .join(format!("{identity:08x}.json")),
    )
}

/// 【截图另存为】【读取目录】从 state_path 读取上次保存目录，仅当非空且为现有目录时返回有效路径
fn load_from(state_path: &Path) -> Option<PathBuf> {
    let file = crate::utils::platform::open_regular(state_path, false).ok()?;
    if !crate::utils::platform::regular(&file).ok()? {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_STATE_BYTES).read_to_end(&mut bytes).ok()?;
    let raw = serde_json::from_slice::<String>(&bytes).ok()?;
    if raw.trim().is_empty() || raw.contains('\0') {
        return None;
    }
    let dir = PathBuf::from(raw);
    dir.is_dir().then_some(dir)
}

/// 【截图另存为】【保存目录】提取 saved_path 父目录并原子写入 state_path，门户挂载路径或无效目录直接跳过
fn save_to(state_path: &Path, saved_path: &Path) -> io::Result<()> {
    if super::portal::is_document_portal_path(saved_path) {
        return Ok(());
    }
    let Some(parent) = saved_path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty() && dir.is_dir())
    else {
        return Ok(());
    };
    let resolved = std::path::absolute(parent).unwrap_or_else(|_| parent.to_path_buf());
    let text = resolved.to_string_lossy();
    if text.is_empty() || text.contains('\0') {
        return Ok(());
    }
    let Some(state_dir) = state_path.parent() else {
        return Ok(());
    };
    // 1. 【截图另存为】【私有写入】先创建独立暂存文件并同步磁盘，再原子替换旧记录
    std::fs::create_dir_all(state_dir)?;
    let mut temporary = tempfile::NamedTempFile::new_in(state_dir)?;
    temporary.write_all(&serde_json::to_vec(&text.as_ref())?)?;
    temporary.as_file().sync_all()?;
    temporary.persist(state_path).map_err(|error| error.error)?;
    Ok(())
}

/// 【截图另存为】【合并路径】按 planned 默认路径、explicit_dir 覆盖、remember 开关与 state_path 规划初始路径
fn resolve_initial_at(
    planned: PathBuf,
    explicit_dir: Option<&Path>,
    remember: bool,
    state_path: Option<&Path>,
) -> PathBuf {
    if explicit_dir.is_some() || !remember {
        return planned;
    }
    let Some(dir) = state_path.and_then(load_from) else {
        return planned;
    };
    let Some(name) = planned.file_name() else {
        return planned;
    };
    dir.join(name)
}

/// 【截图另存为】【初始路径】按 explicit_dir 与保存配置返回对话框初始路径；未指定目录且启用记忆时优先使用上次目录
pub fn initial_path(explicit_dir: Option<&Path>) -> io::Result<PathBuf> {
    let planned = crate::utils::screenshot_path::planned(explicit_dir)?;
    let remember = crate::config::preferences::current().save.remember_last_dir;
    let state = state_path();
    Ok(resolve_initial_at(
        planned,
        explicit_dir,
        remember,
        state.as_deref(),
    ))
}

/// 【截图另存为】【历史初始路径】按 file_name 与保存配置返回历史另存为初始路径，目录缺失或关闭记忆时回退图片或主目录
pub fn initial_history_path(file_name: &str) -> PathBuf {
    let remember = crate::config::preferences::current().save.remember_last_dir;
    let state = state_path();
    let dir = remember
        .then(|| state.as_deref().and_then(load_from))
        .flatten()
        .or_else(|| dirs::picture_dir().filter(|path| path.is_dir()))
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    dir.join(file_name)
}

/// 【截图另存为】【记录结果】在未显式指定 explicit_dir 且启用记忆时持久化 saved_path 的父目录，失败仅写错误日志
pub fn remember_dir(saved_path: &Path, explicit_dir: Option<&Path>) {
    if explicit_dir.is_some() || !crate::config::preferences::current().save.remember_last_dir {
        return;
    }
    let Some(state) = state_path() else {
        return;
    };
    if let Err(error) = save_to(&state, saved_path) {
        log::error!("【截图另存为】【目录记忆】记录上次保存目录失败: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【目录记忆测试】【记录与回退】验证成功保存后记住父目录，目录删除或开关关闭时回退默认路径
    #[test]
    fn remembered_directory_persists_and_falls_back_when_missing_or_disabled() {
        let root = tempfile::tempdir().unwrap();
        let state = root.path().join("state/last-dir.json");
        let saved_dir = root.path().join("project-shots");
        std::fs::create_dir_all(&saved_dir).unwrap();
        let saved_file = saved_dir.join("shot.png");
        let default_path = root.path().join("default/2026-12/2026-12-06_09-40.png");

        save_to(&state, &saved_file).unwrap();
        assert_eq!(load_from(&state), Some(saved_dir.clone()));

        // 1. 【目录记忆测试】【默认覆盖】未指定命令行输出时复用上次目录并保留默认文件名
        let resolved = resolve_initial_at(default_path.clone(), None, true, Some(&state));
        assert_eq!(resolved, saved_dir.join("2026-12-06_09-40.png"));

        // 2. 【目录记忆测试】【命令行优先】显式输出目录和关闭开关都保持默认路径
        let override_dir = root.path().join("explicit");
        assert_eq!(
            resolve_initial_at(
                default_path.clone(),
                Some(&override_dir),
                true,
                Some(&state)
            ),
            default_path
        );
        assert_eq!(
            resolve_initial_at(default_path.clone(), None, false, Some(&state)),
            default_path
        );

        // 3. 【目录记忆测试】【失效回退】上次目录被删除后自动回退默认路径
        std::fs::remove_dir_all(&saved_dir).unwrap();
        assert_eq!(load_from(&state), None);
        assert_eq!(
            resolve_initial_at(default_path.clone(), None, true, Some(&state)),
            default_path
        );
    }

    /// 【目录记忆测试】【门户与链接隔离】拒绝记录文档门户 FUSE 路径和符号链接状态文件
    #[test]
    fn document_portal_paths_and_symlink_state_files_are_ignored() {
        let root = tempfile::tempdir().unwrap();
        let state = root.path().join("state/last-dir.json");
        let target = root.path().join("real-target.json");
        std::fs::write(&target, b"\"/tmp\"").unwrap();
        std::fs::create_dir_all(state.parent().unwrap()).unwrap();
        crate::utils::test_files::link_file(&target, &state).unwrap();
        assert_eq!(load_from(&state), None);

        let clean_state = root.path().join("state/clean.json");
        let fuse_file = PathBuf::from("/run/user/1000/doc/8f9a1b2c/capture.png");
        save_to(&clean_state, &fuse_file).unwrap();
        assert!(!clean_state.exists());
    }
}
