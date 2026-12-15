//! 【录制导出测试】【真实媒体】独立检查导出编码、音频保留和取消恢复

use super::*;
use std::{process::Command as Process, sync::mpsc};

/// 【录制导出测试】【短片】按 output 创建含音频的短视频，失败中断测试，无返回值
fn sample(output: &Output) {
    assert!(
        Process::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=s=128x96:r=10:d=0.5",
                "-f",
                "lavfi",
                "-i",
                "sine=d=0.5",
                "-c:v",
                "mpeg4",
                "-c:a",
                "aac",
            ])
            .arg(&output.video)
            .status()
            .unwrap()
            .success()
    );
}

/// 【录制导出测试】【编码核对】无参数，通过 ffprobe 检查两种容器的实际编码和音轨，取消时不发布
#[test]
#[ignore = "requires ffmpeg with libaom-av1 and ffprobe"]
fn av1_export_preserves_audio_and_recovers_on_cancel() {
    let root = tempfile::tempdir().unwrap();
    let mut config = Recording {
        video_codec: "av1".into(),
        ffmpeg_args: "-crf 29 -cpu-used 8 -threads 2".into(),
        directory: root.path().to_string_lossy().into(),
        ..Default::default()
    };
    let (sender, receiver) = mpsc::channel();
    for format in ["mp4", "mkv"] {
        config.format = format.into();
        let output = Output::create(&config).unwrap();
        sample(&output);
        super::super::finish(&config, &output, &receiver, &Default::default()).unwrap();
        assert!(!output.directory.exists());
        let result = Process::new("ffprobe")
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=codec_name",
                "-of",
                "csv=p=0",
            ])
            .arg(output.destination)
            .output()
            .unwrap();
        assert!(result.status.success());
        let streams = String::from_utf8(result.stdout).unwrap();
        assert_eq!(streams.lines().collect::<Vec<_>>(), ["av1", "aac"]);
    }
    let output = Output::create(&config).unwrap();
    sample(&output);
    sender.send(Command::Stop).unwrap();
    assert!(convert(&config, &output, &receiver).is_err());
    assert!(output.video.is_file());
    assert!(!output.destination.exists());
}
