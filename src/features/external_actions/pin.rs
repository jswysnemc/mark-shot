//! 【外部贴图】【程序交付】图片路径逐参数展开，沿用打开方式的命令格式与独立进程

use super::{desktop_exec, launch};
use std::{
    io,
    path::Path,
    process::{Command, Stdio},
};

/// 【外部贴图】【参数展开】将 command 中的图片占位符替换为 path，未指定占位符时追加路径，返回可直接启动的程序
fn viewer(command: &str, path: &Path) -> io::Result<Command> {
    let mut args = desktop_exec::split(command).into_iter();
    let program = args
        .next()
        .ok_or_else(|| io::Error::other("empty viewer command"))?;
    let mut viewer = Command::new(program);
    let mut inserted = false;
    for arg in args {
        // 1. 【外部贴图】【路径替换】先统一占位符，再一次性插入文件名，避免二次展开路径中的花括号
        let arg = arg.replace("{imagePath}", "{image}");
        if arg.contains("{image}") {
            let path = path
                .to_str()
                .ok_or_else(|| io::Error::other("image path is not UTF-8"))?;
            viewer.arg(arg.replace("{image}", path));
            inserted = true;
        } else {
            viewer.arg(arg);
        }
    }
    if !inserted {
        viewer.arg(path);
    }
    Ok(viewer)
}

/// 【外部贴图】【独立启动】将 png 暂存并交给 command，返回启动结果，失败时自动移除临时图片
pub(crate) fn open(png: &[u8], command: &str) -> crate::AppResult {
    let file = launch::temporary_image(png, &std::env::temp_dir())?;
    let mut viewer = viewer(command, file.path())?;
    viewer
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    crate::utils::helper_process::spawn(viewer)?;
    file.keep().map_err(|error| error.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【外部贴图测试】【占位符】验证带空格程序名、路径追加和两种占位符只替换一次
    #[test]
    fn paths_stay_in_one_argument() {
        let path = Path::new("a b'{imagePath}.png");
        let command = viewer(r#""image viewer" --open={image} "{imagePath}""#, path).unwrap();
        assert_eq!(command.get_program(), "image viewer");
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["--open=a b'{imagePath}.png", "a b'{imagePath}.png"]
        );
        let command = viewer("imv -s shrink", path).unwrap();
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["-s", "shrink", "a b'{imagePath}.png"]
        );
    }

    /// 【外部贴图测试】【启动失败】程序不存在时必须报告失败，保留编辑来源
    #[test]
    fn missing_viewer_is_an_error() {
        assert!(open(&[], "mark-shot-nonexistent-viewer-for-test").is_err());
    }
}
