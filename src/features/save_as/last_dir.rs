//! 【截图另存为】【目录记忆】记录上次另存为成功的父目录，下次打开对话框时优先使用

use std::{
    io,
    path::{Path, PathBuf},
};

/// 【截图另存为】【状态路径】无参数，返回记忆文件路径；独立于配置文件，不影响 `[save]` 快速保存目录
fn path() -> Option<PathBuf> {
    dirs::state_dir()
        .or_else(dirs::data_local_dir)
        .map(|directory| directory.join("mark-shot").join("save-as-dir"))
}

/// 【截图另存为】【读取记忆】从 file 读取上次目录；文件缺失或目录已删除时返回空值，不重新创建
pub(super) fn load_from(file: &Path) -> Option<PathBuf> {
    let directory = PathBuf::from(std::fs::read_to_string(file).ok()?.trim_end());
    (directory.is_absolute() && directory.is_dir()).then_some(directory)
}

/// 【截图另存为】【写入记忆】把 target 的父目录写入 file；文档门户路径是单文件授权，不记录
pub(super) fn store_to(file: &Path, target: &Path) -> io::Result<()> {
    if super::portal::is_document_portal_path(target) {
        return Ok(());
    }
    let Some(directory) = target.parent().and_then(Path::to_str) else {
        return Ok(());
    };
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(file, directory)
}

/// 【截图另存为】【成功登记】记录 target 的父目录；失败只写日志，不影响已完成的保存
pub(super) fn remember(target: &Path) {
    let Some(file) = path() else { return };
    if let Err(error) = store_to(&file, target) {
        log::warn!(
            "【截图另存为】【目录记忆】写入失败 {}: {error}",
            file.display()
        );
    }
}

/// 【截图另存为】【初始路径】有可用记忆目录时替换 planned 的所在目录并保留文件名，否则原样返回
///
/// 调用方只应在用户没有显式指定输出目录（如 `--output`）时调用本函数。
pub fn initial(planned: PathBuf) -> PathBuf {
    match (
        path().and_then(|file| load_from(&file)),
        planned.file_name(),
    ) {
        (Some(directory), Some(name)) => directory.join(name),
        _ => planned,
    }
}
