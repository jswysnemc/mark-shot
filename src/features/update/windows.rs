//! 【版本更新】【Windows 更新】用独立副本等待原程序退出，完成升级、版本核对和重启

mod portable;
mod process;

use super::{
    apply::extract_zip_safely,
    install::{Environment, InstallKind},
    version::Version,
};
use crate::{
    AppResult,
    backend::notify::{self, Notice},
    utils::helper_process::spawn,
};
pub(crate) use process::quit_path;
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

pub(crate) const ARG: &str = "--update-helper";
pub(crate) const CLEANUP_ARG: &str = "--update-cleanup";
const HELPER: &str = "mark-shot-update-helper.exe";
const READY: &str = "assistant.ready";
const PROGRAM: &str = "mark-shot.exe";

/// 【版本更新】【程序命令】按程序路径 path 和内部模式 argument 创建独立进程命令，保留用户配置与错误日志
fn command(path: &Path, argument: &str) -> Command {
    let mut command = Command::new(path);
    command
        .arg(argument)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(crate::logging::open_log_file().map_or_else(Stdio::null, Stdio::from));
    crate::config::pass_to(&mut command);
    command
}

/// 【版本更新】【准备交接】按 env 解包或定位安装器，把 downloaded 和 version 交给 staging 中的助手，返回就绪结果
pub(super) fn schedule(
    downloaded: &Path,
    staging: &Path,
    env: &Environment,
    version: &str,
) -> Result<(), String> {
    let target = env.exe_path.as_deref().ok_or("无法确定当前程序路径")?;
    let directory = target.parent().ok_or("无法确定 Windows 安装目录")?;
    if !target
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case(PROGRAM))
    {
        return Err("请将主程序恢复为 mark-shot.exe 后重试".into());
    }
    if crate::features::recording::active() {
        return Err("正在录制，请结束录制后重试".into());
    }
    // 1. 【版本更新】【包预检】在当前窗口仍可显示错误时解压并检查主程序
    let source = match env.kind {
        InstallKind::WindowsPortable => extract_zip_safely(downloaded, &staging.join("portable"))?,
        InstallKind::WindowsInstaller => downloaded.to_path_buf(),
        _ => return Err("不支持的 Windows 安装方式".into()),
    };
    // 2. 【版本更新】【运行库隔离】发布包随附的运行库也要解除占用，助手只加载临时目录中的副本
    let helper = staging.join(HELPER);
    fs::copy(target, &helper).map_err(|error| format!("创建更新助手失败: {error}"))?;
    for name in [
        "msvcp140.dll",
        "msvcp140_1.dll",
        "vcruntime140.dll",
        "vcruntime140_1.dll",
    ] {
        let runtime = directory.join(name);
        if runtime.is_file() {
            fs::copy(runtime, staging.join(name))
                .map_err(|error| format!("复制运行库 {name} 失败: {error}"))?;
        }
    }
    let mut start = command(&helper, ARG);
    start
        .current_dir(staging)
        .arg(std::process::id().to_string())
        .arg(target)
        .arg(source)
        .arg(version);
    let mut child = spawn(start).map_err(|error| format!("启动 Windows 更新助手失败: {error}"))?;
    // 3. 【版本更新】【启动确认】只有助手完成加载并持有父进程句柄后，才允许设置窗口退出
    let deadline = Instant::now() + Duration::from_secs(15);
    while !staging.join(READY).is_file() {
        if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
            return Err(format!("更新助手无法启动或已有更新在运行 ({status})"));
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err("等待更新助手启动超时".into());
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    Ok(())
}

/// 【版本更新】【暂存定位】仅按系统临时目录下的单个随机目录名 name 定位更新文件，拒绝链接和任意路径
fn staging_path(name: &str) -> io::Result<PathBuf> {
    let valid = name
        .strip_prefix("mark-shot-update-")
        .is_some_and(|id| id.len() == 16 && id.bytes().all(|c| c.is_ascii_alphanumeric()));
    if !valid {
        return Err(io::Error::other("非法更新目录名"));
    }
    let path = std::env::temp_dir().join(name);
    let metadata = fs::symlink_metadata(&path)?;
    if !metadata.is_dir() || portable::is_link(&metadata) {
        return Err(io::Error::other("非法更新目录"));
    }
    Ok(path)
}

/// 【版本更新】【助手执行】按 args 核对父进程和暂存来源，完成替换与重启，返回真实安装结果
pub(crate) fn run(args: Vec<String>) -> AppResult {
    let [pid, target, source, version] = args.as_slice() else {
        return Err("更新助手参数不完整".into());
    };
    let target = Path::new(target);
    let source = Path::new(source);
    let helper = std::env::current_exe()?;
    let name = helper
        .parent()
        .and_then(Path::file_name)
        .and_then(|value| value.to_str())
        .ok_or("更新助手目录无效")?;
    let staging = staging_path(name)?;
    let directory = target.parent().ok_or("安装目录无效")?;
    let portable = source.starts_with(staging.join("portable")) && source.join(PROGRAM).is_file();
    let installer = source.parent() == Some(&staging)
        && source.to_string_lossy().ends_with("-setup.exe")
        && source.is_file();
    if helper != staging.join(HELPER)
        || !target.is_absolute()
        || !target
            .file_name()
            .is_some_and(|value| value.eq_ignore_ascii_case(PROGRAM))
        || source
            .components()
            .any(|part| part == std::path::Component::ParentDir)
        || !(portable || installer)
        || !Version::parse(version)
            .is_some_and(|value| value > Version::current() && value.is_stable())
    {
        return Err("更新助手参数无效".into());
    }
    // 1. 【版本更新】【任务互斥】手动和后台更新共用一把锁，禁止两个助手交错替换文件
    let parent = process::parent(pid.parse()?, target)?;
    let root = crate::features::desktop::status::directory(&crate::config::preferences::path()?)?;
    let lock = crate::utils::platform::open_regular(&root.join("update.lock"), true)?;
    lock.try_lock()?;
    fs::write(staging.join(READY), std::process::id().to_string())?;
    // 2. 【版本更新】【安装交接】等待所有目标进程退出，再安装并验证新程序
    let result = process::wait(&parent)
        .and_then(|()| process::release(target))
        .and_then(|()| {
            let finish = || {
                verify_version(target, version)?;
                restart(target)
            };
            if portable {
                portable::replace(source, directory, finish)
            } else {
                run_installer(source, directory)?;
                finish()
            }
        });
    if let Err(error) = &result {
        log::error!("【版本更新】【安装失败】{error}");
        notify::send_blocking(Notice::UpdateFailed(error.clone()));
        if let Err(reason) = restart(target) {
            log::error!("【版本更新】【恢复后台】{reason}");
        }
    } else {
        log::info!("【版本更新】【安装完成】version={version}");
    }
    // 3. 【版本更新】【清理交接】仅由安装目录内的主程序回收副本，避免运行中的助手删除自身
    let mut cleanup = command(target, CLEANUP_ARG);
    cleanup
        .current_dir(directory)
        .arg(std::process::id().to_string())
        .arg(name);
    if let Err(error) = spawn(cleanup) {
        log::error!("【版本更新】【启动清理】{error}");
    }
    result.map_err(Into::into)
}

/// 【版本更新】【副本清理】按 args 的进程号和暂存目录名核对交接标记，等待助手退出后返回删除结果
pub(crate) fn cleanup(args: Vec<String>) -> AppResult {
    let [pid, name] = args.as_slice() else {
        return Err("清理参数无效".into());
    };
    let staging = staging_path(name)?;
    if fs::read_to_string(staging.join(READY))? != *pid || !staging.join(HELPER).is_file() {
        return Err("更新目录缺少有效的交接标记".into());
    }
    process::wait_helper(pid.parse()?)?;
    for attempt in 0..20 {
        match fs::remove_dir_all(&staging) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) if attempt == 19 => return Err(error.into()),
            Err(_) => std::thread::sleep(Duration::from_millis(250)),
        }
    }
    Ok(())
}

/// 【版本更新】【安装执行】按 directory 指定当前安装位置并运行 installer，非零退出码返回失败
fn run_installer(installer: &Path, directory: &Path) -> Result<(), String> {
    let status = Command::new(installer)
        .args([
            "/SP-",
            "/SILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/NOCLOSEAPPLICATIONS",
        ])
        .arg(format!("/DIR={}", directory.display()))
        .status()
        .map_err(|error| format!("启动 Windows 安装程序失败: {error}"))?;
    if !status.success() {
        return Err(format!(
            "Windows 安装程序退出码为 {}",
            status.code().unwrap_or(-1)
        ));
    }
    Ok(())
}

/// 【版本更新】【版本核对】执行 target 的版本查询，只有程序成功加载且版本等于 version 时才允许重启
fn verify_version(target: &Path, version: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let output = Command::new(target)
        .arg("--version")
        .current_dir(target.parent().ok_or("安装目录无效")?)
        .creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW)
        .output()
        .map_err(|error| format!("启动新版主程序失败: {error}"))?;
    let reported = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() || reported.trim() != format!("mark-shot {version}") {
        return Err(format!(
            "更新后主程序版本与 v{version} 不符，请检查安装目录"
        ));
    }
    Ok(())
}

/// 【版本更新】【重新启动】从 target 所在目录恢复用户启用的后台服务，返回创建进程的结果
fn restart(target: &Path) -> Result<(), String> {
    if !crate::config::preferences::current().desktop.enabled() {
        return Ok(());
    }
    let mut start = command(target, crate::features::desktop::ARG);
    start.current_dir(target.parent().ok_or("安装目录无效")?);
    spawn(start)
        .map(|_| ())
        .map_err(|error| format!("重启 Windows 后台服务失败: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【版本更新测试】【清理范围】无参数，确认绝对路径、越界路径和没有助手的普通目录不会被清理
    #[test]
    fn cleanup_rejects_unrelated_directories() {
        let dir = tempfile::Builder::new()
            .prefix("mark-shot-update-")
            .rand_bytes(16)
            .tempdir()
            .unwrap();
        let name = dir.path().file_name().unwrap().to_str().unwrap();
        assert_eq!(staging_path(name).unwrap(), dir.path());
        assert!(staging_path(dir.path().to_str().unwrap()).is_err());
        assert!(staging_path(&format!("{name}\\..")).is_err());
        assert!(cleanup(vec!["1".into(), name.into()]).is_err());
        assert!(dir.path().exists());
    }
}
