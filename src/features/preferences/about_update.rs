//! 【应用信息】【更新面板】在设置关于页异步执行版本检查、查看日志、跳过版本与一键升级

use std::sync::mpsc::{self, Receiver, TryRecvError};

use tiny_skia::Rect;

use super::{layout::rect, widgets};
use crate::{
    backend::window::WindowWake,
    features::update::{
        CheckResult,
        apply::{ApplyOutcome, apply_with_progress},
        check_now,
        download::Progress,
        install::{Environment, InstallKind},
        release::{Release, select_asset, summarize_notes},
        state::UpdateState,
        version::Version,
    },
    renderer::{Painter, text::TextStyle},
    theme::window::Palette,
    ui::controls,
};

pub(super) const PANEL_TOP: f32 = super::about::INFO_HEIGHT + 14.0;
pub(super) const PANEL_HEIGHT: f32 = 194.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Check,
    Install,
    Skip,
    ReleaseNotes,
}

enum TaskResult {
    Checked(Result<CheckResult, String>),
    Progress(Progress),
    Installed(Result<ApplyOutcome, String>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Idle,
    Checking,
    Installing(Progress),
}

/// 【应用信息】【更新状态】保存当前关于页异步更新检查与安装进度，不阻塞原生事件循环
pub(super) struct UpdatePanel {
    pub env: Environment,
    pub available: Option<Release>,
    pub skipped: bool,
    pub status_line: String,
    pub notes_preview: String,
    stage: Stage,
    close_request: bool,
    pub wake: Option<WindowWake>,
    receiver: Option<Receiver<TaskResult>>,
}

impl UpdatePanel {
    /// 【应用信息】【初始化】无参数，读取安装环境与最近一次检查缓存，不主动发起网络请求
    pub fn new() -> Self {
        let env = Environment::detect();
        let cached = UpdateState::load();
        let current = Version::current();
        let has_cached_newer =
            Version::parse(&cached.cached_latest_version).is_some_and(|version| version > current);
        let notes_preview = if has_cached_newer {
            cached.cached_notes
        } else {
            String::new()
        };
        let status_line = if has_cached_newer {
            format!("v{}", cached.cached_latest_version)
        } else {
            String::new()
        };
        Self {
            env,
            available: None,
            skipped: false,
            status_line,
            notes_preview,
            stage: Stage::Idle,
            close_request: false,
            wake: None,
            receiver: None,
        }
    }

    /// 【应用信息】【任务状态】无参数，返回是否正在执行检查或升级
    pub fn busy(&self) -> bool {
        self.stage != Stage::Idle
    }

    /// 【应用信息】【启动检查】按 endpoint 与 skipped_version 在后台线程检查 GitHub Releases，无返回值
    pub fn start_check(&mut self, endpoint: String, skipped_version: String, chinese: bool) {
        if self.busy() {
            return;
        }
        self.stage = Stage::Checking;
        self.status_line = if chinese {
            "正在检查最新稳定版本…".into()
        } else {
            "Checking GitHub Releases…".into()
        };
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let result = check_now(&endpoint, &skipped_version);
            let _ = tx.send(TaskResult::Checked(result));
            if let Some(wake) = wake {
                wake.notify();
            }
        });
    }

    /// 【应用信息】【启动升级】在后台线程下载、校验 SHA-256 并按安装方式执行更新，无返回值
    pub fn start_install(&mut self, chinese: bool) {
        if self.busy() {
            return;
        }
        let Some(release) = self.available.clone() else {
            return;
        };
        if self.env.kind.is_externally_managed() {
            if let Err(error) = crate::features::update::open_url(&release.html_url) {
                log::error!("【版本更新】【打开发布页】{error}");
                self.status_line = error.to_string();
            }
            return;
        }
        self.stage = Stage::Installing(Progress::Downloading {
            downloaded_bytes: 0,
            total_bytes: None,
        });
        self.status_line = if chinese {
            format!("正在下载 v{}…", release.version)
        } else {
            format!("Downloading v{}…", release.version)
        };
        let env = self.env.clone();
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let mut last = std::time::Instant::now();
            let result = apply_with_progress(&release, &env, chinese, &mut |progress| {
                // 1. 【应用信息】【进度刷新】限制中间帧，首次、末次和阶段切换立即唤醒窗口
                if let Progress::Downloading {
                    downloaded_bytes,
                    total_bytes,
                } = progress
                    && downloaded_bytes != 0
                    && Some(downloaded_bytes) != total_bytes
                    && last.elapsed() < std::time::Duration::from_millis(80)
                {
                    return;
                }
                last = std::time::Instant::now();
                if tx.send(TaskResult::Progress(progress)).is_ok()
                    && let Some(wake) = &wake
                {
                    wake.notify();
                }
            });
            let _ = tx.send(TaskResult::Installed(result));
            if let Some(wake) = wake {
                wake.notify();
            }
        });
    }

    /// 【应用信息】【轮询任务】按 chinese 收取后台检查或安装结果并更新界面文案，返回状态是否变化
    pub fn poll(&mut self, chinese: bool) -> bool {
        let mut changed = false;
        while let Some(receiver) = self.receiver.as_ref() {
            let result = receiver.try_recv();
            match result {
                Ok(TaskResult::Checked(outcome)) => {
                    self.stage = Stage::Idle;
                    self.receiver = None;
                    match outcome {
                        Ok(CheckResult::UpToDate { current }) => {
                            self.available = None;
                            self.skipped = false;
                            self.notes_preview.clear();
                            self.status_line = if chinese {
                                format!("当前 v{current} 已是最新稳定版本")
                            } else {
                                format!("v{current} is already up to date")
                            };
                        }
                        Ok(CheckResult::Available {
                            release, skipped, ..
                        }) => {
                            self.notes_preview = summarize_notes(&release.notes, 2, 160);
                            self.skipped = skipped;
                            self.status_line = if let Some(hint) =
                                self.env.kind.external_upgrade_hint(chinese)
                            {
                                format!("v{} · {hint}", release.version)
                            } else if let Some(asset) = select_asset(&release, &self.env) {
                                if chinese {
                                    format!("发现新版本 v{}（{}）", release.version, asset.name)
                                } else {
                                    format!(
                                        "Update available: v{} ({})",
                                        release.version, asset.name
                                    )
                                }
                            } else if self.env.kind == InstallKind::MacOS {
                                format!(
                                    "v{} · {}",
                                    release.version,
                                    self.env.missing_macos_package(chinese)
                                )
                            } else if chinese {
                                format!("发现新版本 v{}（请前往发布页手动下载）", release.version)
                            } else {
                                format!(
                                    "Update available: v{} (download from release page)",
                                    release.version
                                )
                            };
                            self.available = Some(release);
                        }
                        Err(error) => {
                            self.status_line = if chinese {
                                format!("检查更新失败: {error}")
                            } else {
                                format!("Update check failed: {error}")
                            };
                        }
                    }
                    changed = true;
                    break;
                }
                Ok(TaskResult::Progress(progress)) => {
                    self.stage = Stage::Installing(progress);
                    match progress {
                        Progress::Downloading { .. } => {}
                        Progress::Verifying => {
                            self.status_line = if chinese {
                                "正在校验更新包…"
                            } else {
                                "Verifying download…"
                            }
                            .into()
                        }
                        Progress::Installing => {
                            self.status_line = match (cfg!(windows), chinese) {
                                (true, true) => "正在准备安装，完成后将自动重启…",
                                (true, false) => {
                                    "Preparing update. Mark Shot will restart automatically…"
                                }
                                (false, true) => "正在安装更新…",
                                (false, false) => "Installing update…",
                            }
                            .into()
                        }
                    }
                    changed = true;
                }
                Ok(TaskResult::Installed(outcome)) => {
                    self.stage = Stage::Idle;
                    self.receiver = None;
                    match outcome {
                        Ok(ApplyOutcome::Updated {
                            message,
                            relaunch_scheduled,
                            ..
                        }) => {
                            self.status_line = message;
                            self.close_request = relaunch_scheduled;
                        }
                        Ok(ApplyOutcome::ExternallyManaged { hint, .. }) => {
                            self.status_line = hint;
                        }
                        Err(error) => {
                            self.status_line = if chinese {
                                format!("更新失败: {error}")
                            } else {
                                format!("Update failed: {error}")
                            };
                        }
                    }
                    changed = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.status_line = if chinese {
                        "更新任务意外中断"
                    } else {
                        "Update interrupted"
                    }
                    .into();
                    self.stage = Stage::Idle;
                    self.receiver = None;
                    changed = true;
                    break;
                }
            }
        }
        changed
    }

    /// 【应用信息】【关闭请求】取出更新交接完成后的窗口关闭请求，避免重复退出窗口
    pub fn take_close_request(&mut self) -> bool {
        std::mem::take(&mut self.close_request)
    }

    /// 【应用信息】【按钮布局】按 viewport 返回当前可见操作按钮及命中区域列表
    pub fn buttons(&self, viewport: Rect) -> Vec<(Action, Rect)> {
        let top = viewport.top() + PANEL_TOP + 148.0;
        let compact = viewport.width() < 486.0;
        let (primary, secondary, gap) = if compact {
            (92.0, 78.0, 6.0)
        } else {
            (112.0, 96.0, 8.0)
        };
        let mut x = viewport.left() + 16.0;
        let mut list = Vec::new();
        let check = rect(x, top, primary, 30.0);
        list.push((Action::Check, check));
        x += primary + gap;
        if self.available.is_some() {
            let install = rect(x, top, primary, 30.0);
            list.push((Action::Install, install));
            x += primary + gap;
            let notes = rect(x, top, secondary, 30.0);
            list.push((Action::ReleaseNotes, notes));
            x += secondary + gap;
            let skip = rect(x, top, secondary, 30.0);
            list.push((Action::Skip, skip));
        }
        list
    }

    /// 【应用信息】【需要预载文字】无参数，返回动态更新状态文本供字体缓存预加载
    pub fn ensure_text_sample(&self) -> String {
        format!(
            "{} {} {}",
            self.env.kind.label(true),
            self.status_line,
            self.notes_preview
        )
    }

    /// 【应用信息】【绘制更新卡】在关于页绘制安装方式、更新状态、日志摘要与操作按钮，无返回值
    pub fn draw(
        &self,
        painter: &mut Painter<'_>,
        viewport: Rect,
        chinese: bool,
        hovered: Option<Action>,
    ) {
        let palette = Palette::current();
        let area = rect(
            viewport.left(),
            viewport.top() + PANEL_TOP,
            viewport.width() - 14.0,
            PANEL_HEIGHT,
        );
        widgets::panel(painter, area, if chinese { "版本更新" } else { "Updates" });
        let install_label = if chinese {
            format!("安装方式：{}", self.env.kind.label(true))
        } else {
            format!("Installation: {}", self.env.kind.label(false))
        };
        let install_fitted =
            controls::fit_label(painter, &install_label, 11.0, area.width() - 32.0);
        painter.text(
            rect(
                area.left() + 16.0,
                area.top() + 40.0,
                area.width() - 32.0,
                22.0,
            ),
            &install_fitted,
            TextStyle::new(11.0, palette.muted),
        );
        let summary = if self.status_line.is_empty() {
            if chinese {
                "点击下方按钮检查 GitHub Releases 最新稳定版本"
            } else {
                "Click below to check GitHub Releases for the latest stable version"
            }
        } else {
            &self.status_line
        };
        let summary_fitted = controls::fit_label(painter, summary, 12.0, area.width() - 32.0);
        painter.text(
            rect(
                area.left() + 16.0,
                area.top() + 64.0,
                area.width() - 32.0,
                24.0,
            ),
            &summary_fitted,
            TextStyle::new(12.0, palette.text),
        );
        if !self.notes_preview.is_empty() {
            let line = self.notes_preview.replace('\n', " · ");
            let line_fitted = controls::fit_label(painter, &line, 10.5, area.width() - 32.0);
            painter.text(
                rect(
                    area.left() + 16.0,
                    area.top() + 88.0,
                    area.width() - 32.0,
                    22.0,
                ),
                &line_fitted,
                TextStyle::new(10.5, palette.muted),
            );
        }
        if let Stage::Installing(Progress::Downloading {
            downloaded_bytes,
            total_bytes,
        }) = self.stage
        {
            let track = rect(
                area.left() + 16.0,
                area.top() + 114.0,
                area.width() - 32.0,
                8.0,
            );
            let detail = if let Some(total) = total_bytes.filter(|size| *size > 0) {
                painter.fill_rounded(track, 4.0, palette.alternate);
                let fraction = (downloaded_bytes as f32 / total as f32).min(1.0);
                if fraction > 0.0 {
                    painter.fill_rounded(
                        rect(
                            track.left(),
                            track.top(),
                            (track.width() * fraction).max(1.0),
                            track.height(),
                        ),
                        4.0,
                        palette.accent,
                    );
                }
                format!(
                    "{}%   {} / {}",
                    downloaded_bytes.min(total) * 100 / total,
                    format_bytes(downloaded_bytes),
                    format_bytes(total)
                )
            } else if chinese {
                format!("已下载 {}", format_bytes(downloaded_bytes))
            } else {
                format!("{} downloaded", format_bytes(downloaded_bytes))
            };
            painter.text(
                rect(
                    area.left() + 16.0,
                    area.top() + 124.0,
                    area.width() - 32.0,
                    18.0,
                ),
                &detail,
                TextStyle::new(10.0, palette.muted),
            );
        }
        let externally_managed = self.env.kind.is_externally_managed();
        for (action, bounds) in self.buttons(viewport) {
            let compact = bounds.width() < 96.0;
            let label = match action {
                Action::Check => {
                    if self.stage == Stage::Checking {
                        if chinese {
                            "处理中…"
                        } else {
                            "Working…"
                        }
                    } else if chinese {
                        "检查更新"
                    } else if compact {
                        "Check"
                    } else {
                        "Check updates"
                    }
                }
                Action::Install => {
                    if matches!(self.stage, Stage::Installing(_)) {
                        if chinese {
                            "更新中…"
                        } else {
                            "Updating…"
                        }
                    } else if externally_managed {
                        if chinese {
                            "打开发布页"
                        } else if compact {
                            "Release"
                        } else {
                            "Open release"
                        }
                    } else if chinese {
                        "立即更新"
                    } else if compact {
                        "Install"
                    } else {
                        "Install update"
                    }
                }
                Action::ReleaseNotes => {
                    if chinese {
                        "更新日志"
                    } else if compact {
                        "Notes"
                    } else {
                        "Changelog"
                    }
                }
                Action::Skip => {
                    if self.skipped {
                        if chinese { "已跳过" } else { "Skipped" }
                    } else if chinese {
                        "跳过此版本"
                    } else if compact {
                        "Skip"
                    } else {
                        "Skip version"
                    }
                }
            };
            widgets::button(
                painter,
                bounds,
                label,
                action == Action::Install && !externally_managed,
                hovered == Some(action),
                !self.busy() && !(action == Action::Skip && self.skipped),
            );
        }
    }
}

/// 【应用信息】【字节格式】将字节数转换为紧凑的用户可读文本，返回不超过两位小数的大小
fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【应用信息测试】【进度单位】无参数，验证下载量在二进制单位边界的显示值
    #[test]
    fn download_size_uses_the_correct_unit() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KiB");
        assert_eq!(format_bytes(17 * 1024 * 1024), "17.0 MiB");
    }

    /// 【应用信息测试】【界面进度】无参数，确认同次唤醒取最新进度，失败保留窗口，仅就绪交接触发一次关闭
    #[test]
    fn progress_keeps_the_window_open_until_handoff() {
        let mut panel = UpdatePanel::new();
        let (tx, rx) = mpsc::channel();
        panel.receiver = Some(rx);
        for downloaded_bytes in [0, 256, 512] {
            tx.send(TaskResult::Progress(Progress::Downloading {
                downloaded_bytes,
                total_bytes: Some(1024),
            }))
            .unwrap();
        }
        assert!(panel.poll(true));
        assert_eq!(
            panel.stage,
            Stage::Installing(Progress::Downloading {
                downloaded_bytes: 512,
                total_bytes: Some(1024)
            })
        );
        assert!(panel.busy());
        assert!(!panel.take_close_request());
        tx.send(TaskResult::Progress(Progress::Verifying)).unwrap();
        assert!(panel.poll(true));
        assert!(panel.status_line.contains("校验"));
        tx.send(TaskResult::Installed(Err("校验错误".into())))
            .unwrap();
        assert!(panel.poll(true));
        assert!(!panel.busy());
        assert!(!panel.take_close_request());
        let (tx, rx) = mpsc::channel();
        panel.receiver = Some(rx);
        tx.send(TaskResult::Progress(Progress::Installing)).unwrap();
        tx.send(TaskResult::Installed(Ok(ApplyOutcome::Updated {
            version: "1.0.0".into(),
            relaunch_scheduled: true,
            message: String::new(),
        })))
        .unwrap();
        assert!(panel.poll(true));
        assert!(panel.take_close_request());
        assert!(!panel.take_close_request());
    }

    /// 【应用信息测试】【按钮布局】无参数，默认窗口不滚动即可操作，最小窗口滚动到底后所有按钮完整可见
    #[test]
    fn update_actions_fit_the_visible_panel() {
        let mut state = super::super::window::Preferences::new(false).unwrap();
        state.page = super::super::catalog::Page::About;
        state.update_panel.available = Some(
            crate::features::update::release::parse_release(r#"{"tag_name":"v1.0.0"}"#).unwrap(),
        );
        for size in [(900, 640), (580, 420)] {
            state.size = size;
            let layout = super::super::layout::Layout::new(&state);
            if size.0 == 900 {
                assert_eq!(layout.maximum, 0);
            }
            state.scroll = layout.maximum;
            let buttons = state
                .update_panel
                .buttons(super::super::about::viewport(&state));
            assert_eq!(buttons.len(), 4);
            for (_, bounds) in buttons {
                assert!(bounds.right() <= layout.viewport.right() - 14.0);
                assert!(
                    bounds.top() >= layout.viewport.top()
                        && bounds.bottom() <= layout.viewport.bottom()
                );
            }
        }
    }
}
