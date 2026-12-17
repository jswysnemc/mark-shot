//! 【版本更新】【便携替换】在目标磁盘备份旧文件，启动新版本之前保留回滚能力

use std::{
    fs, io,
    path::{Path, PathBuf},
};

enum Change {
    Directory(PathBuf),
    File(PathBuf, Option<PathBuf>),
}

/// 【版本更新】【便携安装】从 source 更新 target，校验和启动 finish 失败时逆序恢复旧文件，返回安装结果
pub(super) fn replace(
    source: &Path,
    target: &Path,
    finish: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let backup = tempfile::Builder::new()
        .prefix(".mark-shot-backup-")
        .tempdir_in(target)
        .map_err(|error| format!("创建回滚目录失败: {error}"))?;
    let mut changes = Vec::new();
    let result = copy_tree(source, target, backup.path(), &mut changes)
        .map_err(|error| format!("复制更新文件失败: {error}"))
        .and_then(|()| finish());
    if let Err(error) = result {
        // 1. 【版本更新】【失败恢复】尽量恢复全部文件，保留未能还原的备份供手动恢复
        let mut failure = None;
        for change in changes.into_iter().rev() {
            if let Err(reason) = restore(change) {
                failure.get_or_insert(reason);
            }
        }
        if let Some(reason) = failure {
            return Err(format!(
                "{error}，恢复失败: {reason}，备份保留在 {}",
                backup.keep().display()
            ));
        }
        return Err(error);
    }
    Ok(())
}

/// 【版本更新】【目录复制】递归复制 source 到 target，按 changes 的顺序在 backup 中保存原文件，返回首个文件错误
fn copy_tree(
    source: &Path,
    target: &Path,
    backup: &Path,
    changes: &mut Vec<Change>,
) -> io::Result<()> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = target.join(entry.file_name());
        let metadata = fs::symlink_metadata(&from)?;
        let existing = match fs::symlink_metadata(&to) {
            Ok(metadata) => Some(metadata),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        // 1. 【版本更新】【路径保护】禁止通过链接、目录联接或类型冲突覆盖用户目录
        if is_link(&metadata)
            || existing
                .as_ref()
                .is_some_and(|old| is_link(old) || old.is_dir() != metadata.is_dir())
        {
            return Err(io::Error::other(format!("目标路径冲突: {}", to.display())));
        }
        if metadata.is_dir() {
            if existing.is_none() {
                fs::create_dir(&to)?;
                changes.push(Change::Directory(to.clone()));
            }
            copy_tree(&from, &to, backup, changes)?;
            continue;
        }
        // 2. 【版本更新】【文件替换】先完整写入同盘临时文件，再移动原件并发布新文件
        let next = backup.join("next");
        fs::copy(&from, &next)?;
        if fs::metadata(&next)?.len() != metadata.len() {
            return Err(io::Error::other("更新文件未完整写入"));
        }
        let old = if existing.is_some() {
            let old = backup.join(changes.len().to_string());
            fs::rename(&to, &old)?;
            Some(old)
        } else {
            None
        };
        changes.push(Change::File(to.clone(), old));
        fs::rename(next, to)?;
    }
    Ok(())
}

/// 【版本更新】【链接判定】按 metadata 判断符号链接和 Windows 重解析点，返回是否禁止进入
pub(super) fn is_link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    metadata.is_symlink()
}

/// 【版本更新】【单项还原】按 change 复原旧文件或删除新建空目录，返回恢复错误
fn restore(change: Change) -> io::Result<()> {
    match change {
        Change::Directory(path) => fs::remove_dir(path),
        Change::File(path, old) => {
            if let Err(error) = fs::remove_file(&path)
                && error.kind() != io::ErrorKind::NotFound
            {
                return Err(error);
            }
            if let Some(old) = old {
                fs::rename(old, path)?;
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【版本更新测试】【便携回滚】无参数，确认重启失败后恢复旧文件并删除本次创建的目录
    #[test]
    fn failed_restart_restores_previous_installation() {
        let source = tempfile::tempdir().unwrap();
        let target = tempfile::tempdir().unwrap();
        let exe = target.path().join("mark-shot.exe");
        fs::write(&exe, b"old").unwrap();
        fs::write(source.path().join("mark-shot.exe"), b"new").unwrap();
        fs::create_dir(source.path().join("media")).unwrap();
        fs::write(source.path().join("media/file.dll"), b"new dll").unwrap();
        let result = replace(source.path(), target.path(), || {
            assert_eq!(fs::read(&exe).unwrap(), b"new");
            assert!(target.path().join("media/file.dll").exists());
            Err("restart failed".into())
        });
        assert_eq!(result.unwrap_err(), "restart failed");
        assert_eq!(fs::read(&exe).unwrap(), b"old");
        assert_eq!(fs::read_dir(target.path()).unwrap().count(), 1);
    }

    /// 【版本更新测试】【目录冲突】无参数，确认不能用同名文件覆盖包含用户文件的目录
    #[test]
    fn conflicting_directory_keeps_user_files() {
        let source = tempfile::tempdir().unwrap();
        let target = tempfile::tempdir().unwrap();
        fs::write(source.path().join("media"), b"file").unwrap();
        fs::create_dir(target.path().join("media")).unwrap();
        let file = target.path().join("media/user.txt");
        fs::write(&file, b"keep").unwrap();
        assert!(replace(source.path(), target.path(), || Ok(())).is_err());
        assert_eq!(fs::read(file).unwrap(), b"keep");
    }
}
