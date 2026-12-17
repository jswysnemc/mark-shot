//! 【桌面集成】【常驻服务】托盘和全局按键独立注册，配置变化后释放旧资源再建立新注册

mod actions;
#[cfg(target_os = "windows")]
mod capture_worker;
mod delayed_capture;
mod hotkeys;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod native_thread;
pub mod recording;
#[cfg(target_os = "windows")]
pub(crate) mod standby;
pub mod status;
mod tray;

use crate::config::desktop::Desktop;
use actions::Action;
use notify::Watcher;
use std::path::Path;
use tokio::sync::{mpsc, watch};

pub const ARG: &str = "--background";

enum Event {
    Reload,
    #[cfg(target_os = "macos")]
    RecordingChanged,
    RecordingPoll,
    UpdatePoll,
    UpdateChecked(Result<Option<crate::features::update::BackgroundOutcome>, String>),
    DelayDue,
    Action(Action, Option<String>),
    Status(u64, bool, status::Registration),
}

#[derive(Clone)]
struct Reporter {
    sender: mpsc::UnboundedSender<Event>,
    generation: u64,
    hotkey: bool,
}

impl Reporter {
    /// 【桌面集成】【结果通知】按message通知当前注册状态，旧代次结果由服务丢弃，无返回值
    fn status(&self, message: status::Registration) {
        let _ = self
            .sender
            .send(Event::Status(self.generation, self.hotkey, message));
    }
    /// 【桌面集成】【操作通知】按action提交用户动作，不在系统回调内创建窗口，无返回值
    fn action(&self, action: Action) {
        self.activated(action, None);
    }
    /// 【桌面集成】【激活交付】按action和token向窗口交付系统焦点凭据，无返回值
    fn activated(&self, action: Action, token: Option<String>) {
        let _ = self.sender.send(Event::Action(action, token));
    }
}

struct Worker {
    stop: watch::Sender<bool>,
    task: tokio::task::JoinHandle<()>,
}
impl Worker {
    /// 【桌面集成】【注册释放】消费句柄并等待原生资源释放，无参数，停止请求可取消门户授权等待
    async fn close(self) {
        let _ = self.stop.send(true);
        if let Err(error) = self.task.await {
            log::error!("【桌面集成】【停止注册】{error}");
        }
    }
}

/// 【桌面集成】【按需启动】无参数，按已保存配置启动独立服务，已运行时不创建重复进程
pub fn ensure() -> crate::AppResult {
    let config = crate::config::preferences::current();
    if !config.desktop.enabled() {
        return Ok(());
    }
    let root = status::directory(&crate::config::preferences::path()?)?;
    let lock = crate::utils::platform::open_regular(&root.join("service.lock"), true)?;
    match lock.try_lock() {
        Ok(()) => {
            drop(lock);
            crate::utils::spawn_self(&[ARG], &[])
        }
        Err(std::fs::TryLockError::WouldBlock) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// 【桌面集成】【服务入口】无参数，持有会话锁并驱动异步注册直到退出，返回启动错误
pub fn run() -> crate::AppResult {
    let path = std::path::absolute(crate::config::preferences::path()?)?;
    let root = status::directory(&path)?;
    let lock = crate::utils::platform::open_regular(&root.join("service.lock"), true)?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => return Ok(()),
        Err(error) => return Err(error.into()),
    }
    crate::features::autostart::reconcile(&path);
    if !crate::config::preferences::current().desktop.enabled() {
        // 1. 【桌面启动】【后台入口】明确启动后台时恢复托盘入口，快捷键开关仍采用保存值
        crate::config::preferences::write(&path, "desktop", "tray_enabled", true.into())?;
        crate::config::preferences::reload(&path)?;
    }
    #[cfg(target_os = "macos")]
    return macos::run(&path, &root);
    #[cfg(not(target_os = "macos"))]
    drive(&path, &root)
}

fn drive(path: &Path, root: &Path) -> crate::AppResult {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(serve(path, root))
}

/// 【桌面集成】【默认快捷键】按动作名称返回动作表首项，未知动作返回空值
fn default_shortcut(action: &str) -> String {
    crate::keys::ACTIONS
        .iter()
        .find(|(name, ..)| *name == action)
        .and_then(|(_, _, defaults)| defaults.first().map(|chord| (*chord).to_string()))
        .unwrap_or_default()
}

/// 【桌面集成】【动作快捷键】按当前按键配置返回动作的首选组合，空绑定不注册，非法覆盖回退默认
fn action_shortcut(config: &crate::config::Config, action: &str) -> String {
    let Some(binding) = config.keys.0.get(action) else {
        return default_shortcut(action);
    };
    let chords = binding.chords();
    if chords.is_empty() {
        return String::new();
    }
    if chords.iter().all(|chord| crate::keys::parse(chord).is_ok()) {
        return chords[0].to_string();
    }
    default_shortcut(action)
}

/// 【桌面集成】【事件循环】按path和root加载配置，阻塞等待配置通知或桌面动作，返回资源错误
async fn serve(path: &Path, root: &Path) -> crate::AppResult {
    let parent = path.parent().ok_or("configuration has no parent")?;
    std::fs::create_dir_all(parent)?;
    let (sender, mut receiver) = mpsc::unbounded_channel();
    #[cfg(target_os = "windows")]
    let capture_worker = capture_worker::Worker::new()?;
    let changes = sender.clone();
    let watched = status::config_location(path)?;
    let watched_root = if cfg!(target_os = "macos") {
        root.canonicalize()?
    } else {
        root.to_path_buf()
    };
    let recording_path = watched_root.join(recording::FILE);
    #[cfg(windows)]
    let update_quit =
        crate::features::update::windows::quit_path(&watched_root, &std::env::current_exe()?);
    #[cfg(target_os = "macos")]
    let endpoint = watched_root.join(crate::features::recording::ENDPOINT_FILE);
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        let Ok(event) = event else { return };
        if !(event.kind.is_modify() || event.kind.is_create() || event.kind.is_remove()) {
            return;
        }
        if event.paths.contains(&watched) || event.paths.contains(&recording_path) {
            let _ = changes.send(Event::Reload);
        }
        #[cfg(windows)]
        if event.kind.is_create() && event.paths.contains(&update_quit) {
            let _ = changes.send(Event::Action(Action::Quit, None));
        }
        #[cfg(target_os = "macos")]
        if event.paths.contains(&endpoint) {
            let _ = changes.send(Event::RecordingChanged);
        }
    })?;
    watcher.watch(parent, notify::RecursiveMode::NonRecursive)?;
    watcher.watch(root, notify::RecursiveMode::NonRecursive)?;
    let mut current: Option<Desktop> = None;
    let mut current_record_shortcut = String::new();
    let mut current_stop_shortcut = String::new();
    let mut shortcut_input = false;
    let mut update_config = crate::config::Update::default();
    let mut update_in_flight = false;
    let mut next_update_poll = tokio::time::Instant::now() + std::time::Duration::from_secs(15);
    let mut workers: [Option<Worker>; 2] = [None, None];
    let mut generations = [0, 0];
    let mut status = status::Status::default();
    let mut delayed = delayed_capture::Schedule::default();
    let mut poll_recording = true;
    let mut recording_query = crate::features::recording::status_query::Query::default();
    let (menu_state, _) = watch::channel(tray::menu::State {
        language: crate::ui::language::Language::current(),
        delayed: false,
        recording: tray::recording::State::Unavailable,
        update_available: false,
    });
    sender.send(Event::Reload)?;
    loop {
        let event = tokio::select! {
            biased;
            event = receiver.recv() => match event { Some(event) => event, None => break },
            _ = delayed.wait() => Event::DelayDue,
            _ = tokio::time::sleep(std::time::Duration::from_secs(1)), if shortcut_input => Event::Reload,
            _ = tokio::time::sleep(recording_query.timeout()),
                if poll_recording && current.as_ref().is_some_and(|desktop| desktop.tray_enabled) => Event::RecordingPoll,
            _ = tokio::time::sleep_until(next_update_poll),
                if update_config.check_enabled && !update_in_flight => Event::UpdatePoll,
        };
        match event {
            Event::UpdatePoll => {
                next_update_poll =
                    tokio::time::Instant::now() + std::time::Duration::from_secs(3600);
                update_in_flight = true;
                let cfg = update_config.clone();
                let reply = sender.clone();
                tokio::task::spawn_blocking(move || {
                    let result = crate::features::update::check_background(&cfg);
                    let _ = reply.send(Event::UpdateChecked(result));
                });
            }
            Event::UpdateChecked(result) => {
                update_in_flight = false;
                match result {
                    Ok(Some(outcome)) => {
                        let available = outcome.latest_version.is_some();
                        menu_state.send_if_modified(|state| {
                            if state.update_available == available {
                                return false;
                            }
                            state.update_available = available;
                            true
                        });
                        if let Some(message) = outcome.auto_updated_message {
                            crate::backend::notify::send(
                                crate::backend::notify::Notice::UpdateApplied(message),
                            )
                            .await;
                            #[cfg(target_os = "windows")]
                            // 1. 【版本更新】【服务交接】更新助手等待当前服务退出，通知完成后释放托盘和待命截图进程
                            break;
                        } else if let (Some(version), Some(summary)) =
                            (outcome.latest_version, outcome.notify_summary)
                        {
                            crate::backend::notify::send(
                                crate::backend::notify::Notice::UpdateAvailable {
                                    version,
                                    summary,
                                },
                            )
                            .await;
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        log::error!("【版本更新】【后台检查】{error}");
                    }
                }
            }
            #[cfg(target_os = "macos")]
            Event::RecordingChanged => {
                recording_query = Default::default();
                poll_recording = true;
            }
            Event::RecordingPoll => {
                if let Some(result) = recording_query.poll() {
                    poll_recording = !cfg!(target_os = "macos")
                        || result.as_ref().is_ok_and(|status| status.window_open);
                    let next = match result {
                        Ok(status) => tray::recording::State::from_status(&status),
                        Err(error) => {
                            log::error!("【系统托盘】【录制状态】{error}");
                            tray::recording::State::Unavailable
                        }
                    };
                    menu_state.send_if_modified(|state| {
                        if state.recording == next {
                            return false;
                        }
                        state.recording = next;
                        true
                    });
                }
            }
            Event::Reload => {
                let config = match crate::config::preferences::load(path) {
                    Ok(config) => config,
                    Err(error) => {
                        log::error!("【桌面集成】【读取配置】{error}");
                        continue;
                    }
                };
                let language = crate::ui::language::Language::resolve(
                    std::env::var("MARK_SHOT_LANG").ok().as_deref(),
                    config.ui.mode(config.language.as_deref()),
                    sys_locale::get_locale().as_deref(),
                );
                menu_state.send_if_modified(|state| {
                    if state.language == language {
                        return false;
                    }
                    state.language = language;
                    true
                });
                let record_shortcut = action_shortcut(&config, "record_video");
                let stop_shortcut = action_shortcut(&config, "record_stop");
                update_config = config.update;
                if !update_config.check_enabled {
                    menu_state.send_if_modified(|state| {
                        if !state.update_available {
                            return false;
                        }
                        state.update_available = false;
                        true
                    });
                }
                let next = config.desktop;
                if !next.tray_enabled {
                    delayed.cancel();
                }
                let shortcut_input_now = recording::active(root);
                if current.as_ref() == Some(&next)
                    && record_shortcut == current_record_shortcut
                    && stop_shortcut == current_stop_shortcut
                    && shortcut_input_now == shortcut_input
                {
                    continue;
                }
                for (index, hotkey) in [true, false].into_iter().enumerate() {
                    let changed = current.as_ref().is_none_or(|previous| {
                        if hotkey {
                            previous.shortcuts_enabled != next.shortcuts_enabled
                                || previous.screenshot_shortcut != next.screenshot_shortcut
                                || previous.active_window_shortcut != next.active_window_shortcut
                                || previous.pin_clipboard_shortcut != next.pin_clipboard_shortcut
                                || previous.take_over_win_shift_s != next.take_over_win_shift_s
                                || previous.take_over_print_screen != next.take_over_print_screen
                                || record_shortcut != current_record_shortcut
                                || stop_shortcut != current_stop_shortcut
                                || shortcut_input_now != shortcut_input
                        } else {
                            previous.tray_enabled != next.tray_enabled
                        }
                    });
                    if !changed {
                        continue;
                    }
                    if let Some(worker) = workers[index].take() {
                        worker.close().await;
                    }
                    generations[index] += 1;
                    let enabled = if hotkey {
                        next.shortcuts_enabled
                    } else {
                        next.tray_enabled
                    };
                    let registration = if hotkey {
                        &mut status.shortcuts
                    } else {
                        &mut status.tray
                    };
                    *registration = if enabled {
                        status::Registration::Registering
                    } else {
                        status::Registration::Disabled
                    };
                    if enabled && hotkey && shortcut_input_now {
                        *registration = status::Registration::Paused;
                        continue;
                    }
                    if !enabled {
                        continue;
                    }
                    let (stop, cancelled) = watch::channel(false);
                    let reporter = Reporter {
                        sender: sender.clone(),
                        generation: generations[index],
                        hotkey,
                    };
                    let bindings = hotkeys::Bindings {
                        capture: next.screenshot_shortcut.clone(),
                        active_window: next.active_window_shortcut.clone(),
                        pin: next.pin_clipboard_shortcut.clone(),
                        record: record_shortcut.clone(),
                        stop: stop_shortcut.clone(),
                        #[cfg(windows)]
                        take_over_win_shift_s: next.take_over_win_shift_s,
                        #[cfg(windows)]
                        take_over_print_screen: next.take_over_print_screen,
                    };
                    let menu = menu_state.subscribe();
                    let task = tokio::spawn(async move {
                        if hotkey {
                            hotkeys::run(bindings, reporter, cancelled).await;
                        } else {
                            tray::run(reporter, cancelled, menu).await;
                        }
                    });
                    workers[index] = Some(Worker { stop, task });
                }
                status::write(root, &status)?;
                if !next.enabled() {
                    break;
                }
                current = Some(next);
                current_record_shortcut = record_shortcut;
                current_stop_shortcut = stop_shortcut;
                shortcut_input = shortcut_input_now;
            }
            Event::Status(version, hotkey, message)
                if version == generations[usize::from(!hotkey)] =>
            {
                if hotkey {
                    status.shortcuts = message;
                } else {
                    status.tray = message;
                }
                status::write(root, &status)?;
            }
            Event::Action(Action::Quit, _) => break,
            Event::Action(Action::Delay(seconds), _) => {
                delayed.replace(seconds, std::time::Instant::now())
            }
            Event::Action(Action::CancelDelay, _) => delayed.cancel(),
            Event::DelayDue => {
                if delayed.take_due(std::time::Instant::now())
                    && let Err(error) = crate::utils::spawn_self_activated(
                        Action::Capture.arguments().unwrap(),
                        None,
                    )
                {
                    log::error!("【桌面集成】【延时截图】{error}");
                }
            }
            Event::Action(action, token) => {
                // 1. 【桌面集成】【停止入口】在独立阻塞池查询录制状态，无活动录制时保持静默且不阻塞主异步循环
                if action == Action::StopRecording
                    && !tokio::task::spawn_blocking(crate::features::recording::active)
                        .await
                        .unwrap_or(false)
                {
                    continue;
                }
                let immediate_capture = matches!(
                    action,
                    Action::Capture
                        | Action::Fullscreen
                        | Action::RecordSelect
                        | Action::CaptureWindow
                );
                if immediate_capture {
                    delayed.cancel();
                }
                let Some(args) = action.arguments() else {
                    continue;
                };
                #[cfg(target_os = "windows")]
                let result = if matches!(
                    action,
                    Action::Capture | Action::Fullscreen | Action::RecordSelect
                ) {
                    capture_worker.submit(action)
                } else {
                    crate::utils::spawn_self_activated(args, token.as_deref())
                };
                #[cfg(not(target_os = "windows"))]
                let result = crate::utils::spawn_self_activated(args, token.as_deref());
                if let Err(error) = result {
                    log::error!("【桌面集成】【启动操作】{error}");
                }
            }
            _ => {}
        }
        menu_state.send_if_modified(|state| {
            let pending = delayed.pending();
            if state.delayed == pending {
                return false;
            }
            state.delayed = pending;
            true
        });
    }
    delayed.cancel();
    for worker in workers.into_iter().flatten() {
        worker.close().await;
    }
    #[cfg(target_os = "windows")]
    drop(capture_worker);
    status::write(
        root,
        &status::Status {
            shortcuts: status::Registration::Stopped,
            tray: status::Registration::Stopped,
        },
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Binding;

    /// 【桌面集成测试】【录屏快捷键】按编辑器绑定返回全局入口，未覆盖时使用默认，清空后不注册
    #[test]
    fn recording_shortcuts_follow_the_editor_bindings() {
        let mut config = crate::config::Config::default();
        assert_eq!(action_shortcut(&config, "record_video"), "Ctrl+Shift+R");
        assert_eq!(action_shortcut(&config, "record_stop"), "Ctrl+Shift+E");
        config
            .keys
            .0
            .insert("record_video".into(), Binding::One("Ctrl+Alt+R".into()));
        assert_eq!(action_shortcut(&config, "record_video"), "Ctrl+Alt+R");
        config
            .keys
            .0
            .insert("record_video".into(), Binding::One(String::new()));
        assert!(action_shortcut(&config, "record_video").is_empty());
        config
            .keys
            .0
            .insert("record_video".into(), Binding::One("Ctrl+Nope".into()));
        assert_eq!(action_shortcut(&config, "record_video"), "Ctrl+Shift+R");
    }
}
