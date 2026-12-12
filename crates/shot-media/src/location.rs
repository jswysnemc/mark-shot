//! 【媒体库】【路径选择】优先显式配置与随包库，Linux 本地构建可复用系统安装的媒体库

use std::path::{Path, PathBuf};

#[cfg(target_os = "linux")]
const SYSTEM: &[&str] = &[
    "/usr/lib/mark-shot/media/libmarkshot-media.so",
    "/usr/lib64/mark-shot/media/libmarkshot-media.so",
    "/usr/local/lib/mark-shot/media/libmarkshot-media.so",
];
#[cfg(not(target_os = "linux"))]
const SYSTEM: &[&str] = &[];

/// 【媒体库】【运行路径】无参数，返回当前程序所用的媒体库绝对路径或路径配置错误
pub(super) fn resolve() -> Result<PathBuf, String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let bundled = executable
        .parent()
        .ok_or("executable directory unavailable")?
        .join("media")
        .join(if cfg!(windows) {
            "markshot-media.dll"
        } else if cfg!(target_os = "macos") {
            "libmarkshot-media.dylib"
        } else {
            "libmarkshot-media.so"
        });
    choose(
        std::env::var_os("MARK_SHOT_MEDIA_LIBRARY").map(PathBuf::from),
        bundled,
        SYSTEM.iter().map(Path::new),
    )
}

/// 【媒体库】【查找顺序】按 configured、bundled 和系统候选 installed 选择路径，显式配置错误时直接返回错误
fn choose<'a>(
    configured: Option<PathBuf>,
    bundled: PathBuf,
    installed: impl Iterator<Item = &'a Path>,
) -> Result<PathBuf, String> {
    if let Some(path) = configured {
        return path
            .is_absolute()
            .then_some(path)
            .ok_or_else(|| "MARK_SHOT_MEDIA_LIBRARY must be absolute".into());
    }
    if bundled
        .try_exists()
        .map_err(|e| format!("{}: {e}", bundled.display()))?
    {
        return Ok(bundled);
    }
    installed
        .into_iter()
        .find(|path| path.is_file())
        .map(Path::to_owned)
        .ok_or_else(|| format!("Recording library not found: {}", bundled.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【媒体库测试】【路径优先级】缺少随包库时使用安装版，禁止覆盖用户指定的路径
    #[test]
    fn installed_library_only_fills_in_for_a_missing_bundle() {
        let dir = tempfile::tempdir().unwrap();
        let local = dir.path().join("bundle");
        let system = dir.path().join("installed");
        let override_path = dir.path().join("explicit");
        let resolve = |path| choose(path, local.clone(), [system.as_path()].into_iter());
        assert!(resolve(None).is_err());
        std::fs::write(&system, []).unwrap();
        assert_eq!(resolve(None).unwrap(), system);
        std::fs::write(&local, []).unwrap();
        assert_eq!(resolve(None).unwrap(), local);
        assert_eq!(resolve(Some(override_path.clone())).unwrap(), override_path);
        assert!(resolve(Some("relative".into())).is_err());
    }
}
