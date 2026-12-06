//! 【录制后台】【无窗口等待】界面关闭后保持进程与命令服务，录制结束时通知结果

use super::host::Shared;
use crate::features::recording::Status;
use std::time::Duration;

/// 轮询工作线程是否结束的间隔，暂停、继续与停止由命令服务线程即时处理
const POLL: Duration = Duration::from_millis(100);
/// 录制结束后保留命令服务的时间，让打开中的截图界面读到最终状态
const LINGER: Duration = Duration::from_millis(2500);

/// 【录制后台】【等待结束】按 host 阻塞到工作线程完成采集与导出，保存期间在独立线程展示提示并在结束时立即关闭，返回最终状态
pub(super) fn wait(host: &Shared) -> Status {
    let mut saving_notice: Option<(super::notice::Cancel, std::thread::JoinHandle<()>)> = None;
    loop {
        let (active, phase) = {
            let host = host.borrow();
            (host.active(), host.snapshot().phase)
        };
        if !active {
            break;
        }
        if saving_notice.is_none() && phase == "saving" {
            let cn =
                crate::ui::language::Language::current() == crate::ui::language::Language::Chinese;
            let cancel = super::notice::Cancel::default();
            let worker_cancel = cancel.clone();
            let title = if cn {
                "正在停止并保存录制…".to_owned()
            } else {
                "Stopping and saving recording…".to_owned()
            };
            let handle = std::thread::spawn(move || {
                let _ = super::notice::run_cancelable(
                    title,
                    String::new(),
                    String::new(),
                    false,
                    worker_cancel,
                );
            });
            saving_notice = Some((cancel, handle));
        }
        std::thread::sleep(POLL);
    }
    if let Some((cancel, handle)) = saving_notice {
        cancel.close();
        let _ = handle.join();
    }
    host.borrow().snapshot()
}

/// 【录制后台】【完成通知】按 status 显示原生结果浮窗，窗口不可用时退回桌面通知，无返回值
pub(super) fn finished(status: &Status) {
    let cn = crate::ui::language::Language::current() == crate::ui::language::Language::Chinese;
    if status.phase == "failed" {
        let detail = if status.detail.trim().is_empty() {
            if cn {
                "录制未能完成".into()
            } else {
                "Recording failed".into()
            }
        } else {
            status.detail.clone()
        };
        log::info!("【屏幕录制】【录制失败】{detail}");
        let shown = super::notice::run(
            if cn {
                "录制失败".into()
            } else {
                "Recording failed".into()
            },
            detail.clone(),
            String::new(),
            true,
        )
        .is_ok();
        if !shown {
            crate::backend::notify::send_blocking(crate::backend::notify::Notice::RecordingFailed(
                detail,
            ));
            std::thread::sleep(LINGER);
        }
        return;
    }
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
