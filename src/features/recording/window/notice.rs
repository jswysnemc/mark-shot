//! 【录制结果提示】【原生浮窗】停止后直接显示保存或失败结果，不依赖桌面通知服务

use super::fonts;
use crate::{
    backend::window::{self, LEFT_BUTTON, WindowAction, WindowContent, WindowEvent, WindowSpec},
    keys::Key,
    renderer::{Painter, text::TextStyle},
    theme::window::Palette,
    ui::{controls, window_frame},
};
use std::time::{Duration, Instant};
use tiny_skia::{Pixmap, Rect};

const SIZE: (u32, u32) = (420, 92);

struct Notice {
    fonts: fonts::Shared,
    deadline: Option<Instant>,
    hold: Duration,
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

    /// 【录制结果提示】【关闭期限】无参数，返回首帧显示后自动关闭的时刻
    fn next_deadline(&self) -> Option<Instant> {
        self.deadline
    }

    /// 【录制结果提示】【首帧通知】无参数，从实际首帧开始按 hold 保留提示，窗口创建耗时不缩短提示
    fn mapped(&mut self) {
        self.deadline = Some(Instant::now() + self.hold);
    }

    /// 【录制结果提示】【内容绘制】按标题、文件与目录显示结果，使用窗口统一配色与圆角边框
    fn draw(&mut self, canvas: &mut Pixmap, scale: f32) {
        let palette = Palette::current();
        canvas.fill(palette.window.color());
        let mut shared = self.fonts.borrow_mut();
        let fonts = &mut *shared;
        fonts
            .system
            .ensure_text(&format!("{}{}{}", self.title, self.first, self.second));
        let mut painter = Painter::new(canvas)
            .with_scale(scale)
            .with_text(&mut fonts.system, &mut fonts.cache);
        let title_ink = if self.error {
            palette.error
        } else {
            palette.text
        };
        painter.text(
            Rect::from_xywh(16.0, 12.0, SIZE.0 as f32 - 32.0, 24.0).unwrap(),
            &self.title,
            TextStyle::new(12.5, title_ink).weight(cosmic_text::Weight::SEMIBOLD),
        );
        for (y, text) in [(40.0, &self.first), (58.0, &self.second)] {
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

    /// 【录制结果提示】【关闭输入】按 event 在期限、Esc 或鼠标释放时关闭提示，返回动作
    fn event(&mut self, event: WindowEvent) -> WindowAction {
        let close = match event {
            WindowEvent::Wake => self
                .deadline
                .is_some_and(|deadline| Instant::now() >= deadline),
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
    run_for(title, first, second, error, Duration::from_secs(5))
}

/// 【录制结果提示】【定时窗口】按结果文案显示 hold 时长的原生置顶浮窗，返回窗口创建或运行错误
pub(super) fn run_for(
    title: String,
    first: String,
    second: String,
    error: bool,
    hold: Duration,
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
            hold: Duration::from_secs(5),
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
}
