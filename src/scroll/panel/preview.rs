//! 【滚动截图】【双预览】主细节画布与全景轨道共用圆角舞台，支持滚轮浏览、概览拖动与末端跟随

mod image;
mod surface;

use super::{capture_marker, theme::PanelStyle};
use crate::{
    renderer::{Painter, paths::rounded_rect_path},
    theme::Rgba,
};
use shot_stitch::Axis;
use tiny_skia::{Rect, Stroke};

const STAGE_INSET: f32 = 5.0;
const SLOT_GAP: f32 = 6.0;
const RAIL_RATIO: f32 = 0.22;
const RAIL_MIN: f32 = 40.0;
const RAIL_MAX: f32 = 58.0;
const RAIL_MAX_FRACTION: f32 = 0.32;
const OVERVIEW_PADDING: f32 = 4.0;
const OVERVIEW_RADIUS: f32 = 4.0;
const MARKER_RADIUS: f32 = 3.0;
const VIEW_MARKER_BORDER: Rgba = Rgba(20, 184, 166, 240);
const VIEW_MARKER_FILL: Rgba = Rgba(20, 184, 166, 32);

/// 【滚动截图】【浏览状态】记录概览当前浏览刻度以及是否持续跟随最新内容
#[derive(Default)]
pub struct PreviewState {
    pub scrub: f32,
    pub following: bool,
}

/// 【滚动截图】【预览几何】保存主细节槽、全景轨道、缩放比例、视口长度与最大浏览刻度
pub struct PreviewLayout {
    pub detail: Rect,
    pub overview: Option<Rect>,
    pub scale: f32,
    pub viewport: f32,
    pub max_scrub: f32,
    pub horizontal: bool,
}

impl PreviewState {
    /// 【滚动截图】【跟随构造】返回初始跟随最新内容的浏览状态，无参数
    pub fn new() -> Self {
        Self {
            scrub: 0.0,
            following: true,
        }
    }

    /// 【滚动截图】【内容同步】按 layout 限制 scrub，跟随状态始终定位到末端，无返回值
    pub fn sync(&mut self, layout: &PreviewLayout) {
        self.scrub = if self.following {
            layout.max_scrub
        } else {
            self.scrub.clamp(0.0, layout.max_scrub)
        };
    }

    /// 【滚动截图】【浏览定位】按 value 与 layout 更新原图坐标，返回是否变化，末端恢复跟随
    pub fn set(&mut self, value: f32, layout: &PreviewLayout) -> bool {
        let before = self.scrub;
        self.scrub = value.clamp(0.0, layout.max_scrub);
        self.following = self.scrub >= layout.max_scrub;
        self.scrub != before
    }
}

/// 【滚动截图】【双槽分区】按 area 与 horizontal 在舞台内缩后切分主细节槽和全景轨道，保持清晰留白
pub(super) fn split_slots(area: Rect, horizontal: bool) -> Option<(Rect, Option<Rect>)> {
    if area.width() < 40.0 || area.height() < 40.0 {
        return Some((area, None));
    }
    let Some(inner) = area.inset(STAGE_INSET, STAGE_INSET) else {
        return Some((area, None));
    };
    if inner.width() < 28.0 || inner.height() < 28.0 {
        return Some((area, None));
    }
    if horizontal {
        let rail_height = (inner.height() * RAIL_RATIO)
            .clamp(30.0, RAIL_MAX)
            .min(inner.height() * RAIL_MAX_FRACTION);
        let detail_height = inner.height() - SLOT_GAP - rail_height;
        if detail_height < 16.0 || rail_height < 12.0 {
            return Some((area, None));
        }
        let detail = Rect::from_xywh(inner.left(), inner.top(), inner.width(), detail_height)?;
        let overview = Rect::from_xywh(
            inner.left(),
            detail.bottom() + SLOT_GAP,
            inner.width(),
            rail_height,
        )?;
        Some((detail, Some(overview)))
    } else {
        let rail_width = (inner.width() * RAIL_RATIO)
            .clamp(RAIL_MIN, RAIL_MAX)
            .min(inner.width() * RAIL_MAX_FRACTION);
        let detail_width = inner.width() - SLOT_GAP - rail_width;
        if detail_width < 24.0 || rail_width < 12.0 {
            return Some((area, None));
        }
        let detail = Rect::from_xywh(inner.left(), inner.top(), detail_width, inner.height())?;
        let overview = Rect::from_xywh(
            detail.right() + SLOT_GAP,
            inner.top(),
            rail_width,
            inner.height(),
        )?;
        Some((detail, Some(overview)))
    }
}

/// 【滚动截图】【细节布局】按 area、dimensions 与 axis 返回主细节与全景轨道的几何和可浏览长度
pub fn layout(area: Rect, dimensions: (i32, i32), axis: Axis) -> Option<PreviewLayout> {
    let (w, h) = dimensions;
    if w <= 0 || h <= 0 {
        return None;
    }
    let horizontal = axis == Axis::Horizontal;
    let (detail, overview) = split_slots(area, horizontal)?;
    let scale = if horizontal {
        detail.height() / h as f32
    } else {
        detail.width() / w as f32
    };
    let length = if horizontal { w } else { h } as f32;
    let viewport = (if horizontal {
        detail.width()
    } else {
        detail.height()
    } / scale)
        .min(length);
    Some(PreviewLayout {
        detail,
        overview,
        scale,
        viewport,
        max_scrub: (length - viewport).max(0.0),
        horizontal,
    })
}

/// 【滚动截图】【概览矩形】按 layout 和 dimensions 在轨道留白内等比适配完整长图，返回竖向靠底、横向居中的图像范围
pub fn overview_rect(layout: &PreviewLayout, dimensions: (i32, i32)) -> Option<Rect> {
    let area = layout.overview?;
    let (w, h) = (dimensions.0 as f32, dimensions.1 as f32);
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let inner = area.inset(OVERVIEW_PADDING, OVERVIEW_PADDING)?;
    if inner.width() <= 0.0 || inner.height() <= 0.0 {
        return None;
    }
    let factor = (inner.width() / w).min(inner.height() / h);
    let width = (w * factor).max(1.0);
    let height = (h * factor).max(1.0);
    Rect::from_xywh(
        inner.left() + (inner.width() - width) * 0.5,
        if layout.horizontal {
            inner.top() + (inner.height() - height) * 0.5
        } else {
            inner.bottom() - height
        },
        width,
        height,
    )
}

/// 【滚动截图】【概览定位】将 position 映射到 layout 原图长度，offset 保留按下时相对可视窗口的位置，返回目标浏览坐标
pub fn scrub_at(position: (f64, f64), rect: Rect, layout: &PreviewLayout, offset: f32) -> f32 {
    let fraction = if layout.horizontal {
        (position.0 as f32 - rect.left()) / rect.width()
    } else {
        (position.1 as f32 - rect.top()) / rect.height()
    };
    fraction * (layout.max_scrub + layout.viewport) - offset
}

/// 【滚动截图】【舞台底板】按 area 与 style 绘制圆角预览舞台背景与发丝边框，无返回值
pub(super) fn draw_stage(p: &mut Painter<'_>, area: Rect, style: &PanelStyle) {
    surface::draw_stage(p, area, style);
}

/// 【滚动截图】【空态占位】按 detail、overview 与 style 绘制骨架预览与概览轨道，避免空槽跳变，无返回值
pub(super) fn draw_placeholder(
    p: &mut Painter<'_>,
    detail: Rect,
    overview: Option<Rect>,
    style: &PanelStyle,
) {
    surface::draw_placeholder(p, detail, overview, style);
}

/// 【滚动截图】【预览绘制】按 image、layout、state 与 style 绘制主细节画布、全景轨道及捕获和浏览双框，无返回值
pub(super) fn draw(
    p: &mut Painter<'_>,
    image: shot_stitch::StitchedView<'_>,
    layout: &PreviewLayout,
    state: &mut PreviewState,
    capture_range: Option<(i32, i32)>,
    style: &PanelStyle,
) {
    state.sync(layout);
    surface::draw_rail(p, layout.overview, style);

    // 1. 将当前浏览切片按比例居中或满幅绘制到主细节槽，使用圆角蒙版与细边框突出画面
    let origin = if layout.horizontal {
        (state.scrub, 0.0)
    } else {
        (0.0, state.scrub)
    };
    let detail_target = if layout.horizontal {
        let visible_width = (image.width() as f32 * layout.scale).min(layout.detail.width());
        Rect::from_xywh(
            layout.detail.left() + (layout.detail.width() - visible_width) * 0.5,
            layout.detail.top(),
            visible_width.max(1.0),
            layout.detail.height(),
        )
        .unwrap_or(layout.detail)
    } else {
        let visible_height = (image.height() as f32 * layout.scale).min(layout.detail.height());
        Rect::from_xywh(
            layout.detail.left(),
            layout.detail.top() + (layout.detail.height() - visible_height) * 0.5,
            layout.detail.width(),
            visible_height.max(1.0),
        )
        .unwrap_or(layout.detail)
    };
    image::draw_rounded(
        p,
        image,
        detail_target,
        layout.scale,
        origin,
        surface::SLOT_RADIUS,
        style.image_border,
    );

    // 2. 在全景轨道内绘制完整长图缩略、最近捕获范围与当前浏览范围
    if let Some(rect) = overview_rect(layout, (image.width(), image.height())) {
        image::draw_rounded(
            p,
            image,
            rect,
            rect.width() / image.width() as f32,
            (0.0, 0.0),
            OVERVIEW_RADIUS,
            style.image_border,
        );
        let length = (layout.max_scrub + layout.viewport).max(1.0);
        if let Some(range) = capture_range {
            capture_marker::draw(p, rect, length, layout.horizontal, range);
        }
        draw_viewport_marker(p, rect, layout, state, length);
    }
}

/// 【滚动截图】【浏览框】按概览图像 rect、layout 与 state 绘制低饱和青色浏览范围框，无返回值
fn draw_viewport_marker(
    p: &mut Painter<'_>,
    rect: Rect,
    layout: &PreviewLayout,
    state: &PreviewState,
    length: f32,
) {
    let marker = if layout.horizontal {
        Rect::from_xywh(
            rect.left() + rect.width() * state.scrub / length,
            rect.top(),
            (rect.width() * layout.viewport / length).max(3.0),
            rect.height(),
        )
    } else {
        Rect::from_xywh(
            rect.left(),
            rect.top() + rect.height() * state.scrub / length,
            rect.width(),
            (rect.height() * layout.viewport / length).max(3.0),
        )
    };
    let Some(marker) = marker.and_then(|marker| marker.intersect(&rect)) else {
        return;
    };
    let radius = MARKER_RADIUS
        .min(marker.width() * 0.5)
        .min(marker.height() * 0.5);
    p.fill_rounded(marker, radius, VIEW_MARKER_FILL);
    if let Some(path) = rounded_rect_path(&marker, radius, true, true, true, true) {
        p.stroke_path(
            &path,
            VIEW_MARKER_BORDER,
            &Stroke {
                width: 2.0,
                ..Default::default()
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【滚动截图测试】【青色标记色域】锁定浏览范围框边线颜色，确保外部连续边线检测仍可识别
    #[test]
    fn viewport_marker_color_stays_in_detection_range() {
        let Rgba(red, green, blue, alpha) = VIEW_MARKER_BORDER;
        assert!(alpha >= 220);
        assert!(red < 90 && green > 165 && blue > 145);
    }
}
