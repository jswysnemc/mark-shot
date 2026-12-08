//! 【浮层避让】【统一评分】集中采集当前显示器的标注、选区、界面与指针障碍，为各浮层提供一致的避让决策

use crate::{
    editor::{EditorState, edits::active_annotation_idx},
    ui::panel::UiPanel,
};
use tiny_skia::Rect;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct CollectOptions {
    pub exclude_toolbar: bool,
    pub exclude_action_toolbar: bool,
    pub exclude_settings: bool,
    pub exclude_selection_size: bool,
    pub exclude_popovers: bool,
    pub exclude_translation: bool,
    pub include_pointer: bool,
    pub pointer_radius: f32,
}

impl CollectOptions {
    /// 【浮层避让】【默认选项】无参数，返回包含全部界面与标注、不含指针的采集选项
    pub(crate) fn ui_and_annotations() -> Self {
        Self {
            pointer_radius: 18.0,
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Weights {
    pub active_annotation: f64,
    pub ui_panels: f64,
    pub pointer: f64,
    pub annotations: f64,
    pub selection: f64,
}

impl Default for Weights {
    /// 【浮层避让】【默认权重】无参数，按界面面板防堆叠 > 活动标注 > 指针 > 普通标注 > 选区内部排序
    fn default() -> Self {
        Self {
            active_annotation: 100.0,
            ui_panels: 1000.0,
            pointer: 60.0,
            annotations: 40.0,
            selection: 20.0,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct SceneObstacles {
    pub selection: Option<Rect>,
    pub annotations: Vec<Rect>,
    pub active_annotation: Option<Rect>,
    pub ui_panels: Vec<Rect>,
    pub pointer: Option<Rect>,
}

/// 【浮层避让】【交集面积】计算 a 与 b 的重叠逻辑面积，不相交返回零
pub(crate) fn overlap_area(a: Rect, b: Rect) -> f64 {
    a.intersect(&b).map_or(0.0, |rect| {
        f64::from(rect.width()) * f64::from(rect.height())
    })
}

/// 【浮层避让】【边界收纳】按 bounds 与 margin 夹紧 rect 左上角，保留宽高
pub(crate) fn clamp_rect(rect: Rect, bounds: Rect, margin: f32) -> Rect {
    let min_x = bounds.left() + margin;
    let max_x = (bounds.right() - margin - rect.width()).max(min_x);
    let min_y = bounds.top() + margin;
    let max_y = (bounds.bottom() - margin - rect.height()).max(min_y);
    Rect::from_xywh(
        rect.left().clamp(min_x, max_x),
        rect.top().clamp(min_y, max_y),
        rect.width(),
        rect.height(),
    )
    .unwrap_or(rect)
}

/// 【浮层避让】【标注采集】按 state 与 monitor 返回所有可见标注本地矩形及当前活动标注范围
pub(crate) fn annotation_rects(state: &EditorState, monitor: usize) -> (Vec<Rect>, Option<Rect>) {
    let Some(bounds) = state.placements.get(monitor).and_then(|p| p.rect()) else {
        return (Vec::new(), None);
    };
    let mut rects = Vec::new();
    let map_rect = |global: Rect, pad: f32| {
        let local = state.canvas_local_rect(global, monitor)?;
        let padded = if pad > 0.0 {
            local.outset(pad, pad).unwrap_or(local)
        } else {
            local
        };
        padded.intersect(&bounds)
    };
    let active_idx = active_annotation_idx(state);
    let mut active_rect = None;

    // 1. 【浮层避让】【已提交标注】采集全部可见标注边界，同时标记当前选中的单标注
    for (index, annotation) in state.annotations.iter().enumerate() {
        if let Some(local) = map_rect(annotation.damage_bbox(false), 4.0) {
            rects.push(local);
            if Some(index) == active_idx {
                active_rect = map_rect(annotation.damage_bbox(false), 6.0);
            }
        }
    }

    // 2. 【浮层避让】【群组与活动编辑】多选外框、待提交草稿与文字编辑会话具有最高避让优先级
    if state.selected_annotation_ids().len() > 1
        && let Some(group) = state
            .collection_bounds()
            .and_then(|rect| map_rect(rect, 6.0))
    {
        active_rect = Some(group);
    }
    if let Some(pending) = state.pending.as_ref()
        && let Some(local) = map_rect(pending.damage_bbox(false), 6.0)
    {
        rects.push(local);
        active_rect = Some(local);
    }
    if let Some(session) = state.text_session.as_ref()
        && let Some(local) = map_rect(session.presented().bbox, 8.0)
    {
        rects.push(local);
        active_rect = Some(local);
    }

    (rects, active_rect)
}

/// 【浮层避让】【场景采集】按 state、monitor 与 options 汇总选区、标注、可见界面与指针障碍
pub(crate) fn collect(
    state: &EditorState,
    monitor: usize,
    options: CollectOptions,
) -> SceneObstacles {
    let bounds = state
        .placements
        .get(monitor)
        .and_then(|p| p.rect())
        .unwrap_or_else(|| Rect::from_xywh(0.0, 0.0, 1.0, 1.0).unwrap());
    let selection = state
        .selection
        .zone
        .and_then(|zone| state.canvas_local_rect(zone, monitor))
        .and_then(|rect| rect.intersect(&bounds));
    let (annotations, active_annotation) = annotation_rects(state, monitor);

    let mut ui_panels = Vec::new();
    let mut push_if = |owner: usize, rect: Option<Rect>| {
        if owner == monitor
            && let Some(rect) = rect
        {
            ui_panels.push(rect);
        }
    };
    if !options.exclude_toolbar {
        push_if(state.toolbar.monitor_idx, state.toolbar.rect());
    }
    if !options.exclude_action_toolbar {
        push_if(
            state.action_toolbar.monitor_idx,
            state.action_toolbar.rect(),
        );
    }
    if !options.exclude_settings {
        push_if(
            state.settings_panel.monitor_idx,
            state.settings_panel.rect(),
        );
    }
    if !options.exclude_selection_size
        && let Some(panel) = state.selection_size.panel.as_ref()
    {
        push_if(panel.monitor, panel.rect);
    }
    if !options.exclude_popovers {
        push_if(state.color_popover.monitor_idx, state.color_popover.rect());
        push_if(state.font_panel.monitor_idx, state.font_panel.rect());
        push_if(
            state.external_panel.monitor_idx,
            state.external_panel.rect(),
        );
        push_if(state.model_popover.monitor_idx, state.model_popover.rect());
        push_if(
            state.marker_popover.monitor_idx,
            state.marker_popover.rect(),
        );
        push_if(state.ruler_popover.monitor_idx, state.ruler_popover.rect());
        push_if(
            state.number_popover.monitor_idx,
            state.number_popover.rect(),
        );
        push_if(state.arrow_popover.monitor_idx, state.arrow_popover.rect());
        push_if(state.line_popover.monitor_idx, state.line_popover.rect());
        push_if(
            state.filter_popover.monitor_idx,
            state.filter_popover.rect(),
        );
        if let Some((owner, rect)) = state.color_inspector.panel {
            push_if(owner, Some(rect));
        }
    }
    if !options.exclude_translation {
        if let Some(bar) = state.selection_translation.bar.as_ref() {
            push_if(bar.monitor, Some(bar.rect));
        }
        if let Some(pill) = state.selection_translation.status_pill.as_ref() {
            push_if(pill.monitor, Some(pill.rect));
        }
    }

    let pointer = if options.include_pointer && state.input.pointer.monitor_idx == monitor {
        let radius = options.pointer_radius.max(10.0);
        Rect::from_xywh(
            state.input.pointer.local.0 as f32 - radius,
            state.input.pointer.local.1 as f32 - radius,
            radius * 2.0,
            radius * 2.0,
        )
    } else {
        None
    };

    SceneObstacles {
        selection,
        annotations,
        active_annotation,
        ui_panels,
        pointer,
    }
}

/// 【浮层避让】【候选评分】按 scene 与 weights 计算 candidate 的加权遮挡代价，零表示完全无冲突
pub(crate) fn score(candidate: Rect, scene: &SceneObstacles, weights: Weights) -> f64 {
    let mut total = 0.0;
    if let Some(active) = scene.active_annotation {
        total += overlap_area(candidate, active) * weights.active_annotation;
    }
    for panel in &scene.ui_panels {
        let padded = panel.outset(4.0, 4.0).unwrap_or(*panel);
        total += overlap_area(candidate, padded) * weights.ui_panels;
    }
    if let Some(pointer) = scene.pointer {
        total += overlap_area(candidate, pointer) * weights.pointer;
    }
    for annotation in &scene.annotations {
        total += overlap_area(candidate, *annotation) * weights.annotations;
    }
    if let Some(selection) = scene.selection {
        total += overlap_area(candidate, selection) * weights.selection;
    }
    total
}

/// 【浮层避让】【最优选择】从 candidates 中返回第一个零冲突位置或加权遮挡最小的候选，空列表返回空值
pub(crate) fn best_candidate(
    candidates: impl IntoIterator<Item = Rect>,
    scene: &SceneObstacles,
    weights: Weights,
) -> Option<Rect> {
    let mut best = None;
    let mut minimum = f64::INFINITY;
    for candidate in candidates {
        let cost = score(candidate, scene, weights);
        if cost == 0.0 {
            return Some(candidate);
        }
        if cost < minimum {
            minimum = cost;
            best = Some(candidate);
        }
    }
    best
}

/// 【浮层避让】【四侧锚定】围绕 anchor 按 prefer_away_from 方向生成下/上/右/左四侧不越界候选矩形
pub(crate) fn anchored_sides(
    anchor: Rect,
    align_x: f32,
    size: (f32, f32),
    gap: f32,
    bounds: Rect,
    margin: f32,
    prefer_away_from: Option<Rect>,
    prefer_vertical: bool,
) -> Vec<Rect> {
    let make = |x: f32, y: f32| {
        Rect::from_xywh(x, y, size.0.max(1.0), size.1.max(1.0))
            .map(|rect| clamp_rect(rect, bounds, margin))
    };
    let anchor_cx = anchor.left() + anchor.width() * 0.5;
    let anchor_cy = anchor.top() + anchor.height() * 0.5;

    // 1. 【浮层避让】【方向排序】优先朝远离选区中心的一侧展开，减少弹层进入标注区域
    let prefer_above = prefer_away_from.is_some_and(|sel| {
        anchor_cy < sel.top() + sel.height() * 0.5 && anchor.bottom() <= sel.top() + 12.0
    });
    let prefer_left = prefer_away_from.is_some_and(|sel| {
        anchor_cx < sel.left() + sel.width() * 0.5 && anchor.right() <= sel.left() + 12.0
    });

    let below_y = anchor.bottom() + gap;
    let above_y = anchor.top() - gap - size.1;
    let right_x = anchor.right() + gap;
    let left_x = anchor.left() - gap - size.0;

    let mut vertical = Vec::new();
    let ys = if prefer_above {
        [above_y, below_y]
    } else {
        [below_y, above_y]
    };
    for y in ys {
        for x in [
            align_x,
            anchor.left(),
            anchor.right() - size.0,
            anchor_cx - size.0 * 0.5,
        ] {
            if let Some(rect) = make(x, y) {
                vertical.push(rect);
            }
        }
    }

    let mut horizontal = Vec::new();
    let xs = if prefer_left {
        [left_x, right_x]
    } else {
        [right_x, left_x]
    };
    for x in xs {
        for y in [
            anchor.top(),
            anchor.bottom() - size.1,
            anchor_cy - size.1 * 0.5,
        ] {
            if let Some(rect) = make(x, y) {
                horizontal.push(rect);
            }
        }
    }

    let mut result = if prefer_vertical {
        vertical.extend(horizontal);
        vertical
    } else {
        horizontal.extend(vertical);
        horizontal
    };
    result.dedup();
    // 2. 【浮层避让】【锚点隔离】优先保留不与锚点面板自身重叠的候选，避免越界夹紧后与工具栏叠压
    let clear: Vec<Rect> = result
        .iter()
        .copied()
        .filter(|rect| rect.intersect(&anchor).is_none())
        .collect();
    if clear.is_empty() { result } else { clear }
}

#[cfg(test)]
#[path = "avoidance_tests.rs"]
mod tests;
