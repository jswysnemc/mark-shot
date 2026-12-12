//! 【录制后台】【无窗口等待】界面关闭后保持进程与命令服务，录制结束时通知结果

use super::host::Shared;
use crate::features::recording::Status;
use std::time::Duration;

/// 轮询工作线程是否结束的间隔，暂停、继续与停止由命令服务线程即时处理
const POLL: Duration = Duration::from_millis(100);
/// 录制结束后保留命令服务的时间，让打开中的截图界面读到最终状态
const LINGER: Duration = Duration::from_millis(2500);

pub(super) fn wait(host: &Shared) -> Status {
    let host = host.borrow();
    let Some(controller) = host.controller() else {
        return host.snapshot();
    };
    while !controller.finished() {
        if controller.snapshot().phase == "saving" {
            let cn =
                crate::ui::language::Language::current() == crate::ui::language::Language::Chinese;
            let title = if cn {
                "正在停止并保存录制…"
            } else {
                "Stopping and saving recording…"
            };
            let cancel = super::notice::Cancel::default();
            std::thread::scope(|scope| {
                scope.spawn(|| {
                    while !controller.finished() {
                        std::thread::sleep(POLL);
                    }
                    cancel.close();
                });
                let _ = super::notice::run_cancelable(
                    title.into(),
                    String::new(),
                    String::new(),
                    false,
                    cancel.clone(),
                );
            });
            break;
        }
        #[cfg(target_os = "macos")]
        unsafe {
            unsafe extern "C" {
                fn ms_macos_record_wait(seconds: f64);
            }
            ms_macos_record_wait(POLL.as_secs_f64());
        }
        #[cfg(not(target_os = "macos"))]
        std::thread::sleep(POLL);
    }
    host.snapshot()
}

/// 【录制后台】【失败提示】按 detail 分行显示失败原因和可选恢复目录，窗口不可用时发送桌面通知，无返回值
pub(super) fn failed(detail: &str) {
    let cn = crate::ui::language::Language::current() == crate::ui::language::Language::Chinese;
    let title = if cn {
        "录制失败"
    } else {
        "Recording failed"
    };
    let (reason, recovery) = detail.split_once('\n').unwrap_or((detail, ""));
    log::error!("【屏幕录制】【录制失败】{detail}");
    if super::notice::run(title.into(), reason.into(), recovery.into(), true).is_err() {
        crate::backend::notify::send_blocking(crate::backend::notify::Notice::RecordingFailed(
            detail.to_owned(),
        ));
        std::thread::sleep(LINGER);
    }
}

/// 【录制后台】【完成通知】按 status 显示原生结果浮窗，窗口不可用时退回桌面通知，无返回值
pub(super) fn finished(status: &Status) {
    let cn = crate::ui::language::Language::current() == crate::ui::language::Language::Chinese;
    let Some(path) = status.output.as_deref().filter(|path| !path.is_empty()) else {
        return;
    };
    log::info!("【屏幕录制】【录制完成】成品已保存: {path}");
    let name = std::path::Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string());
    let folder = std::path::Path::new(path)
        .parent()
        .map(|folder| folder.to_string_lossy().into_owned())
        .unwrap_or_default();
    let shown = super::notice::run(
        if cn {
            "录制已停止并保存".into()
        } else {
            "Recording stopped and saved".into()
        },
        name,
        folder,
        false,
    )
    .is_ok();
    if !shown {
        crate::backend::notify::send_blocking(crate::backend::notify::Notice::RecordingSaved(
            path.into(),
        ));
        std::thread::sleep(LINGER);
    }
}
