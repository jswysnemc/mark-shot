//! 【命令行回归】【原版启动参数】文件默认工具和截图范围别名在创建图形连接之前解析

use super::*;

/// 【命令行回归】【参数转换】按 values 解析原版启动参数，返回实际编辑计划，失败直接暴露解析错误
fn launch(values: &[&str]) -> Launch {
    let parsed = parse(values.iter().map(OsString::from), Instant::now()).unwrap();
    let Command::Editor(launch) = parsed.command else {
        panic!("expected editor launch");
    };
    launch
}

/// 【命令行回归】【原版别名】两种原版范围别名与现有拼写使用相同计划，无参数、无返回值
#[test]
fn original_capture_aliases_match_canonical_flags() {
    for option in ["--all-outputs", "--all-output"] {
        assert!(!launch(&[option]).one_monitor);
    }
    for option in ["--fullscreen", "--full-screen"] {
        assert!(launch(&[option]).fullscreen);
    }
}

/// 【命令行回归】【文件工具入口】原版独立文件工具与普通、全屏工具可共存，无参数、无返回值
#[test]
fn file_default_tool_is_accepted_with_other_startup_tools() {
    let launch = launch(&[
        "--default-tool",
        "pen",
        "--fullscreen-default-tool",
        "ruler",
        "--file-default-tool",
        "rectangle",
        "picture.png",
    ]);
    assert_eq!(launch.image, Some(PathBuf::from("picture.png")));
    assert_eq!(launch.default_tool, Some(crate::tools::Tool::Pen));
    assert_eq!(
        launch.fullscreen_default_tool,
        Some(crate::tools::Tool::Ruler)
    );
    assert_eq!(
        launch.file_default_tool,
        Some(crate::tools::Tool::Rectangle)
    );
}

/// 【命令行回归】【同名范围】同时提供新旧拼写不会遗留未知参数，别名保留与显示器参数的冲突规则，无参数、无返回值
#[test]
fn duplicate_alias_spellings_are_consumed_and_conflicts_remain_rejected() {
    let launch = launch(&[
        "--all-output",
        "--all-outputs",
        "--fullscreen",
        "--full-screen",
    ]);
    assert!(launch.fullscreen && !launch.one_monitor);
    assert!(
        parse(
            [OsString::from("--all-output"), OsString::from("--monitor")],
            Instant::now()
        )
        .is_err()
    );
}

/// 【命令行回归】【非法工具】无效文件工具在参数阶段返回工具错误，不把该参数识别为图片路径，无参数、无返回值
#[test]
fn invalid_file_tool_fails_before_graphics() {
    let error = parse(
        [
            OsString::from("--file-default-tool"),
            OsString::from("unknown"),
        ],
        Instant::now(),
    )
    .unwrap_err();
    assert!(error.to_string().contains("unknown annotation tool"));
}

/// 【命令行回归】【贴图编辑入口】贴图编辑使用独立命令并拒绝与历史编辑同时出现，无参数、无返回值
#[test]
fn pin_edit_snapshot_uses_its_own_command() {
    let parsed = parse([OsString::from("--pin-edit-snapshot")], Instant::now()).unwrap();
    assert!(matches!(parsed.command, Command::PinEditSnapshot));
    assert!(
        parse(
            [
                OsString::from("--pin-edit-snapshot"),
                OsString::from("--history-edit-snapshot"),
            ],
            Instant::now(),
        )
        .is_err()
    );
}

/// 【命令行回归】【通知点击】无参数，通知协议 URI 还原成图片路径并打开编辑器
#[test]
fn toast_protocol_uri_opens_the_encoded_image() {
    let launch = launch(&["mark-shot-toast://open?path=C%3A%5CUsers%5Cme%5Cshot.png"]);
    assert_eq!(launch.image, Some(PathBuf::from("C:\\Users\\me\\shot.png")));
}

/// 【命令行回归】【协议边界】无参数，网络共享、上级目录和选项样式路径不还原，避免任意协议调用读取本地或远程文件
#[test]
fn toast_protocol_rejects_untrusted_paths() {
    for uri in [
        "mark-shot-toast://open?path=%5C%5Cevil%5Cshare%5Cshot.png",
        "mark-shot-toast://open?path=%2F%2Fevil%2Fshare%2Fshot.png",
        "mark-shot-toast://open?path=C%3A%5Cshots%5C..%5CWindows%5Cx.png",
        "mark-shot-toast://open?path=-flag",
        "mark-shot-toast://open?path=relative.png",
        "mark-shot-toast://other?path=C%3A%5Cshots%5Cimage.png",
    ] {
        let launch = launch(&[uri]);
        assert_eq!(launch.image, Some(PathBuf::from(uri)));
    }
}

/// 【命令行回归】【旧版托盘】兼容 Qt 时代自启动残留的 --tray 参数，直接映射到后台常驻入口，无参数、无返回值
#[test]
fn legacy_tray_flag_maps_to_background_service() {
    let parsed = parse([OsString::from("--tray")], Instant::now()).unwrap();
    assert!(matches!(
        parsed.command,
        Command::Internal { kind, args } if kind == crate::features::desktop::ARG && args.is_empty()
    ));
}
