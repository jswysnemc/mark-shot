//! 【录制导出】【AV1 转码】使用独立输出文件，完成后沿用录制目录的独占发布流程

use super::{Command, Output, Receiver};
use crate::config::recording::Recording;
use std::{process::Stdio, sync::mpsc::RecvTimeoutError, time::Duration};

#[cfg(test)]
mod tests;

/// 【录制导出】【成品转码】按 config 将 output 中的工作视频转为 AV1，响应 commands 取消请求，返回发布结果
pub(super) fn convert(
    config: &Recording,
    output: &Output,
    commands: &Receiver<Command>,
) -> Result<(), String> {
    // 1. 【录制导出】【参数隔离】逐项传递已验证的编码选项，固定输入输出和音轨映射
    let destination = output.directory.join(format!("export.{}", config.format));
    let mut command = std::process::Command::new("ffmpeg");
    command
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-n", "-i"])
        .arg(&output.video)
        .args([
            "-map",
            "0:v:0",
            "-map",
            "0:a?",
            "-c:a",
            "copy",
            "-c:v",
            "libaom-av1",
        ])
        .args(config.av1_options()?)
        .arg(&destination)
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    let mut child = command
        .spawn()
        .map_err(|error| format!("FFmpeg (libaom-av1): {error}"))?;
    // 2. 【录制导出】【停止回收】停止或控制器退出时等待子进程结束，保留工作视频用于恢复
    loop {
        match commands.recv_timeout(Duration::from_millis(100)) {
            Ok(Command::Stop) | Err(RecvTimeoutError::Disconnected) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("已取消 / Cancelled".into());
            }
            _ => {}
        }
        match child.try_wait() {
            Ok(None) => continue,
            Ok(Some(status)) if status.success() => return output.publish(&destination),
            Ok(Some(status)) => return Err(format!("FFmpeg (libaom-av1): {status}")),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error.to_string());
            }
        }
    }
}
