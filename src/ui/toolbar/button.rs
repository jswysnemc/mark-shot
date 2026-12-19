//! 【截图工具栏】【按钮样式】按按钮角色与交互状态解析底板、描边与前景色，统一对齐菜单令牌

use super::ToolbarButton;
use crate::{
    theme::{Rgba, toolbar::Palette},
    types::Finish,
    ui::menu_style::MenuStyle,
};
use tiny_skia::Rect;

pub(super) const CARET_SIZE: f32 = 12.0;
const BUTTON_RADIUS: f32 = 8.0;
const MIN_RADIUS: f32 = 3.0;

/// 【截图工具栏】【底板类型】表达按钮背景为纯色或主操作纵向渐变
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ButtonFill {
    Solid(Rgba),
    Gradient(Rgba, Rgba),
}

/// 【截图工具栏】【按钮外观】保存底板、边框、主图标和下拉箭头的解析结果
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ButtonVisual {
    pub fill: Option<ButtonFill>,
    pub border: Option<Rgba>,
    pub ink: Rgba,
    pub caret: Rgba,
}

/// 【截图工具栏】【按钮圆角】按 cell 的最小边长返回自适应圆角，避免窄屏按钮变成尖角方块
pub(super) fn radius(cell: Rect) -> f32 {
    (cell.width().min(cell.height()) * 0.28).clamp(MIN_RADIUS, BUTTON_RADIUS)
}

/// 【截图工具栏】【按钮外观】按 button、disabled、hovered、selected 与 base_icon 返回当前主题外观
pub(super) fn visual(
    button: ToolbarButton,
    disabled: bool,
    hovered: bool,
    selected: bool,
    base_icon: Rgba,
) -> ButtonVisual {
    resolve(
        &MenuStyle::current(),
        &Palette::current(),
        base_icon,
        button,
        disabled,
        hovered,
        selected,
    )
}

/// 【截图工具栏】【状态解析】按 menu、palette、base_icon 与交互状态返回角色化按钮外观，纯函数便于测试
fn resolve(
    menu: &MenuStyle,
    palette: &Palette,
    base_icon: Rgba,
    button: ToolbarButton,
    disabled: bool,
    hovered: bool,
    selected: bool,
) -> ButtonVisual {
    if disabled {
        return ButtonVisual {
            fill: None,
            border: None,
            ink: menu.disabled_text,
            caret: menu.disabled_text,
        };
    }
    // 1. 主保存操作使用实心渐变与白色图标，悬停时切换为更亮的一组主色
    if matches!(button, ToolbarButton::SaveAs) {
        let (top, bottom, border) = if hovered {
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
        return ButtonVisual {
            fill: Some(ButtonFill::Gradient(top, bottom)),
            border: Some(border),
            ink: palette.primary_text,
            caret: palette.primary_text,
        };
    }
    // 2. 取消按钮仅在悬停时呈现轻量危险态，离开后保持安静
    if matches!(button, ToolbarButton::Cancel) {
        return if hovered {
            ButtonVisual {
                fill: Some(ButtonFill::Solid(menu.danger_hover_fill)),
                border: Some(menu.danger_hover_border),
                ink: menu.danger_hover_text,
                caret: menu.danger_hover_text,
            }
        } else {
            ButtonVisual {
                fill: None,
                border: None,
                ink: base_icon,
                caret: menu.muted_text,
            }
        };
    }
    // 3. 复制按钮常驻使用强调色图标但不再占用底板，悬停时才出现强调胶囊
    if matches!(button, ToolbarButton::Finish(Finish::Copy)) {
        return if hovered {
            ButtonVisual {
                fill: Some(ButtonFill::Solid(menu.selected_hover_fill)),
                border: Some(menu.selected_hover_border),
                ink: menu.selected_text,
                caret: menu.selected_text,
            }
        } else {
            ButtonVisual {
                fill: None,
                border: None,
                ink: menu.accent,
                caret: menu.accent,
            }
        };
    }
    // 4. 当前工具使用柔和主题色底板和强调图标，与普通悬停的中性胶囊保持层级差异
    if selected {
        let (fill, border) = if hovered {
            (menu.selected_hover_fill, menu.selected_hover_border)
        } else {
            (menu.selected_fill, menu.selected_border)
        };
        return ButtonVisual {
            fill: Some(ButtonFill::Solid(fill)),
            border: Some(border),
            ink: menu.selected_text,
            caret: menu.selected_text,
        };
    }
    if hovered {
        return ButtonVisual {
            fill: Some(ButtonFill::Solid(menu.hover_fill)),
            border: Some(menu.hover_border),
            ink: menu.hover_text,
            caret: menu.hover_text,
        };
    }
    ButtonVisual {
        fill: None,
        border: None,
        ink: base_icon,
        caret: menu.muted_text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Mode;

    /// 【工具栏测试】【按钮外观】按 mode 和交互状态解析按钮外观，基础图标固定为前景色
    fn resolve_for(
        mode: Mode,
        button: ToolbarButton,
        disabled: bool,
        hovered: bool,
        selected: bool,
    ) -> ButtonVisual {
        let base = Rgba(15, 23, 42, 255);
        resolve(
            &MenuStyle::new(mode),
            &Palette::new(mode),
            base,
            button,
            disabled,
            hovered,
            selected,
        )
    }

    /// 【工具栏测试】【悬停与选中分层】验证普通悬停为中性胶囊，选中工具为强调色底板并强化选中悬停态
    #[test]
    fn hover_and_selected_use_distinct_menu_tokens() {
        let menu = MenuStyle::new(Mode::Light);
        let button = ToolbarButton::Tool(crate::tools::Tool::Pen);
        let hovered = resolve_for(Mode::Light, button, false, true, false);
        assert_eq!(hovered.fill, Some(ButtonFill::Solid(menu.hover_fill)));
        assert_eq!(hovered.border, Some(menu.hover_border));
        assert_eq!(hovered.ink, menu.hover_text);
        let selected = resolve_for(Mode::Light, button, false, false, true);
        assert_eq!(selected.fill, Some(ButtonFill::Solid(menu.selected_fill)));
        assert_eq!(selected.border, Some(menu.selected_border));
        assert_eq!(selected.ink, menu.selected_text);
        let selected_hovered = resolve_for(Mode::Light, button, false, true, true);
        assert_eq!(
            selected_hovered.fill,
            Some(ButtonFill::Solid(menu.selected_hover_fill))
        );
        assert_eq!(selected_hovered.border, Some(menu.selected_hover_border));
        assert_ne!(hovered.fill, selected.fill);
    }

    /// 【工具栏测试】【复制与保存角色】验证复制常驻强调色图标但无底板，主保存按钮使用渐变与禁用态弱化
    #[test]
    fn copy_stays_quiet_and_save_keeps_primary_gradient() {
        for mode in [Mode::Light, Mode::Dark] {
            let menu = MenuStyle::new(mode);
            let copy = ToolbarButton::Finish(Finish::Copy);
            let resting = resolve_for(mode, copy, false, false, false);
            assert!(resting.fill.is_none() && resting.border.is_none());
            assert_eq!(resting.ink, menu.accent);
            let hovered = resolve_for(mode, copy, false, true, false);
            assert_eq!(
                hovered.fill,
                Some(ButtonFill::Solid(menu.selected_hover_fill))
            );
            let save = resolve_for(mode, ToolbarButton::SaveAs, false, false, false);
            assert!(matches!(save.fill, Some(ButtonFill::Gradient(_, _))));
            assert_eq!(save.ink, Palette::new(mode).primary_text);
            let disabled = resolve_for(mode, ToolbarButton::SaveAs, true, true, false);
            assert!(disabled.fill.is_none());
            assert_eq!(disabled.ink, menu.disabled_text);
        }
    }

    /// 【工具栏测试】【圆角自适应】验证按钮圆角随尺寸收敛并限制在 3 至 8 逻辑像素之间
    #[test]
    fn radius_scales_with_button_size() {
        let rect = |side: f32| Rect::from_xywh(0.0, 0.0, side, side).unwrap();
        assert_eq!(radius(rect(30.0)), 8.0);
        assert!(radius(rect(20.0)) < 8.0);
        assert_eq!(radius(rect(8.0)), 3.0);
    }
}
