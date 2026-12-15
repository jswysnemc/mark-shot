//! 【录制导出】【成品转换】默认在进程内封装或导出 GIF，仅显式选择 AV1 时调用系统 FFmpeg

mod av1;

use super::{
    Command,
    backend::{self, Shared},
    output::Output,
};
use std::sync::mpsc::Receiver;

/// 【录制导出】【成品生成】按 config 导出 output，commands 提供取消，status 显示阶段，成功后原子发布
pub(super) fn finish(
    config: &crate::config::recording::Recording,
    output: &Output,
    commands: &Receiver<Command>,
    status: &Shared,
) -> Result<(), String> {
    if config.export_av1() {
        let elapsed = status.lock().unwrap().elapsed_ms;
        backend::publish(status, "saving", "AV1 · FFmpeg", elapsed);
        return av1::convert(config, output, commands).map_err(|error| {
            format!("AV1 导出失败，保留原视频 / AV1 export failed; video retained: {error}")
        });
    }
    if config.format == "mp4" {
        return output.publish(&output.video);
    }
    let destination = output.directory.join(format!("export.{}", config.format));
    let media = shot_media::Media::load()?;
    media
        .export(
            &output.video,
            &destination,
            (config.format == "gif").then_some(config.gif_fps),
            || matches!(commands.try_recv(), Ok(Command::Stop)),
        )
        .map_err(|error| {
            format!("导出失败，原始视频保留 / Export failed; video retained: {error}")
        })?;
    let elapsed = status.lock().unwrap().elapsed_ms;
    backend::publish(status, "saving", "", elapsed);
    output.publish(&destination)
}
