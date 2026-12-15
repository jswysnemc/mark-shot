#[cfg(target_os = "linux")]
mod identity;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod portal;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "linux")]
mod x11;
use super::Reporter;

#[derive(Clone, Debug)]
pub(super) struct Bindings {
    pub capture: String,
    pub active_window: String,
    pub record: String,
    pub stop: String,
    /// 【Windows系统按键】【接管开关】额外接管 Win+Shift+S；其他平台忽略
    pub take_over_win_shift_s: bool,
    /// 【Windows系统按键】【接管开关】额外接管单独的 PrintScreen；其他平台忽略
    pub take_over_print_screen: bool,
}

/// 【全局快捷键】【取消边界】按 bindings 注册全局热键，reporter 交付结果，cancelled 控制释放，无返回值
pub(super) async fn run(
    bindings: Bindings,
    reporter: Reporter,
    cancelled: tokio::sync::watch::Receiver<bool>,
) {
    #[cfg(target_os = "macos")]
    macos::run(bindings, reporter, cancelled).await;
    #[cfg(target_os = "windows")]
    {
        if let Err(error) = windows::run(bindings, reporter.clone(), cancelled).await {
            reporter.status(super::status::Registration::Failed(error));
        }
    }
    // 1. 【全局快捷键】【Windows接管】接管开关只影响 Windows，其他平台显式忽略以保持配置结构一致
    #[cfg(target_os = "linux")]
    let _ = (
        bindings.take_over_win_shift_s,
        bindings.take_over_print_screen,
    );
    #[cfg(target_os = "linux")]
    let registration = async {
        match crate::backend::session::Session::connect_to_env()
            .map_err(|error| error.to_string())?
        {
            crate::backend::session::Session::X11(display) => {
                x11::run(display, &bindings, &reporter).await
            }
            crate::backend::session::Session::Wayland(_) => {
                let kde = crate::backend::wayland::app_identity::current("")
                    == crate::backend::wayland::app_identity::APP_ID;
                let window = (kde && !bindings.active_window.trim().is_empty())
                    .then_some(bindings.active_window.as_str());
                let record =
                    (!bindings.record.trim().is_empty()).then_some(bindings.record.as_str());
                let stop = (!bindings.stop.trim().is_empty()).then_some(bindings.stop.as_str());
                portal::run(&bindings.capture, window, record, stop, &reporter).await
            }
        }
    };
    #[cfg(target_os = "linux")]
    let mut cancelled = cancelled;
    #[cfg(target_os = "linux")]
    tokio::select! {
        result = registration => {
            if let Err(error) = result { reporter.status(super::status::Registration::Failed(error)); }
        }
        _ = cancelled.changed() => {}
    }
}
