#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

/// 【应用】【启动】读取系统命令行并执行应用入口；失败时返回非零退出码
fn main() {
    // 1. 【Windows启动】【终端输出】图形子系统进程连接到父控制台，使 --help 等终端命令输出可见
    #[cfg(target_os = "windows")]
    {
        unsafe {
            windows_sys::Win32::System::Console::AttachConsole(
                windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS,
            );
        }
    }
    let mut arguments: Vec<_> = std::env::args_os().skip(1).collect();
    // 1. 【Windows启动】【默认后台】双击启动托盘服务，显式截图和内部任务保持原有入口
    if cfg!(target_os = "windows") && arguments.is_empty() {
        arguments.push("--background".into());
    }
    if let Err(error) = mark_shot::cli::run(arguments) {
        eprintln!("mark-shot: {error}");
        std::process::exit(1);
    }
}
