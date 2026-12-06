//! 【录制结果提示】【原生浮窗】停止后直接显示保存或失败结果，不依赖桌面通知服务

use super::fonts;
use crate::{
    backend::window::{
        self, LEFT_BUTTON, WindowAction, WindowContent, WindowEvent, WindowSpec, WindowWake,
    },
    keys::Key,
    renderer::{Painter, text::TextStyle},
    theme::window::Palette,
    ui::{controls, window_frame},
};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tiny_skia::{Pixmap, Rect};

const SIZE: (u32, u32) = (420, 92);

/// 【录制结果提示】【取消句柄】保存结束时唤醒并关闭进行中的保存浮窗，避免阻塞结果展示
#[derive(Clone, Default)]
pub(super) struct Cancel {
    closed: Arc<AtomicBool>,
    wake: Arc<Mutex<Option<WindowWake>>>,
}

impl Cancel {
    /// 【录制结果提示】【请求关闭】无参数，标记已关闭并唤醒提示窗口立即退出
    pub(super) fn close(&self) {
        self.closed.store(true, Ordering::Release);
        if let Some(wake) = self
            .wake
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .as_ref()
        {
            wake.notify();
        }
    }

    /// 【录制结果提示】【关闭查询】无参数，返回调用方是否已请求提前关闭提示
    fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    /// 【录制结果提示】【绑定唤醒】将 wake 登记到取消句柄；若在绑定前已取消则立即唤醒退出
    fn attach(&self, wake: WindowWake) {
        let notify = {
            let mut slot = self.wake.lock().unwrap_or_else(|error| error.into_inner());
            *slot = Some(wake);
            self.is_closed()
        };
        if notify
            && let Some(wake) = self
                .wake
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .as_ref()
        {
            wake.notify();
        }
    }
}

struct Notice {
    fonts: fonts::Shared,
    deadline: Option<Instant>,
    hold: Option<Duration>,
    cancel: Option<Cancel>,
    title: String,
    first: String,
    second: String,
    error: bool,
}

impl WindowContent for Notice {
    /// 【录制结果提示】【圆角外观】无参数，返回启用圆角外侧透明裁切
    fn rounded_corners(&self) -> bool {
        true
    }

    /// 【录制结果提示】【置顶请求】无参数，返回置顶显示，结果阅读结束后自动消失
    fn always_on_top(&self) -> bool {
        true
    }

    /// 【录制结果提示】【采集排除】无参数，返回系统采集排除请求，避免结果写入后续录制
    fn exclude_from_capture(&self) -> bool {
        true
    }

    /// 【录制结果提示】【唤醒接入】保存 wake 句柄，供后台保存结束时立即关闭进行中提示
    fn connected(&mut self, wake: WindowWake) {
        if let Some(cancel) = &self.cancel {
            cancel.attach(wake);
        }
    }

    /// 【录制结果提示】【关闭期限】无参数，返回首帧显示后自动关闭的时刻
    fn next_deadline(&self) -> Option<Instant> {
        self.deadline
    }

    /// 【录制结果提示】【首帧通知】无参数，从实际首帧开始按 hold 保留提示，窗口创建耗时不缩短提示
    fn mapped(&mut self) {
        self.deadline = self.hold.map(|hold| Instant::now() + hold);
    }

    /// 【录制结果提示】【内容绘制】按标题、文件与目录显示结果，使用窗口统一配色与圆角边框
    fn draw(&mut self, canvas: &mut Pixmap, scale: f32) {
        let palette = Palette::current();
        canvas.fill(palette.window.color());
        let first = self.first.replace(['\r', '\n'], " ");
        let second = self.second.replace(['\r', '\n'], " ");
        let mut shared = self.fonts.borrow_mut();
        let fonts = &mut *shared;
        fonts
            .system
            .ensure_text(&format!("{}{}{}", self.title, first, second));
        let mut painter = Painter::new(canvas)
            .with_scale(scale)
            .with_text(&mut fonts.system, &mut fonts.cache);
        let title_ink = if self.error {
            palette.error
        } else {
            palette.text
        };
        let single_line = first.trim().is_empty() && second.trim().is_empty();
        let title_y = if single_line {
            (SIZE.1 as f32 - 24.0) / 2.0
        } else {
            12.0
        };
        painter.text(
            Rect::from_xywh(16.0, title_y, SIZE.0 as f32 - 32.0, 24.0).unwrap(),
            &self.title,
            TextStyle::new(12.5, title_ink).weight(cosmic_text::Weight::SEMIBOLD),
        );
        for (y, text) in [(40.0, &first), (58.0, &second)] {
            if text.is_empty() {
                continue;
            }
            let text = controls::fit_label(&mut painter, text, 10.0, SIZE.0 as f32 - 32.0);
            painter.text(
                Rect::from_xywh(16.0, y, SIZE.0 as f32 - 32.0, 16.0).unwrap(),
                &text,
                TextStyle::new(10.0, palette.muted),
            );
        }
        window_frame::draw(painter.canvas(), scale);
    }

    /// 【录制结果提示】【关闭输入】按 event 在期限、取消请求、Esc 或鼠标释放时关闭提示，返回动作
    fn event(&mut self, event: WindowEvent) -> WindowAction {
        let close = match event {
            WindowEvent::Wake => {
                self.cancel.as_ref().is_some_and(Cancel::is_closed)
                    || self
                        .deadline
                        .is_some_and(|deadline| Instant::now() >= deadline)
            }
            WindowEvent::Key(input) => input.key == Some(Key::Escape),
            WindowEvent::PointerButton {
                button: LEFT_BUTTON,
                pressed: false,
                ..
            } => true,
            _ => false,
        };
        if close {
            self.deadline = None;
            WindowAction::Close
        } else {
            WindowAction::None
        }
    }
}

/// 【录制结果提示】【窗口显示】按结果文案显示五秒原生置顶浮窗，返回窗口创建或运行错误
pub(super) fn run(title: String, first: String, second: String, error: bool) -> crate::AppResult {
    run_window(
        title,
        first,
        second,
        error,
        Some(Duration::from_secs(5)),
        None,
    )
}

/// 【录制结果提示】【可取消窗口】显示原生提示浮窗直到 cancel 关闭或用户交互关闭，返回窗口结果
pub(super) fn run_cancelable(
    title: String,
    first: String,
    second: String,
    error: bool,
    cancel: Cancel,
) -> crate::AppResult {
    run_window(title, first, second, error, None, Some(cancel))
}

/// 【录制结果提示】【统一启动】按可选期限与取消句柄运行原生置顶提示窗口，返回运行结果
fn run_window(
    title: String,
    first: String,
    second: String,
    error: bool,
    hold: Option<Duration>,
    cancel: Option<Cancel>,
) -> crate::AppResult {
    window::run(
        WindowSpec {
            title: "Mark Shot — Recording result".into(),
            app_id: "mark-shot-recording-result".into(),
            size: SIZE,
            minimum: SIZE,
        },
        Notice {
            fonts: fonts::shared(),
            deadline: None,
            hold,
            cancel,
            title,
            first,
            second,
            error,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【录制结果提示测试】【显示期限】首帧后才安排关闭，期限前不关闭，期限结束清除后续刷新
    #[test]
    fn recording_result_waits_for_first_frame_before_expiring() {
        let mut notice = Notice {
            fonts: fonts::shared(),
            deadline: None,
            hold: Some(Duration::from_secs(5)),
            cancel: None,
            title: "录制已停止并保存".into(),
            first: "recording.mp4".into(),
            second: String::new(),
            error: false,
        };
        assert!(notice.next_deadline().is_none());
        notice.mapped();
        assert!(notice.next_deadline().unwrap() > Instant::now());
        assert_eq!(notice.event(WindowEvent::Wake), WindowAction::None);
        notice.deadline = Some(Instant::now());
        assert_eq!(notice.event(WindowEvent::Wake), WindowAction::Close);
        assert!(notice.next_deadline().is_none());
    }

    /// 【录制结果提示测试】【保存取消】取消句柄触发后无需等待超时即可在唤醒事件关闭窗口
    #[test]
    fn cancel_handle_closes_saving_notice_immediately_on_wake() {
        let cancel = Cancel::default();
        let mut notice = Notice {
            fonts: fonts::shared(),
            deadline: None,
            hold: None,
            cancel: Some(cancel.clone()),
            title: "Stopping and saving recording…".into(),
            first: String::new(),
            second: String::new(),
            error: false,
        };
        notice.connected(WindowWake::detached().unwrap());
        assert_eq!(notice.event(WindowEvent::Wake), WindowAction::None);
        cancel.close();
        assert_eq!(notice.event(WindowEvent::Wake), WindowAction::Close);
    }
}
