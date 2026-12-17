//! 【版本更新】【安装执行】按当前平台与安装方式执行安全升级，避免与系统包管理器冲突

use std::{
    fs,
    path::{Path, PathBuf},
};

#[cfg(not(target_os = "windows"))]
use std::process::{Command, Stdio};

use super::{
    download::{Progress, download_verified_with_progress},
    install::{Environment, InstallKind},
    release::{Release, select_asset},
};

/// 【版本更新】【执行结果】描述更新安装完成、已交接外部安装器或由包管理器托管的结果
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyOutcome {
    Updated {
        version: String,
        relaunch_scheduled: bool,
        message: String,
    },
    ExternallyManaged {
        version: String,
        hint: String,
        release_url: String,
    },
}

/// 【版本更新】【执行升级】按 release 与 env 下载校验官方资产并按安装方式完成替换或拉起安装程序
pub fn apply(release: &Release, env: &Environment, chinese: bool) -> Result<ApplyOutcome, String> {
    apply_with_progress(release, env, chinese, &mut |_| {})
}

/// 【版本更新】【执行进度】下载并安装 release，同时把下载字节进度交给调用方，返回升级结果
pub fn apply_with_progress(
    release: &Release,
    env: &Environment,
    chinese: bool,
    progress: &mut impl FnMut(Progress),
) -> Result<ApplyOutcome, String> {
    if env.kind == InstallKind::MacOS {
        let asset = select_asset(release, env).ok_or_else(|| env.missing_macos_package(chinese))?;
        return Ok(ApplyOutcome::ExternallyManaged {
            version: release.version.to_string(),
            hint: if chinese {
                format!("请从发布页下载并安装 {}", asset.name)
            } else {
                format!("Download and install {} from the release page", asset.name)
            },
            release_url: release.html_url.clone(),
        });
    }
    if env.kind.is_externally_managed() {
        let hint = env
            .kind
            .external_upgrade_hint(chinese)
            .unwrap_or_default()
            .to_owned();
        return Ok(ApplyOutcome::ExternallyManaged {
            version: release.version.to_string(),
            hint,
            release_url: release.html_url.clone(),
        });
    }
    let asset = select_asset(release, env)
        .ok_or_else(|| format!("未在 {} 中找到适配当前系统与架构的安装包", release.tag))?;
    // 1. 【版本更新】【独立暂存】每次更新使用新目录，下载与解包失败时自动清理
    let directory = tempfile::Builder::new()
        .prefix("mark-shot-update-")
        .rand_bytes(16)
        .tempdir()
        .map_err(|error| format!("创建更新暂存目录失败: {error}"))?;
    let staging = directory.path();
    let downloaded = download_verified_with_progress(asset, staging, &mut *progress)?;
    progress(Progress::Installing);
    let version = release.version.to_string();
    match env.kind {
        InstallKind::WindowsInstaller | InstallKind::WindowsPortable => {
            #[cfg(windows)]
            {
                super::windows::schedule(&downloaded, staging, env, &version)?;
                // 2. 【版本更新】【清理交接】仅当助手已接管任务时移交目录所有权
                let _ = directory.keep();
                Ok(ApplyOutcome::Updated {
                    message: if chinese {
                        format!("已将 v{version} 交给更新助手，安装完成后将自动重启")
                    } else {
                        format!("Installing v{version}. Mark Shot will restart after installation.")
                    },
                    version,
                    relaunch_scheduled: true,
                })
            }
            #[cfg(not(windows))]
            Err("Windows 更新仅支持 Windows".into())
        }
        InstallKind::LinuxAppImage => apply_linux_appimage(&downloaded, &version, chinese),
        InstallKind::LinuxPortable => {
            apply_linux_portable(&downloaded, staging, env, &version, chinese)
        }
        InstallKind::LinuxDeb => apply_linux_deb(&downloaded, &version, chinese),
        InstallKind::LinuxRpm => apply_linux_rpm(&downloaded, &version, chinese),
        InstallKind::MacOS
        | InstallKind::LinuxAur
        | InstallKind::LinuxFlatpak
        | InstallKind::LinuxNix => Ok(ApplyOutcome::ExternallyManaged {
            version: release.version.to_string(),
            hint: env
                .kind
                .external_upgrade_hint(chinese)
                .unwrap_or_default()
                .to_owned(),
            release_url: release.html_url.clone(),
        }),
    }
}

/// 【版本更新】【安全解压】将 zip_path 安全解压至 destination，拒绝任何路径穿越条目，返回包含目标可执行文件的目录
#[cfg(any(windows, test))]
pub(crate) fn extract_zip_safely(zip_path: &Path, destination: &Path) -> Result<PathBuf, String> {
    let file = fs::File::open(zip_path).map_err(|error| format!("打开更新压缩包失败: {error}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|error| format!("解析更新压缩包失败: {error}"))?;
    fs::create_dir_all(destination).map_err(|error| format!("创建解压目录失败: {error}"))?;
    let mut exe_parent = None;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("读取压缩包条目失败: {error}"))?;
        let Some(relative) = entry.enclosed_name() else {
            return Err("压缩包包含非法路径条目，已中止更新".into());
        };
        if relative
            .components()
            .any(|part| !matches!(part, std::path::Component::Normal(_)))
            || entry.name().contains(':')
            || entry.is_symlink()
        {
            return Err("压缩包包含非法路径条目，已中止更新".into());
        }
        let target = destination.join(&relative);
        if entry.is_dir() {
            fs::create_dir_all(&target).map_err(|error| format!("创建目录失败: {error}"))?;
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|error| format!("创建父目录失败: {error}"))?;
            }
            let mut out = fs::File::create_new(&target)
                .map_err(|error| format!("写出解压文件失败: {error}"))?;
            std::io::copy(&mut entry, &mut out)
                .map_err(|error| format!("解压文件数据失败: {error}"))?;
            if target
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.eq_ignore_ascii_case("mark-shot.exe"))
            {
                if exe_parent.is_some() || entry.size() == 0 {
                    return Err("便携包主程序重复或为空".into());
                }
                exe_parent = target.parent().map(Path::to_path_buf);
            }
        }
    }
    exe_parent.ok_or_else(|| "便携包中未找到 mark-shot.exe".into())
}

/// 【版本更新】【安全解包】将 tar.gz 归档安全解压到 destination，阻止绝对路径与父目录穿越，返回包含主程序的目录
#[cfg(not(target_os = "windows"))]
pub(crate) fn extract_tar_gz_safely(
    archive_path: &Path,
    destination: &Path,
) -> Result<PathBuf, String> {
    use std::path::Component;
    let file =
        fs::File::open(archive_path).map_err(|error| format!("打开更新归档失败: {error}"))?;
    let decoder = flate2::read::GzDecoder::new(file);
    let mut archive = tar::Archive::new(decoder);
    fs::create_dir_all(destination).map_err(|error| format!("创建解压目录失败: {error}"))?;
    let mut binary_dir = None;
    let entries = archive
        .entries()
        .map_err(|error| format!("读取归档目录失败: {error}"))?;
    for entry in entries {
        let mut entry = entry.map_err(|error| format!("读取归档条目失败: {error}"))?;
        let path = entry
            .path()
            .map_err(|error| format!("解析归档路径失败: {error}"))?
            .into_owned();
        if path.is_absolute()
            || path
                .components()
                .any(|component| matches!(component, Component::ParentDir | Component::Prefix(_)))
        {
            return Err("归档包含非法路径条目，已中止更新".into());
        }
        let target = destination.join(&path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| format!("创建目录失败: {error}"))?;
        }
        entry
            .unpack(&target)
            .map_err(|error| format!("解包文件失败: {error}"))?;
        if target
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name == "mark-shot")
            && target.is_file()
        {
            binary_dir = target.parent().map(Path::to_path_buf);
        }
    }
    binary_dir.ok_or_else(|| "便携压缩包中未找到 mark-shot 可执行文件".into())
}

/// 【版本更新】【AppImage 替换】校验后写入目标同目录临时文件并原子覆盖当前 AppImage，返回升级结果
fn apply_linux_appimage(
    downloaded: &Path,
    version: &str,
    chinese: bool,
) -> Result<ApplyOutcome, String> {
    #[cfg(not(target_os = "windows"))]
    {
        use std::os::unix::fs::PermissionsExt;
        let target = std::env::var_os("APPIMAGE")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| "缺少 APPIMAGE 环境变量，无法定位当前 AppImage 文件".to_owned())?;
        let parent = target
            .parent()
            .ok_or_else(|| "无法定位 AppImage 所在目录".to_owned())?;
        let next = parent.join(format!(".mark-shot-update-{version}.AppImage.tmp"));
        fs::copy(downloaded, &next).map_err(|error| format!("复制新 AppImage 失败: {error}"))?;
        fs::set_permissions(&next, fs::Permissions::from_mode(0o755))
            .map_err(|error| format!("设置 AppImage 可执行权限失败: {error}"))?;
        fs::rename(&next, &target).map_err(|error| {
            let _ = fs::remove_file(&next);
            format!("替换 AppImage 失败: {error}")
        })?;
        Ok(ApplyOutcome::Updated {
            version: version.to_owned(),
            relaunch_scheduled: false,
            message: if chinese {
                format!("已更新 AppImage 至 v{version}，请重新启动应用以生效")
            } else {
                format!("Updated AppImage to v{version}; restart Mark Shot to use the new version")
            },
        })
    }
    #[cfg(target_os = "windows")]
    {
        let _ = (downloaded, version, chinese);
        Err("AppImage 更新仅支持 Linux".into())
    }
}

/// 【版本更新】【Linux 便携版替换】安全解包 tar.gz 并原子替换当前可执行文件及同目录共享媒体库
fn apply_linux_portable(
    downloaded: &Path,
    staging: &Path,
    env: &Environment,
    version: &str,
    chinese: bool,
) -> Result<ApplyOutcome, String> {
    #[cfg(not(target_os = "windows"))]
    {
        use std::os::unix::fs::PermissionsExt;
        let current_exe = env
            .exe_path
            .as_deref()
            .ok_or_else(|| "无法确定当前程序路径".to_owned())?;
        let target_dir = current_exe
            .parent()
            .ok_or_else(|| "无法确定当前程序目录".to_owned())?;
        let extracted = extract_tar_gz_safely(downloaded, &staging.join("extracted"))?;
        // 1. 【版本更新】【文件替换】先替换主程序，再同步便携目录内的私有共享库（如 libmarkshot-media.so）
        let new_bin = extracted.join("mark-shot");
        let staged_bin = target_dir.join(format!(".mark-shot-update-{version}.tmp"));
        fs::copy(&new_bin, &staged_bin)
            .map_err(|error| format!("写入新版本二进制失败（请检查目录写权限）: {error}"))?;
        fs::set_permissions(&staged_bin, fs::Permissions::from_mode(0o755))
            .map_err(|error| format!("设置可执行权限失败: {error}"))?;
        fs::rename(&staged_bin, current_exe).map_err(|error| {
            let _ = fs::remove_file(&staged_bin);
            format!("替换可执行文件失败: {error}")
        })?;
        if let Ok(entries) = fs::read_dir(&extracted) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if name_str.ends_with(".so") || name_str.contains(".so.") {
                    let dst = target_dir.join(&name);
                    let tmp = target_dir.join(format!(".{name_str}.update.tmp"));
                    if fs::copy(entry.path(), &tmp).is_ok() {
                        let _ = fs::rename(&tmp, &dst);
                    }
                }
            }
        }
        Ok(ApplyOutcome::Updated {
            version: version.to_owned(),
            relaunch_scheduled: false,
            message: if chinese {
                format!("已更新便携版至 v{version}，请重新启动应用以生效")
            } else {
                format!("Updated portable binary to v{version}; restart Mark Shot to apply")
            },
        })
    }
    #[cfg(target_os = "windows")]
    {
        let _ = (downloaded, staging, env, version, chinese);
        Err("Linux 便携版更新仅支持 Linux".into())
    }
}

/// 【版本更新】【DEB 升级】通过 pkexec 或 sudo 调用系统包管理器安装校验后的 DEB 包，返回结果
fn apply_linux_deb(
    downloaded: &Path,
    version: &str,
    chinese: bool,
) -> Result<ApplyOutcome, String> {
    let status = run_privileged_package_install(&["apt-get", "install", "-y"], downloaded)?;
    if !status {
        return Err("系统包管理器未完成 DEB 安装（可能已取消授权）".into());
    }
    Ok(ApplyOutcome::Updated {
        version: version.to_owned(),
        relaunch_scheduled: false,
        message: if chinese {
            format!("已通过系统包管理器升级至 v{version}，请重新启动应用")
        } else {
            format!("Upgraded to v{version} via system package manager; please restart Mark Shot")
        },
    })
}

/// 【版本更新】【RPM 升级】按系统可用的 dnf/zypper/rpm 通过 pkexec 或 sudo 安装校验后的 RPM 包，返回结果
fn apply_linux_rpm(
    downloaded: &Path,
    version: &str,
    chinese: bool,
) -> Result<ApplyOutcome, String> {
    let command: &[&str] = if command_exists("dnf") {
        &["dnf", "install", "-y"]
    } else if command_exists("zypper") {
        &[
            "zypper",
            "--non-interactive",
            "install",
            "--allow-unsigned-rpm",
        ]
    } else {
        &["rpm", "-Uvh"]
    };
    let status = run_privileged_package_install(command, downloaded)?;
    if !status {
        return Err("系统包管理器未完成 RPM 安装（可能已取消授权）".into());
    }
    Ok(ApplyOutcome::Updated {
        version: version.to_owned(),
        relaunch_scheduled: false,
        message: if chinese {
            format!("已通过系统包管理器升级至 v{version}，请重新启动应用")
        } else {
            format!("Upgraded to v{version} via system package manager; please restart Mark Shot")
        },
    })
}

/// 【版本更新】【命令探测】判断 program 是否位于当前 PATH 中，返回是否存在
fn command_exists(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
}

/// 【版本更新】【提权安装】优先通过 pkexec 图形提权，其次 sudo 执行系统包安装命令，返回是否成功退出
fn run_privileged_package_install(command: &[&str], package: &Path) -> Result<bool, String> {
    #[cfg(not(target_os = "windows"))]
    {
        let elevator = if nix::unistd::Uid::effective().is_root() {
            None
        } else if command_exists("pkexec") {
            Some("pkexec")
        } else if command_exists("sudo") {
            Some("sudo")
        } else {
            return Err("未找到 pkexec 或 sudo，请手动执行安装脚本或包管理器升级".into());
        };
        let mut child = match elevator {
            Some(tool) => {
                let mut cmd = Command::new(tool);
                cmd.args(command).arg(package);
                cmd
            }
            None => {
                let mut cmd = Command::new(command[0]);
                cmd.args(&command[1..]).arg(package);
                cmd
            }
        };
        let status = child
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status()
            .map_err(|error| format!("启动包管理器升级失败: {error}"))?;
        Ok(status.success())
    }
    #[cfg(target_os = "windows")]
    {
        let _ = (command, package);
        Err("系统包管理器升级仅支持 Linux".into())
    }
}
