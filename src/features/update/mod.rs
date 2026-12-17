//! 【版本更新】【功能入口】统一提供版本检测、周期后台巡检、一键升级与命令行子入口

pub mod apply;
pub mod download;
pub mod install;
#[cfg(all(test, not(target_os = "windows")))]
#[path = "windows/portable.rs"]
mod portable;
pub mod release;
pub mod state;
pub mod version;
#[cfg(target_os = "windows")]
pub(crate) mod windows;

#[cfg(test)]
mod tests;

use crate::AppResult;
use install::Environment;
use release::{Release, select_asset, summarize_notes};
use state::UpdateState;
use version::Version;

/// 【版本更新】【检测结果】返回当前版本与最新稳定版本的比对状态
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckResult {
    UpToDate {
        current: Version,
    },
    Available {
        current: Version,
        release: Release,
        skipped: bool,
    },
}

/// 【版本更新】【立即检测】按 endpoint 与 skipped_version 查询最新版本并更新本地状态，返回检测结果
pub fn check_now(endpoint: &str, skipped_version: &str) -> Result<CheckResult, String> {
    let current = Version::current();
    let release = release::fetch_latest(endpoint)?;
    let mut state = UpdateState::load();
    state.last_checked_unix = UpdateState::now_unix();
    state.cached_latest_version = release.version.to_string();
    state.cached_release_url = release.html_url.clone();
    state.cached_notes = summarize_notes(&release.notes, 6, 360);
    state.save();
    if release.version > current {
        let skipped = release.version.matches_text(skipped_version);
        Ok(CheckResult::Available {
            current,
            release,
            skipped,
        })
    } else {
        Ok(CheckResult::UpToDate { current })
    }
}

/// 【版本更新】【后台巡检结果】供桌面常驻服务决定是否发送新版本通知或触发静默自动更新
#[derive(Debug, Clone)]
pub struct BackgroundOutcome {
    pub latest_version: Option<String>,
    pub notify_summary: Option<String>,
    pub auto_updated_message: Option<String>,
}

/// 【版本更新】【后台周期检查】按 config 决定是否执行周期查询；满足条件时通知或执行安全自动更新
pub fn check_background(
    config: &crate::config::Update,
) -> Result<Option<BackgroundOutcome>, String> {
    if !config.check_enabled {
        return Ok(None);
    }
    let now = UpdateState::now_unix();
    let mut state = UpdateState::load();
    if !state.is_due(now, config.interval_secs()) {
        // 1. 【版本更新】【缓存沿用】未到下次检查时间时沿用本地已知新版本状态供托盘展示
        let current = Version::current();
        let cached = Version::parse(&state.cached_latest_version)
            .filter(|latest| *latest > current && !latest.matches_text(&config.skipped_version))
            .map(|latest| latest.to_string());
        return Ok(Some(BackgroundOutcome {
            latest_version: cached,
            notify_summary: None,
            auto_updated_message: None,
        }));
    }
    let endpoint = config.resolved_endpoint();
    let result = check_now(&endpoint, &config.skipped_version)?;
    match result {
        CheckResult::UpToDate { .. } => Ok(Some(BackgroundOutcome {
            latest_version: None,
            notify_summary: None,
            auto_updated_message: None,
        })),
        CheckResult::Available {
            release, skipped, ..
        } => {
            if skipped {
                return Ok(Some(BackgroundOutcome {
                    latest_version: None,
                    notify_summary: None,
                    auto_updated_message: None,
                }));
            }
            let version_text = release.version.to_string();
            let env = Environment::detect();
            let chinese =
                crate::ui::language::Language::current() == crate::ui::language::Language::Chinese;
            // 2. 【版本更新】【自动升级】仅当用户显式开启 auto_install 且安装方式免提权安全时自动执行
            if config.auto_install
                && env.kind.supports_unattended_update()
                && select_asset(&release, &env).is_some()
            {
                match apply::apply(&release, &env, chinese) {
                    Ok(apply::ApplyOutcome::Updated { message, .. }) => {
                        state = UpdateState::load();
                        state.last_notified_version = version_text.clone();
                        state.save();
                        return Ok(Some(BackgroundOutcome {
                            latest_version: Some(version_text),
                            notify_summary: None,
                            auto_updated_message: Some(message),
                        }));
                    }
                    Ok(apply::ApplyOutcome::ExternallyManaged { .. }) => {}
                    Err(error) => {
                        log::error!("【版本更新】【自动安装失败】{error}");
                    }
                }
            }
            state = UpdateState::load();
            let notify_summary = if state.last_notified_version != version_text {
                state.last_notified_version = version_text.clone();
                state.save();
                if env.kind == install::InstallKind::MacOS && select_asset(&release, &env).is_none()
                {
                    Some(env.missing_macos_package(chinese))
                } else {
                    Some(summarize_notes(&release.notes, 3, 180))
                }
            } else {
                None
            };
            Ok(Some(BackgroundOutcome {
                latest_version: Some(version_text),
                notify_summary,
                auto_updated_message: None,
            }))
        }
    }
}

/// 【版本更新】【跳过版本】将 version 规范化后写入当前配置文件的 update.skipped_version，返回保存结果
pub fn skip_version(version: &str) -> AppResult {
    let trimmed = version.trim();
    let normalized = if trimmed.is_empty() {
        String::new()
    } else {
        Version::parse(trimmed)
            .ok_or_else(|| format!("无效版本号: {trimmed}"))?
            .to_string()
    };
    let path = crate::config::preferences::path()?;
    crate::config::preferences::write(&path, "update", "skipped_version", normalized.into())?;
    crate::config::preferences::reload(&path)?;
    Ok(())
}

/// 【版本更新】【命令行检查】执行 --check-update 并输出当前版本、安装方式与更新日志摘要，返回执行结果
pub fn cli_check() -> AppResult {
    let config = crate::config::preferences::current();
    let env = Environment::detect();
    let chinese =
        crate::ui::language::Language::current() == crate::ui::language::Language::Chinese;
    let endpoint = config.update.resolved_endpoint();
    match check_now(&endpoint, &config.update.skipped_version)? {
        CheckResult::UpToDate { current } => {
            println!(
                "mark-shot v{current} ({}) - {}",
                env.kind.label(chinese),
                if chinese {
                    "已是最新稳定版本"
                } else {
                    "already up to date"
                }
            );
        }
        CheckResult::Available {
            current,
            release,
            skipped,
        } => {
            println!(
                "Current: v{current} ({})\nLatest:  v{}{}\nRelease: {}",
                env.kind.label(chinese),
                release.version,
                if skipped { " (skipped)" } else { "" },
                release.html_url
            );
            if let Some(asset) = select_asset(&release, &env) {
                println!("Asset:   {}", asset.name);
            } else if env.kind == install::InstallKind::MacOS {
                println!("{}", env.missing_macos_package(chinese));
            } else if let Some(hint) = env.kind.external_upgrade_hint(chinese) {
                println!("Note:    {hint}");
            }
            let summary = summarize_notes(&release.notes, 8, 600);
            if !summary.is_empty() {
                println!("\n{summary}");
            }
        }
    }
    Ok(())
}

/// 【版本更新】【命令行升级】执行 --update 检查、校验并应用更新，返回执行结果
pub fn cli_update() -> AppResult {
    let config = crate::config::preferences::current();
    let env = Environment::detect();
    let chinese =
        crate::ui::language::Language::current() == crate::ui::language::Language::Chinese;
    let endpoint = config.update.resolved_endpoint();
    match check_now(&endpoint, "")? {
        CheckResult::UpToDate { current } => {
            println!(
                "mark-shot v{current} {}",
                if chinese {
                    "已是最新稳定版本"
                } else {
                    "is already up to date"
                }
            );
            Ok(())
        }
        CheckResult::Available { release, .. } => match apply::apply(&release, &env, chinese)? {
            apply::ApplyOutcome::Updated { message, .. } => {
                println!("{message}");
                Ok(())
            }
            apply::ApplyOutcome::ExternallyManaged {
                hint, release_url, ..
            } => {
                println!("{hint}\n{release_url}");
                Ok(())
            }
        },
    }
}

/// 【版本更新】【打开链接】按 url 用系统默认浏览器打开指定发布页面，返回启动结果
pub fn open_url(url: &str) -> AppResult {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("only http(s) URLs can be opened".into());
    }
    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("/usr/bin/open")
            .arg(url)
            .output()?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
        }
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        use std::process::{Command, Stdio};
        let mut child = Command::new("xdg-open")
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        std::thread::spawn(move || {
            if let Err(error) = child.wait() {
                log::error!("【版本更新】【打开发布页】{error}");
            }
        });
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::{
            UI::Shell::ShellExecuteW, UI::WindowsAndMessaging::SW_SHOWNORMAL,
        };
        let target: Vec<_> = url.encode_utf16().chain([0]).collect();
        let action: Vec<_> = "open".encode_utf16().chain([0]).collect();
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                action.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if result as isize <= 32 {
            return Err(format!("cannot open release URL: {}", result as isize).into());
        }
        Ok(())
    }
}
