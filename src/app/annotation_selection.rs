//! 【标注选框】【截图衔接】维护删除按钮的窗口位置、鼠标归属和损坏区域，绘制不进入导出

use crate::{
    editor::{EditorState, dirty::mark_dirty},
    features::annotation_selection::chrome,
    tools::Tool,
    types::{AnnotationShape, MouseButton},
};
use tiny_skia::Rect;

#[derive(Default)]
pub(crate) struct State {
    pub frame: Option<(usize, Rect)>,
    pub cache: Option<crate::ui::annotation_selection::delete_cache::Cache>,
    held: bool,
}

/// 【标注选框】【可见按钮】按 state 当前标注与 monitor 返回窗口逻辑位置，截图隐藏、文字工具和无选择时返回空值
fn rect(state: &EditorState, monitor: usize) -> Option<Rect> {
    if state.selected_tool != Tool::Pick
        || state.ui_hidden
        || state.selection_translation.busy()
        || state.upload.busy()
    {
        return None;
    }
    if state.selected_annotation_ids().len() > 1 {
        return super::annotation_collection::chrome::delete_rect(state, monitor);
    }
    let annotation = state
        .text_session
        .as_ref()
        .filter(|session| session.original_id.is_some())
        .map(|session| session.presented())
        .or_else(|| {
            state
                .pending
                .as_ref()
                .filter(|_| state.ann_drag.is_some())
                .or_else(|| {
                    state
                        .selected_annotation_index()
                        .and_then(|index| state.annotations.get(index))
                })
        })?;
    let placement = state.placements.get(monitor)?;
    state
        .canvas_local_rect(annotation.damage_bbox(false), monitor)?
        .intersect(&placement.rect()?)?;
    let ruler_frame = state.canvas_ruler_frame(annotation);
    let frame = if let Some(ruler) = ruler_frame {
        ruler.rect
    } else {
        crate::features::annotation_selection::frame::bounds(annotation, state.hit_window_units())?
    };
    let radial = !matches!(annotation.shape, AnnotationShape::Ruler { measurement } if measurement.mode() == crate::features::ruler::RulerMode::Angle);
    let corners = if let Some(ruler) = ruler_frame {
        ruler.corners()
    } else {
        chrome::corners(frame).map(|point| match annotation.shape {
            AnnotationShape::Number { mark } => mark.to_visual(point),
            AnnotationShape::Redact { filter } => filter.to_visual(point),
            AnnotationShape::Magnifier { magnifier } => magnifier.to_visual(point),
            _ => annotation.to_visual(point),
        })
    };
    let visual = Rect::from_points(&corners.map(|(x, y)| tiny_skia::Point::from_xy(x, y)))?;
    let local = state.canvas_local_rect(visual, monitor)?;
    let offset = placement.offset();
    let screen_corners = corners.map(|point| {
        let mapped = state
            .canvas_transform()
            .to_screen((f64::from(point.0), f64::from(point.1)));
        (mapped.0 as f32 - offset.0, mapped.1 as f32 - offset.1)
    });
    Some(delete_rect_avoiding(
        state,
        monitor,
        local,
        screen_corners,
        radial,
        (placement.size.0 as f32, placement.size.1 as f32),
    ))
}

/// 【标注选框】【边缘避让删除】默认沿右上外角放置，仅当屏幕边界夹紧后遮挡自身标注或工具栏时翻转其余外角
pub(crate) fn delete_rect_avoiding(
    state: &EditorState,
    monitor: usize,
    local: Rect,
    corners: [chrome::Point; 4],
    radial: bool,
    size: (f32, f32),
) -> Rect {
    use crate::ui::panel::UiPanel;
    let primary = chrome::delete_rect(local, corners[1], radial, size);
    let ui_obstacles: Vec<Rect> = [
        (state.toolbar.monitor_idx, state.toolbar.rect()),
        (
            state.action_toolbar.monitor_idx,
            state.action_toolbar.rect(),
        ),
        (
            state.settings_panel.monitor_idx,
            state.settings_panel.rect(),
        ),
    ]
    .into_iter()
    .filter_map(|(owner, rect)| (owner == monitor).then_some(rect).flatten())
    .collect();
    let score = |candidate: Rect| -> f64 {
        let self_overlap = crate::app::panels::avoidance::overlap_area(candidate, local) * 100.0;
        let ui_overlap = ui_obstacles
            .iter()
            .map(|rect| crate::app::panels::avoidance::overlap_area(candidate, *rect) * 80.0)
            .sum::<f64>();
        self_overlap + ui_overlap
    };
    let primary_score = score(primary);
    if primary_score == 0.0 {
        return primary;
    }
    let mut best = primary;
    let mut minimum = primary_score;
    for corner in [corners[2], corners[0], corners[3]] {
        let candidate = chrome::delete_rect(local, corner, true, size);
        let cost = score(candidate);
        if cost == 0.0 {
            return candidate;
        }
        if cost < minimum {
            minimum = cost;
            best = candidate;
        }
    }
    best
}

/// 【标注选框】【位置同步】按 state 的活动输出登记旧新按钮范围，dirty 返回局部重绘，静止按钮不增加绘制
pub(super) fn sync(state: &mut EditorState, dirty: &mut u32) {
    let monitor = state.input.pointer.monitor_idx;
    let current = rect(state, monitor).map(|rect| (monitor, rect));
    let scale = state.placements[monitor].scale;
    let hovered = hovered(state);
    let unchanged_cache = current.is_none()
        || current.is_some_and(|(_, rect)| {
            state
                .annotation_selection
                .cache
                .as_ref()
                .is_some_and(|cache| cache.matches(rect, scale, hovered))
        });
    if current != state.annotation_selection.frame || !unchanged_cache {
        for (monitor, rect) in state.annotation_selection.frame.into_iter().chain(current) {
            state.damage_local(monitor, rect.outset(5.0, 5.0).unwrap_or(rect));
            mark_dirty(dirty, monitor);
        }
        state.annotation_selection.frame = current;
        state.annotation_selection.cache = current.and_then(|(_, rect)| {
            crate::ui::annotation_selection::delete_cache::Cache::new(rect, scale, hovered)
        });
    }
}

/// 【标注选框】【删除命中】按 state 当前指针返回是否位于本次删除按钮，未选中或不在活动输出时为否
pub(crate) fn hovered(state: &EditorState) -> bool {
    rect(state, state.input.pointer.monitor_idx).is_some_and(|rect| {
        crate::ui::selection_size::state::contains(rect, state.input.pointer.local)
    })
}

/// 【标注选框】【左键删除】处理 state 已通过界面命中检查的左键按下，dirty 返回真实删除及旧按钮清理，返回是否消费
pub(super) fn press(state: &mut EditorState, dirty: &mut u32) -> bool {
    if state.ann_drag.is_some() || state.collection.drag.is_some() || !hovered(state) {
        return false;
    }
    state.annotation_selection.held = true;
    crate::editor::text_session::commit(state, dirty);
    crate::tools::pick::delete_annotation(state, dirty);
    super::input::refresh_panels(state, dirty);
    sync(state, dirty);
    true
}

/// 【标注选框】【释放归属】按 button 和 pressed 结束 state 中删除按钮的左键持有，返回是否消费，右键释放不结束左键
pub(super) fn release(state: &mut EditorState, button: MouseButton, pressed: bool) -> bool {
    if state.annotation_selection.held && !pressed && button == MouseButton::Left {
        state.annotation_selection.held = false;
        return true;
    }
    false
}
