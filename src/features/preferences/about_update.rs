//! 【应用信息】【更新面板】在设置关于页异步执行版本检查、查看日志、跳过版本与一键升级

use std::sync::mpsc::{self, Receiver, TryRecvError};

use tiny_skia::Rect;

use super::{layout::rect, widgets};
use crate::{
    backend::window::WindowWake,
    features::update::{
        CheckResult,
        apply::{ApplyOutcome, apply},
        check_now,
        install::{Environment, InstallKind},
        release::{Release, select_asset, summarize_notes},
        state::UpdateState,
        version::Version,
    },
    renderer::{Painter, text::TextStyle},
    theme::window::Palette,
    ui::controls,
};

pub(super) const PANEL_TOP: f32 = 302.0;
pub(super) const PANEL_HEIGHT: f32 = 188.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Check,
    Install,
    Skip,
    ReleaseNotes,
}

enum TaskResult {
    Checked(Result<CheckResult, String>),
    Installed(Result<ApplyOutcome, String>),
}

/// 【应用信息】【更新状态】保存当前关于页异步更新检查与安装进度，不阻塞原生事件循环
pub(super) struct UpdatePanel {
    pub env: Environment,
    pub busy: bool,
    pub available: Option<Release>,
    pub skipped: bool,
    pub status_line: String,
    pub notes_preview: String,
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
            busy: false,
            available: None,
            skipped: false,
            status_line,
            notes_preview,
            wake: None,
            receiver: None,
        }
    }

    /// 【应用信息】【启动检查】按 endpoint 与 skipped_version 在后台线程检查 GitHub Releases，无返回值
    pub fn start_check(&mut self, endpoint: String, skipped_version: String, chinese: bool) {
        if self.busy {
            return;
        }
        self.busy = true;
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
        if self.busy {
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
        self.busy = true;
        self.status_line = if chinese {
            format!("正在下载并校验 v{}…", release.version)
        } else {
            format!("Downloading and verifying v{}…", release.version)
        };
        let env = self.env.clone();
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let result = apply(&release, &env, chinese);
            let _ = tx.send(TaskResult::Installed(result));
            if let Some(wake) = wake {
                wake.notify();
            }
        });
    }

    /// 【应用信息】【轮询任务】按 chinese 收取后台检查或安装结果并更新界面文案，返回状态是否变化
    pub fn poll(&mut self, chinese: bool) -> bool {
        let Some(receiver) = self.receiver.as_ref() else {
            return false;
        };
        match receiver.try_recv() {
            Ok(TaskResult::Checked(outcome)) => {
                self.busy = false;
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
                                format!("Update available: v{} ({})", release.version, asset.name)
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
                true
            }
            Ok(TaskResult::Installed(outcome)) => {
                self.busy = false;
                self.receiver = None;
                match outcome {
                    Ok(ApplyOutcome::Updated { message, .. }) => {
                        self.status_line = message;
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
                true
            }
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                self.busy = false;
                self.receiver = None;
                true
            }
        }
    }

    /// 【应用信息】【按钮布局】按 viewport 返回当前可见操作按钮及命中区域列表
    pub fn buttons(&self, viewport: Rect) -> Vec<(Action, Rect)> {
        let top = viewport.top() + PANEL_TOP + 136.0;
        let mut x = viewport.left() + 16.0;
        let mut list = Vec::new();
        let check = rect(x, top, 112.0, 30.0);
        list.push((Action::Check, check));
        x += 120.0;
        if self.available.is_some() {
            let install = rect(x, top, 112.0, 30.0);
            list.push((Action::Install, install));
            x += 120.0;
            let notes = rect(x, top, 96.0, 30.0);
            list.push((Action::ReleaseNotes, notes));
            x += 104.0;
            let skip = rect(x, top, 96.0, 30.0);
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
                area.top() + 44.0,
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
                area.top() + 72.0,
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
                    area.top() + 100.0,
                    area.width() - 32.0,
                    22.0,
                ),
                &line_fitted,
                TextStyle::new(10.5, palette.muted),
            );
        }
        let externally_managed = self.env.kind.is_externally_managed();
        for (action, bounds) in self.buttons(viewport) {
            let label = match action {
                Action::Check => {
                    if self.busy {
                        if chinese {
                            "处理中…"
                        } else {
                            "Working…"
                        }
                    } else if chinese {
                        "检查更新"
                    } else {
                        "Check updates"
                    }
                }
                Action::Install => {
                    if externally_managed {
                        if chinese {
                            "打开发布页"
                        } else {
                            "Open release"
                        }
                    } else if chinese {
                        "立即更新"
                    } else {
                        "Install update"
                    }
                }
                Action::ReleaseNotes => {
                    if chinese {
                        "更新日志"
                    } else {
                        "Changelog"
                    }
                }
                Action::Skip => {
                    if self.skipped {
                        if chinese { "已跳过" } else { "Skipped" }
                    } else if chinese {
                        "跳过此版本"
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
                !self.busy && !(action == Action::Skip && self.skipped),
            );
        }
    }
}
