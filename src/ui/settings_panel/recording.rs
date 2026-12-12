//! 【录屏工具】【属性绘制】将视频设置和采集选项分组，图标说明参数，文字显示当前值

use super::{SettingsAction, SettingsPanel, SettingsWidget, draw_controls::draw_chip_frame};
use crate::{
    config::recording::Recording,
    features::recording::tool_options::Parameter,
    renderer::{Painter, paths::rounded_rect_path, text::TextStyle},
    theme::{Rgba, toolbar::Palette},
    ui::{icons, language::Language, toolbar::metrics},
};
use cosmic_text::Weight;
use tiny_skia::{Rect, Stroke};

const CHIP_RADIUS: f32 = 6.5;

pub(crate) const WIDGETS: &[SettingsWidget] = &[
    control(Parameter::Format, icons::RECORD_FORMAT),
    control(Parameter::Fps, icons::RECORD_FPS),
    control(Parameter::Quality, icons::RECORD_QUALITY),
    control(Parameter::Encoder, icons::RECORD_ENCODER),
    SettingsWidget::Separator,
    control(Parameter::Countdown, icons::RECORD_COUNTDOWN),
    control(Parameter::Audio, icons::RECORD_MICROPHONE),
    control(Parameter::Cursor, icons::PICK),
    SettingsWidget::Separator,
    SettingsWidget::Action {
        action: SettingsAction::StartRecording,
        svg: icons::VIDEO,
    },
];

/// 【录屏工具】【参数控件】按 parameter 和 svg 返回使用统一动作入口的参数按钮
const fn control(parameter: Parameter, svg: &'static str) -> SettingsWidget {
    SettingsWidget::Action {
        action: SettingsAction::Recording(parameter),
        svg,
    }
}

/// 【录屏工具】【稳定宽度】按 parameter 和当前语言返回容纳最长短标签的基础宽度，调整参数时不移动开始按钮
pub(super) fn width(parameter: Parameter) -> f32 {
    let cn = Language::current() == Language::Chinese;
    match parameter {
        Parameter::Format => 64.0,
        Parameter::Fps => 72.0,
        Parameter::Countdown | Parameter::Audio => 76.0,
        Parameter::Encoder if !cn => 98.0,
        Parameter::Quality if !cn => 94.0,
        Parameter::Quality => 74.0,
        Parameter::Cursor if !cn => 76.0,
        _ => 64.0,
    }
}

/// 【录屏工具】【显示文案】按 parameter、config 与中文标记 cn 返回精简取值，保留帧率和时间单位
fn value(parameter: Parameter, config: &Recording, cn: bool) -> String {
    if !parameter.enabled(config) {
        return if cn { "关闭" } else { "Off" }.into();
    }
    match parameter {
        Parameter::Fps => format!("{} fps", config.frame_rate()),
        Parameter::Countdown if config.countdown == 0 => if cn { "无延时" } else { "Off" }.into(),
        Parameter::Audio => match (config.audio.as_str(), cn) {
            ("system", true) => "系统",
            ("system", false) => "System",
            ("microphone", true) => "麦克风",
            ("microphone", false) => "Mic",
            (_, true) => "静音",
            (_, false) => "Mute",
        }
        .into(),
        Parameter::Cursor if !config.cursor => if cn { "隐藏" } else { "Hide" }.into(),
        Parameter::Quality if !cn && config.quality == "efficient" => "Small".into(),
        _ => parameter
            .choices(config, cn)
            .into_iter()
            .nth(parameter.selected(config))
            .unwrap_or_default(),
    }
}

/// 【录屏工具】【内容对齐】按 rect 居中排列 svg 与 label，ink 指定前景色，dropdown 决定是否绘制箭头，无返回值
fn content(
    painter: &mut Painter<'_>,
    rect: Rect,
    svg: &'static str,
    label: &str,
    ink: Rgba,
    dropdown: bool,
) {
    let scale = metrics::properties_scale();
    let icon = 15.0 * scale;
    let gap = if dropdown { 4.0 } else { 6.0 } * scale;
    let arrow = if dropdown { 12.0 * scale } else { 0.0 };
    let font = metrics::font();
    let style = TextStyle::new(font, ink.color()).weight(if dropdown {
        Weight::MEDIUM
    } else {
        Weight::SEMIBOLD
    });
    let available = (rect.width() - icon - gap - arrow - 4.0 * scale).max(1.0);
    let fitted = crate::ui::controls::fit_label(painter, label, font, available);
    let width = painter.measure_styled(&fitted, style);
    let left = rect.left() + (rect.width() - icon - gap - width - arrow) * 0.5;
    let center = rect.top() + rect.height() * 0.5;
    painter.icon(svg, icon, left, center - icon * 0.5, ink);
    if let Some(area) = Rect::from_xywh(left + icon + gap, rect.top(), width, rect.height()) {
        painter.text(area, &fitted, style);
    }
    if dropdown {
        painter.icon(
            icons::CHEVRON_DOWN,
            10.0 * scale,
            left + icon + gap + width + 2.0 * scale,
            center - 5.0 * scale,
            ink.with_alpha(125),
        );
    }
}

/// 【录屏工具】【属性按钮】按 panel、action 和交互状态在 rect 内绘制 svg 与取值，返回是否处理了该动作
pub(super) fn draw(
    painter: &mut Painter<'_>,
    panel: &SettingsPanel,
    action: SettingsAction,
    svg: &'static str,
    rect: Rect,
    is_hovered: bool,
    is_selected: bool,
) -> bool {
    let cn = Language::current() == Language::Chinese;
    let palette = Palette::current();
    match action {
        SettingsAction::Recording(parameter) => {
            // 1. 【录屏工具】【参数状态】禁用项降低对比度，当前展开项保留高亮
            let config = &panel.recording;
            let enabled = parameter.enabled(config);
            let ink = if !enabled {
                palette.muted_text.with_alpha(110)
            } else if is_selected {
                painter.fill_rounded(rect, CHIP_RADIUS, palette.active_fill);
                palette.strong_text
            } else if is_hovered {
                painter.fill_rounded(rect, CHIP_RADIUS, palette.soft_hover_fill);
                palette.strong_text
            } else {
                palette.text
            };
            let icon = match parameter {
                Parameter::Audio if !enabled || config.audio == "off" => icons::RECORD_MUTE,
                Parameter::Audio if config.audio == "system" => icons::RECORD_SOUND,
                _ => svg,
            };
            content(
                painter,
                rect,
                icon,
                &value(parameter, config, cn),
                ink,
                true,
            );
            true
        }
        SettingsAction::StartRecording => {
            // 2. 【录屏工具】【开始按钮】仅开始操作常驻强调色，其余选项在悬停或展开时显示背景
            let ready = panel.recording_ready;
            if ready {
                let (top, bottom, border) = if is_hovered {
                    (
                        palette.primary_hover_top,
                        palette.primary_hover_bottom,
                        palette.primary_hover_border,
                    )
                } else {
                    (
                        palette.primary_top,
                        palette.primary_bottom,
                        palette.primary_border,
                    )
                };
                painter.fill_rounded_gradient(rect, CHIP_RADIUS, top.color(), bottom.color());
                if let Some(path) = rounded_rect_path(&rect, CHIP_RADIUS, true, true, true, true) {
                    painter.stroke_path(
                        &path,
                        border,
                        &Stroke {
                            width: 1.0,
                            ..Default::default()
                        },
                    );
                }
            } else {
                draw_chip_frame(
                    painter,
                    rect,
                    CHIP_RADIUS,
                    palette.control_fill,
                    palette.control_border,
                    1.0,
                );
            }

            let ink = if ready {
                palette.primary_text
            } else {
                palette.muted_text.with_alpha(120)
            };
            let label = if cn { "开始录制" } else { "Start" };
            content(painter, rect, svg, label, ink, false);
            true
        }
        _ => false,
    }
}
