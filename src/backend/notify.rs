#[cfg(target_os = "linux")]
pub mod freedesktop;
#[cfg(target_os = "linux")]
mod temp;
#[cfg(target_os = "windows")]
pub mod windows;

use log::info;
use std::error::Error;
use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;

use crate::backend::{Notifier, initialize_notifier};

/// duration to wait for the desktop notification daemon via DBus.
#[cfg(target_os = "linux")]
const TIMEOUT: Duration = Duration::from_millis(500);
#[cfg(target_os = "macos")]
const TIMEOUT: Duration = Duration::from_secs(10);

/// Windows 首次发送需要初始化 WinRT 并渲染通知图标，允许比 DBus 更长的等待。
#[cfg(target_os = "windows")]
const TIMEOUT: Duration = Duration::from_secs(2);

pub const NO_NOTIFY_ARG: &str = "--nonotify";

pub struct Notification<'a> {
    pub summary: &'static str,
    pub body: String,
    pub error: bool,
    pub file: Option<PathBuf>,
    pub png: Option<&'a [u8]>,
}

pub enum Notice<'a> {
    Saved(PathBuf),
    /// 录制成品已发布到 `PathBuf`
    RecordingSaved(PathBuf),
    /// 【录制通知】【失败提示】录制无法完成时说明原因
    RecordingFailed(String),
    /// 【录制通知】【控制入口】控制面板隐藏后提示截图界面和托盘入口
    RecordingControlsHidden,
    /// Contains `Some(PathBuf)`
    /// if the copied image was also saved to disk,
    /// otherwise the PNG itself, previewed if notif daemon can show it.
    Copied(Option<PathBuf>, Option<&'a [u8]>),
    SaveFailed(String),
    CopyFailed(String),
    PinFailed(String),
    /// 【贴图通知】【置顶引导】当前 Wayland 合成器没有可用的置顶协议时说明安装和菜单入口
    PinTopUnsupported,
    StdoutFailed(String),
    Failed(String),
    TextCopied(String),
    ImageUrlCopied,
    TextInPrimary(String),
    NoText,
    TextFailed(String),
    TextCopyFailed(String),
    /// 【版本更新】【新版本提示】检测到最新稳定版本时通知用户
    UpdateAvailable {
        version: String,
        summary: String,
    },
    /// 【版本更新】【自动升级提示】后台自动完成或已启动升级时通知用户
    UpdateApplied(String),
    #[cfg(windows)]
    UpdateFailed(String),
}

impl<'a> Notice<'a> {
    pub fn spec(self) -> Notification<'a> {
        let mut png = None;
        let (summary, body, error, file) = match self {
            Notice::Saved(path) => (
                "Screenshot saved",
                path.display().to_string(),
                false,
                Some(path),
            ),
            Notice::RecordingSaved(path) => {
                let chinese = crate::ui::language::Language::current()
                    == crate::ui::language::Language::Chinese;
                (
                    if chinese {
                        "录制已保存"
                    } else {
                        "Recording saved"
                    },
                    if chinese {
                        format!("已保存到 {}", path.display())
                    } else {
                        path.display().to_string()
                    },
                    false,
                    Some(path),
                )
            }
            Notice::RecordingFailed(detail) => {
                let chinese = crate::ui::language::Language::current()
                    == crate::ui::language::Language::Chinese;
                (
                    if chinese {
                        "录制失败"
                    } else {
                        "Recording failed"
                    },
                    detail,
                    true,
                    None,
                )
            }
            Notice::RecordingControlsHidden => {
                let chinese = crate::ui::language::Language::current()
                    == crate::ui::language::Language::Chinese;
                let (summary, body) = recording_controls_hidden(chinese);
                (summary, body.into(), false, None)
            }
            Notice::Copied(Some(path), _) => (
                "Screenshot copied",
                format!("Also saved to {}", path.display()),
                false,
                Some(path),
            ),
            Notice::Copied(None, shot) => {
                png = shot;
                ("Screenshot copied", String::new(), false, None)
            }
            Notice::SaveFailed(e) => ("Couldn't save the screenshot", e, true, None),
            Notice::CopyFailed(e) => ("Couldn't copy the screenshot", e, true, None),
            Notice::PinFailed(e) => ("Couldn't pin the screenshot", e, true, None),
            Notice::PinTopUnsupported => {
                let chinese = crate::ui::language::Language::current()
                    == crate::ui::language::Language::Chinese;
                let (title, body) = pin_top_unsupported_notice(chinese);
                (title, body.into(), true, None)
            }
            Notice::StdoutFailed(e) => ("Couldn't write to stdout", e, true, None),
            Notice::Failed(e) => ("Screenshot failed", e, true, None),
            Notice::TextCopied(text) => ("Text copied", preview(&text), false, None),
            Notice::ImageUrlCopied => ("Image URL copied", String::new(), false, None),
            // 1. 【文字识别通知】【平台粘贴】Windows 没有独立主选择区，实际复制到系统剪贴板
            Notice::TextInPrimary(text) => (
                if cfg!(target_os = "windows") {
                    "Text copied"
                } else {
                    "Text ready to paste with the middle click"
                },
                preview(&text),
                false,
                None,
            ),
            Notice::NoText => ("No text found", String::new(), false, None),
            Notice::TextFailed(e) => ("Couldn't read the text", e, true, None),
            Notice::TextCopyFailed(e) => ("Couldn't copy the text", e, true, None),
            Notice::UpdateAvailable { version, summary } => {
                let chinese = crate::ui::language::Language::current()
                    == crate::ui::language::Language::Chinese;
                let (title, body) = update_available_notice(&version, &summary, chinese);
                (title, body, false, None)
            }
            #[cfg(windows)]
            Notice::UpdateFailed(message) => {
                let chinese = crate::ui::language::Language::current()
                    == crate::ui::language::Language::Chinese;
                let title = if chinese {
                    "Mark Shot 更新失败"
                } else {
                    "Mark Shot update failed"
                };
                (title, message, true, None)
            }
            Notice::UpdateApplied(message) => {
                let chinese = crate::ui::language::Language::current()
                    == crate::ui::language::Language::Chinese;
                let title = if chinese {
                    "Mark Shot 正在更新"
                } else {
                    "Mark Shot update"
                };
                (title, message, false, None)
            }
        };
        Notification {
            summary,
            body,
            error,
            file,
            png,
        }
    }
}

/// 【录制通知】【隐藏提示】按 chinese 返回标题与控制入口说明，不包含文件或错误标记
fn recording_controls_hidden(chinese: bool) -> (&'static str, &'static str) {
    if chinese {
        (
            "录制控制面板已隐藏",
            "录制继续进行。可再次进入截图界面，或通过托盘暂停、继续和停止录制。",
        )
    } else {
        (
            "Recording controls hidden",
            "Recording continues. Open the capture interface again or use the tray to pause, resume and stop recording.",
        )
    }
}

/// 【贴图通知】【置顶引导文案】按 chinese 返回扩展安装命令与窗口菜单路径，避免只提示泛化错误
fn pin_top_unsupported_notice(chinese: bool) -> (&'static str, &'static str) {
    if chinese {
        (
            "贴图无法始终置顶",
            "已安装扩展时，重新登录后运行 gnome-extensions enable mark-shot-pin@jswysnemc。未安装时请打开「设置 → 贴图 → Mark Shot Pin 安装引导」。也可从窗口菜单选择「总在最前」。",
        )
    } else {
        (
            "Pins cannot stay on top",
            "If the extension is installed, log in again and run gnome-extensions enable mark-shot-pin@jswysnemc. Otherwise, open Settings → Pinned images → Mark Shot Pin setup guide. You can also choose Always on Top from the window menu.",
        )
    }
}

/// 【版本更新】【通知文案】按 version、summary 与 chinese 组装新版本桌面通知标题与正文
fn update_available_notice(version: &str, summary: &str, chinese: bool) -> (&'static str, String) {
    let title = if chinese {
        "发现 Mark Shot 新版本"
    } else {
        "Mark Shot update available"
    };
    let body = if summary.trim().is_empty() {
        if chinese {
            format!("新版本 v{version} 已发布，可在“设置 → 关于”中查看日志并更新。")
        } else {
            format!("Version v{version} is available. Open Settings -> About to review and update.")
        }
    } else if chinese {
        format!(
            "新版本 v{version} 已发布（设置 → 关于 中可更新）：\n{}",
            preview(summary)
        )
    } else {
        format!(
            "Version v{version} is available (update in Settings -> About):\n{}",
            preview(summary)
        )
    };
    (title, body)
}

fn preview(text: &str) -> String {
    const MAX: usize = 200;
    match text.char_indices().nth(MAX) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_string(),
    }
}

pub struct StderrNotifier;

#[async_trait]
impl Notifier for StderrNotifier {
    async fn notify(&self, n: &Notification<'_>) -> Result<(), Box<dyn Error + Send + Sync>> {
        eprintln!("{}: {}", n.summary, n.body);
        Ok(())
    }
}

pub async fn send(notice: Notice<'_>) {
    if !crate::config::preferences::current().notifications.enabled {
        return;
    }
    let n = notice.spec();
    let sent = tokio::time::timeout(TIMEOUT, initialize_notifier().notify(&n)).await;
    let reason = match sent {
        Ok(Ok(())) => return,
        Ok(Err(e)) => e.to_string(),
        Err(_) => "timed out".to_string(),
    };
    info!("notification failed: {reason}");
    let _ = StderrNotifier.notify(&n).await;
}

/// Dispatches notifications synchronously for non Tokio worker processes
/// Panics if invoked inside an active Tokio context. Avoids `zbus::block_on` to prevent
/// spawning per-core threads.
pub fn send_blocking(notice: Notice<'_>) {
    if !crate::config::preferences::current().notifications.enabled {
        return;
    }
    match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt.block_on(send(notice)),
        Err(_) => {
            let n = notice.spec();
            eprintln!("{}: {}", n.summary, n.body);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【录制通知测试】【隐藏文案】双语提示都明确录制继续，并列出截图界面和托盘控制入口
    #[test]
    fn hidden_controls_notice_explains_both_control_entries() {
        let (title, body) = recording_controls_hidden(true);
        assert!(title.contains("已隐藏"));
        assert!(body.contains("录制继续") && body.contains("截图界面") && body.contains("托盘"));
        let (title, body) = recording_controls_hidden(false);
        assert!(title.contains("hidden"));
        assert!(body.contains("continues") && body.contains("capture") && body.contains("tray"));
        let notice = Notice::RecordingControlsHidden.spec();
        assert!(!notice.error);
        assert!(notice.file.is_none() && notice.png.is_none());
    }

    /// 【贴图通知测试】【置顶引导】双语提示包含扩展安装命令和窗口菜单入口
    #[test]
    fn pin_top_notice_explains_extension_and_window_menu() {
        let (title, body) = pin_top_unsupported_notice(true);
        assert!(title.contains("置顶"));
        assert!(
            body.contains("gnome-extensions enable")
                && body.contains("安装引导")
                && body.contains("窗口菜单")
        );
        let (title, body) = pin_top_unsupported_notice(false);
        assert!(title.contains("top"));
        assert!(
            body.contains("gnome-extensions enable")
                && body.contains("setup guide")
                && body.contains("window menu")
        );
        let notice = Notice::PinTopUnsupported.spec();
        assert!(notice.error);
        assert!(notice.file.is_none() && notice.png.is_none());
    }
}
