//! 【截图历史】【确认呈现】保留紧凑对话框几何，使用本地化说明与统一按钮样式

use super::{
    clear_dialog::{Button, ClearDialog},
    layout::{contains, rect},
    text,
    theme::HistoryStyle,
    widgets::{self, ButtonKind, ButtonState},
};
use crate::{renderer::Painter, ui::language::Language};
use cosmic_text::{Attrs, Buffer, Metrics, Shaping};
use tiny_skia::{Pixmap, Rect};

pub(super) struct Layout {
    pub label: Rect,
    pub buttons: [(Button, Rect); 2],
}

impl Layout {
    /// 【截图历史】【确认布局】按 size 保留十一像素边距、六像素间隔与三十像素按钮，返回逻辑矩形
    pub fn new(size: (u32, u32)) -> Self {
        let (width, height) = (size.0.max(223) as f32, size.1.max(77) as f32);
        let available = width - 28.0;
        let first = (available / 2.0).ceil();
        Self {
            label: rect(11.0, 11.0, width - 22.0, height - 58.0),
            buttons: [
                (Button::Cancel, rect(11.0, height - 41.0, first, 30.0)),
                (
                    Button::Clear,
                    rect(17.0 + first, height - 41.0, available - first, 30.0),
                ),
            ],
        }
    }

    /// 【截图历史】【确认命中】返回 position 所在按钮，说明和窗口空白不作为确认区域
    pub fn button(&self, position: (f64, f64)) -> Option<Button> {
        self.buttons
            .iter()
            .find(|(_, bounds)| contains(*bounds, position))
            .map(|(button, _)| *button)
    }
}

/// 【截图历史】【确认画面】将本地化正文和统一按钮绘制到 canvas，scale 为设备比例，不加入额外标题或图标
pub(super) fn draw(state: &mut ClearDialog, canvas: &mut Pixmap, scale: f32) {
    let style = HistoryStyle::current();
    let language = Language::current();
    let message = text::dialog_message(language);
    canvas.fill(style.window.color());
    // 1. 预加载中文缺字，保证正文与按钮在系统字体下完整显示
    {
        let mut probe = Painter::new(canvas)
            .with_scale(scale)
            .with_text(&mut state.fonts, &mut state.cache);
        probe.ensure_ui_text(message);
        for button in [Button::Cancel, Button::Clear] {
            probe.ensure_ui_text(button.label());
        }
    }
    let label = state.layout.label;
    let mut buffer = Buffer::new(&mut state.fonts, Metrics::new(14.0, 19.0));
    buffer.set_size(Some(label.width()), Some(label.height()));
    buffer.set_text(message, &Attrs::new(), Shaping::Advanced, None);
    buffer.shape_until_scroll(&mut state.fonts, false);
    let mut painter = Painter::new(canvas)
        .with_scale(scale)
        .with_text(&mut state.fonts, &mut state.cache);
    painter.text_buffer(&buffer, (label.x(), label.y() + 1.0), style.text.color());
    for (button, bounds) in state.layout.buttons {
        let kind = if button == Button::Clear {
            ButtonKind::DangerSolid
        } else {
            ButtonKind::Neutral
        };
        widgets::draw_button(
            &mut painter,
            bounds,
            button.label(),
            None,
            kind,
            ButtonState {
                enabled: true,
                hovered: state.hover == Some(button),
                pressed: state.pressed == Some(button),
                focused: state.focused && state.focus == button,
                muted_rest: false,
            },
            13.0,
            &style,
        );
    }
}
