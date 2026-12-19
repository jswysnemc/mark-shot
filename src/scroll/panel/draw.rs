//! 【滚动截图】【面板绘制】编排纸面卡片、状态头、圆角双预览与分组工具栏，保持绘制入口单一

use super::{
    PanelButton, PanelLayout, chrome,
    preview::{self, PreviewState},
    theme::PanelStyle,
    toolbar,
};
use crate::{renderer::Painter, scroll::session::ScrollSession};
use shot_stitch::Axis;

/// 【滚动截图】【完整面板】将 session 和 state 按 layout 绘制到 p，hovered 与 pressed 表达按钮事务，无返回值
pub fn draw(
    p: &mut Painter,
    session: &mut ScrollSession,
    layout: &PanelLayout,
    hovered: Option<PanelButton>,
    pressed: Option<PanelButton>,
    state: &mut PreviewState,
) {
    let style = PanelStyle::current();
    // 1. 绘制圆角卡片底板与状态读数头
    chrome::draw_card(p, layout, &style);
    chrome::draw_header(p, layout, session, &style);

    // 2. 按原图尺寸绘制圆角预览舞台，未入帧时使用轻量骨架占位
    if let Some(area) = layout.preview {
        preview::draw_stage(p, area, &style);
        let horizontal = session.axis() == Axis::Horizontal;
        if let Some(view) = preview::layout(area, session.stitcher.dimensions(), session.axis())
            && let Some(image) = session.source()
        {
            preview::draw(p, image, &view, state, session.capture_range, &style);
        } else if let Some((detail, overview)) = preview::split_slots(area, horizontal) {
            preview::draw_placeholder(p, detail, overview, &style);
        }
    }

    // 3. 绘制底部捕获控制与结果操作工具栏
    toolbar::draw(p, session, layout, hovered, pressed, &style);
}
