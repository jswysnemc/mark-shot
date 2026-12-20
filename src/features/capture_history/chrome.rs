//! 【截图历史】【窗口框架】绘制标题计数徽标、统一操作按钮、页脚开关/清空/状态与分隔条

use super::{
    layout::Control,
    layout::rect,
    text,
    theme::HistoryStyle,
    widgets::{self, ButtonKind, ButtonState},
    window::{Focus, HistoryWindow},
};
use crate::{
    renderer::{Icons, Painter, text::TextStyle},
    ui::{controls, icons},
};
use cosmic_text::Weight;
use tiny_skia::Rect;

const CLEAR: &str = include_str!("../../../assets/icons/mark-shot/clear.svg");

/// 【截图历史】【图标缓存】只解析历史窗口使用的矢量图标，返回缓存且不加载全部标注工具
pub(super) fn icons() -> Icons {
    [
        icons::COPY,
        icons::PEN,
        icons::RETRY,
        icons::PIN,
        icons::SAVE,
        icons::CLOSE,
        icons::CHECK,
        CLEAR,
    ]
    .into_iter()
    .map(|svg| {
        (
            svg,
            usvg::Tree::from_str(svg, &usvg::Options::default())
                .expect("embedded history icon must parse"),
        )
    })
    .collect()
}

/// 【截图历史】【按钮图标】按 control 返回矢量资源，复选框不使用图像操作图标
fn icon(control: Control) -> Option<&'static str> {
    match control {
        Control::Close => Some(icons::CLOSE),
        Control::Copy => Some(icons::COPY),
        Control::Edit => Some(icons::PEN),
        Control::Reselect => Some(icons::RETRY),
        Control::Pin => Some(icons::PIN),
        Control::Save => Some(icons::SAVE),
        Control::Delete | Control::Clear => Some(CLEAR),
        _ => None,
    }
}

/// 【截图历史】【操作栏绘制】按 state 绘制标题计数、按钮状态、分隔条与页脚状态，不读取磁盘
pub(super) fn draw(state: &mut HistoryWindow, canvas: &mut tiny_skia::Pixmap, scale: f32) {
    let style = HistoryStyle::current();
    let language = crate::ui::language::Language::current();
    let enabled: Vec<_> = state
        .layout
        .buttons
        .iter()
        .map(|(control, _)| state.enabled(*control))
        .collect();
    let title = text::window_title(language);
    let mut ensure = String::from(title);
    for control in [
        Control::Copy,
        Control::Edit,
        Control::Reselect,
        Control::Pin,
        Control::Save,
        Control::Delete,
        Control::Enabled,
        Control::Clear,
    ] {
        ensure.push_str(text::control_label(control, language));
    }
    if let Some(status) = state.status.as_deref() {
        ensure.push_str(status);
    }
    let mut painter = Painter::new(canvas)
        .with_scale(scale)
        .with_icons(&state.icons)
        .with_text(&mut state.fonts, &mut state.cache);

    // 1. 标题旁绘制数量徽标，并按需准备当前语言字形
    painter.ensure_ui_text(&ensure);
    let title_style = TextStyle::new(15.0, style.text).weight(Weight::SEMIBOLD);
    let title_width = painter
        .measure_styled(title, title_style)
        .min(state.layout.summary.width());
    painter.text(state.layout.summary, title, title_style);
    let count = state.model.entries.len().to_string();
    let badge_style = TextStyle::new(11.0, style.accent).weight(Weight::SEMIBOLD);
    let badge_text_width = painter.measure_styled(&count, badge_style);
    let badge_width = (badge_text_width + 14.0).max(26.0);
    let badge_x = state.layout.summary.x() + title_width + 8.0;
    if badge_x + badge_width <= state.layout.summary.right() + 1.0
        && let Some(badge) = Rect::from_xywh(
            badge_x,
            state.layout.summary.y() + (state.layout.summary.height() - 18.0) * 0.5,
            badge_width,
            18.0,
        )
    {
        widgets::surface(
            &mut painter,
            badge,
            9.0,
            style.badge_fill,
            style.badge_border,
        );
        painter.text(badge, &count, badge_style.center());
    }

    // 2. 操作按钮采用主色复制、轻量幽灵按钮与右侧危险操作的层级
    for (index, (control, bounds)) in state.layout.buttons.iter().copied().enumerate() {
        let enabled = enabled.get(index).copied().unwrap_or(false);
        let hovered = state.hovered == Some(control);
        let focused =
            state.keyboard_focus && state.focused && state.focus == Focus::Control(control);
        if control == Control::Enabled {
            widgets::draw_checkbox(
                &mut painter,
                bounds,
                control.label(),
                state.settings.enabled,
                hovered,
                focused,
                &style,
            );
            continue;
        }
        let pressed = state.pressed == Some(control) && enabled;
        let (kind, label, muted_rest) = match control {
            Control::Close => (ButtonKind::Close, "", false),
            Control::Copy => (ButtonKind::Primary, control.label(), false),
            Control::Edit | Control::Reselect | Control::Pin | Control::Save => {
                (ButtonKind::Neutral, control.label(), false)
            }
            Control::Delete => (ButtonKind::DangerQuiet, control.label(), false),
            Control::Clear => (ButtonKind::DangerQuiet, control.label(), true),
            Control::Enabled => continue,
        };
        widgets::draw_button(
            &mut painter,
            bounds,
            label,
            icon(control),
            kind,
            ButtonState {
                enabled,
                hovered,
                pressed,
                focused,
                muted_rest,
            },
            12.0,
            &style,
        );
    }

    // 3. 分隔条仅在悬停或拖动时显示居中色条，保持常态界面安静
    if state.splitter_hovered || state.splitter_drag.is_some() {
        let splitter = state.layout.splitter;
        if let Some(bar) = Rect::from_xywh(
            splitter.x() + (splitter.width() - 2.0) * 0.5,
            splitter.y() + (splitter.height() - 40.0) * 0.5,
            2.0,
            40.0,
        ) {
            painter.fill_rounded(bar, 1.0, style.splitter);
        }
    }

    // 4. 状态提示固定在页脚中部，错误使用危险色，普通操作使用次要文字色
    if let Some(area) = state.layout.status
        && let Some(status) = state.status.as_deref().filter(|status| !status.is_empty())
    {
        let color = if state.status_is_error {
            style.danger
        } else {
            style.muted
        };
        let fitted = controls::fit_label(&mut painter, status, 11.5, area.width());
        painter.text(area, &fitted, TextStyle::new(11.5, color).center());
    }
}

/// 【截图历史】【行区域】返回列表内容区中的圆角行矩形；item_width 为扣除滚动条后的可见宽度
pub(super) fn row_rect(row: usize, item_width: f32) -> Rect {
    rect(
        2.0,
        row as f32 * super::layout::ROW + 2.0,
        (item_width - 4.0).max(1.0),
        super::layout::ROW - 4.0,
    )
}
