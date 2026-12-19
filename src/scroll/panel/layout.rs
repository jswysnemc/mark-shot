//! 【滚动截图】【面板布局】纸面卡片内边距、状态头、圆角预览舞台与居中分组工具栏共用一套紧凑几何

use super::PanelButton;
use tiny_skia::Rect;

/// 【滚动截图】【面板几何】保存卡片、状态头、预览舞台、分隔线与六个按钮的绘制和命中矩形
pub struct PanelLayout {
    pub rect: Rect,
    pub preview: Option<Rect>,
    pub status: Rect,
    pub divider: Option<Rect>,
    pub buttons: Vec<(PanelButton, Rect)>,
    pub fits_without_overlap: bool,
}

pub const PANEL_WIDTH: f32 = 316.0;
const PADDING_X: f32 = 12.0;
const PADDING_TOP: f32 = 12.0;
const PADDING_BOTTOM: f32 = 10.0;
const HEADER_HEIGHT: f32 = 22.0;
const HEADER_GAP: f32 = 8.0;
const TOOLBAR_GAP: f32 = 10.0;
const TOOLBAR_HEIGHT: f32 = 34.0;
const PLACEMENT_GAP: f32 = 10.0;
const PREVIEW_MIN_HEIGHT: f32 = 112.0;
const PREVIEW_MAX_HEIGHT: f32 = 376.0;
const PREVIEW_FILL_RATIO: f32 = 0.74;
const BUTTON_WIDTH: f32 = 38.0;
const BUTTON_HEIGHT: f32 = 34.0;
const SAVE_WIDTH: f32 = 42.0;
const BUTTON_GAP: f32 = 9.0;
const DIVIDER_SPACE: f32 = 16.0;
const SAVE_GAP: f32 = 7.0;
const DIVIDER_WIDTH: f32 = 1.0;
const DIVIDER_HEIGHT: f32 = 18.0;
const TOOLBAR_WIDTH: f32 =
    BUTTON_WIDTH * 5.0 + SAVE_WIDTH + BUTTON_GAP * 2.0 + DIVIDER_SPACE + SAVE_GAP * 2.0;

/// 【滚动截图】【面板定位】按 local_region、monitor_size 和 preview_size 返回紧凑布局，使用左右上下四处候选避让
pub fn layout(
    local_region: Rect,
    monitor_size: (f32, f32),
    preview_size: Option<(u32, u32)>,
) -> PanelLayout {
    constrained_layout(local_region, monitor_size, preview_size, None)
}

/// 【滚动截图】【受限布局】按原输出定位 local_region，limits 仅限制控制区域尺寸，preview_size 保持原图比例，返回绘制与输入共用布局
pub fn constrained_layout(
    local_region: Rect,
    monitor_size: (f32, f32),
    preview_size: Option<(u32, u32)>,
    limits: Option<(u32, u32)>,
) -> PanelLayout {
    let (mon_w, mon_h) = monitor_size;
    let available_width = limits
        .map_or(mon_w, |(width, _)| mon_w.min(width as f32))
        .max(1.0);
    let available_height = limits
        .map_or(mon_h, |(_, height)| mon_h.min(height as f32))
        .max(1.0);
    let width = PANEL_WIDTH.min(available_width);
    let inner_width = (width - PADDING_X * 2.0).max(1.0);
    let chrome =
        PADDING_TOP + HEADER_HEIGHT + HEADER_GAP + TOOLBAR_GAP + TOOLBAR_HEIGHT + PADDING_BOTTOM;
    let image_height = preview_size
        .map_or(PREVIEW_MIN_HEIGHT, |(w, h)| {
            (h as f32 * inner_width * PREVIEW_FILL_RATIO / w.max(1) as f32)
                .clamp(PREVIEW_MIN_HEIGHT, PREVIEW_MAX_HEIGHT)
        })
        .min((available_height - chrome).max(1.0));
    let height = (chrome + image_height).min(available_height);
    let clamp = |x: f32, y: f32| {
        Rect::from_xywh(
            x.clamp(0.0, (mon_w - width).max(0.0)),
            y.clamp(0.0, (mon_h - height).max(0.0)),
            width,
            height,
        )
        .unwrap()
    };
    // 1. 仅接受完整位于输出内且不与选区相交的候选区域
    let candidates = [
        (local_region.right() + PLACEMENT_GAP, local_region.top()),
        (
            local_region.left() - PLACEMENT_GAP - width,
            local_region.top(),
        ),
        (local_region.left(), local_region.bottom() + PLACEMENT_GAP),
        (
            local_region.left(),
            local_region.top() - PLACEMENT_GAP - height,
        ),
    ];
    let safe = candidates
        .into_iter()
        .map(|(x, y)| clamp(x, y))
        .find(|rect| rect.intersect(&local_region).is_none());
    let fits_without_overlap = safe.is_some();
    let rect =
        safe.unwrap_or_else(|| clamp(local_region.right() + PLACEMENT_GAP, local_region.top()));

    // 2. 自上而下划分状态头与预览舞台，舞台高度不超过工具栏上方剩余空间
    let inner_left = rect.left() + PADDING_X;
    let status = Rect::from_xywh(
        inner_left,
        rect.top() + PADDING_TOP,
        inner_width,
        HEADER_HEIGHT,
    )
    .unwrap();
    let toolbar_top = rect.bottom() - PADDING_BOTTOM - TOOLBAR_HEIGHT;
    let preview_top = status.bottom() + HEADER_GAP;
    let preview_height = image_height.min((toolbar_top - TOOLBAR_GAP - preview_top).max(0.0));
    let preview = (preview_height > 1.0)
        .then(|| Rect::from_xywh(inner_left, preview_top, inner_width, preview_height))
        .flatten();

    // 3. 工具栏居中均布以保持稳定操作热区，仅在捕获控制与结果操作之间放置轻量分隔线
    let row_scale = (inner_width / TOOLBAR_WIDTH).min(1.0);
    let button_width = BUTTON_WIDTH * row_scale;
    let save_width = SAVE_WIDTH * row_scale;
    let button_height = BUTTON_HEIGHT * row_scale;
    let gap = BUTTON_GAP * row_scale;
    let divider_space = DIVIDER_SPACE * row_scale;
    let save_gap = SAVE_GAP * row_scale;
    let total_width = (TOOLBAR_WIDTH * row_scale).min(inner_width);
    let button_y = toolbar_top + (TOOLBAR_HEIGHT - button_height) * 0.5;
    let mut buttons = Vec::with_capacity(6);
    let mut x = inner_left + (inner_width - total_width).max(0.0) * 0.5;
    push_button(
        &mut buttons,
        &mut x,
        button_y,
        button_height,
        PanelButton::ToggleAxis,
        button_width,
    );
    x += gap;
    push_button(
        &mut buttons,
        &mut x,
        button_y,
        button_height,
        PanelButton::TogglePause,
        button_width,
    );
    let pause_right = x;
    let annotate_left = x + divider_space;
    x = annotate_left;
    push_button(
        &mut buttons,
        &mut x,
        button_y,
        button_height,
        PanelButton::Annotate,
        button_width,
    );
    x += save_gap;
    push_button(
        &mut buttons,
        &mut x,
        button_y,
        button_height,
        PanelButton::Save,
        save_width,
    );
    x += save_gap;
    push_button(
        &mut buttons,
        &mut x,
        button_y,
        button_height,
        PanelButton::Copy,
        button_width,
    );
    x += gap;
    push_button(
        &mut buttons,
        &mut x,
        button_y,
        button_height,
        PanelButton::Cancel,
        button_width,
    );
    let divider_height = (DIVIDER_HEIGHT * row_scale).max(1.0);
    let divider = Rect::from_xywh(
        (pause_right + annotate_left - DIVIDER_WIDTH) * 0.5,
        toolbar_top + (TOOLBAR_HEIGHT - divider_height) * 0.5,
        DIVIDER_WIDTH,
        divider_height,
    );
    PanelLayout {
        rect,
        preview,
        status,
        divider,
        buttons,
        fits_without_overlap,
    }
}

/// 【滚动截图】【按钮排布】按 buttons、游标 x、高度与宽度追加一个按钮矩形并前移游标，无返回值
fn push_button(
    buttons: &mut Vec<(PanelButton, Rect)>,
    x: &mut f32,
    y: f32,
    height: f32,
    button: PanelButton,
    width: f32,
) {
    if let Some(rect) = Rect::from_xywh(*x, y, width, height) {
        buttons.push((button, rect));
    }
    *x += width;
}

/// 【滚动截图】【按钮命中】按 layout 和 local 返回当前鼠标所指按钮，按钮外返回空值
pub fn hit_test(layout: &PanelLayout, local: (f64, f64)) -> Option<PanelButton> {
    layout
        .buttons
        .iter()
        .find(|(_, rect)| super::contains(*rect, local))
        .map(|(button, _)| *button)
}
