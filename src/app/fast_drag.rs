//! 【快速拖动】【多矩形损坏】拖动选区或工具栏时把局部损坏拆成互不重叠的矩形清单，避免整块选区/屏幕重绘

use super::frame_render::Frame;
use super::*;

/// 【快速拖动】【开关】MARK_SHOT_FAST_DRAG=0 可关闭多矩形拖动快路径，便于平板上做前后对照
fn fast_drag_enabled() -> bool {
    static ENABLED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        std::env::var_os("MARK_SHOT_FAST_DRAG").is_none_or(|value| value != "0")
    });
    *ENABLED
}

/// 【快速拖动】【资格判断】按 editor_state 返回是否仅剩选区、放大镜与固定面板需要重绘，满足时走多矩形损坏快路径
fn fast_path_eligible(editor_state: &EditorState) -> bool {
    use crate::ui::panel::UiPanel;
    if !fast_drag_enabled() {
        return false;
    }
    let ui = editor_state;
    let region = &ui.region_rendering;
    if !region.native_scene || region.baked_background || !ui.canvas_transform().is_identity() {
        return false;
    }
    if ui.multi_capture.is_some()
        || ui.file_canvas.is_some()
        || ui.image_window.enabled
        || ui.windowless
    {
        return false;
    }
    if ui.selection.zone.is_none() || ui.fullscreen_scope {
        return false;
    }
    let dragging_selection = ui.input.mouse_down && ui.tool_active;
    let dragging_toolbar = ui.toolbar_drag.is_some();
    if !(dragging_selection || dragging_toolbar) {
        return false;
    }
    if ui.annotations_dirty
        || !ui.annotations.is_empty()
        || ui.pending.is_some()
        || ui.prev_pending.is_some()
        || ui.pending_pen_baked != 0
        || ui.text_session.is_some()
        || ui.ann_drag.is_some()
    {
        return false;
    }
    if !ui.selected_annotation_ids().is_empty()
        || ui.collection.marquee.is_some()
        || ui.collection.drag.is_some()
        || ui.annotation_selection.frame.is_some()
        || ui.annotation_selection.cache.is_some()
    {
        return false;
    }
    if ui.ocr.view.is_active()
        || ui.ocr.scan_started.is_some()
        || ui.selected_tool == Tool::Ocr
        || !ui.laser.is_empty()
        || ui.laser.is_animating()
    {
        return false;
    }
    if !ui.ruler.labels.is_empty()
        || ui.ruler.hover.is_some()
        || ui.region_detection.hovered.is_some()
    {
        return false;
    }
    if ui.capture_start.visible || ui.capture_start.pressed.is_some() {
        return false;
    }
    if ui.selection_size.interacting()
        || ui.selection_size.popup.is_some()
        || ui.selection_translation.busy()
        || ui.selection_translation.popup.is_some()
        || ui.selection_translation.session.is_some()
        || ui.selection_translation.draft.is_some()
        || ui.selection_translation.bar.is_some()
        || ui.selection_translation.status_pill.is_some()
        || ui.selection_translation.recognizing
        || ui.line_session.selected_point.is_some()
    {
        return false;
    }
    if ui.text_context_menu.is_some()
        || !ui.toasts.items.is_empty()
        || ui.toolbar_tooltip.view.is_some()
        || ui.toolbar_menu.menu.is_some()
        || ui.recording_tool.menu.is_some()
        || ui.upload.busy()
        || ui.color_inspector.panel.is_some()
        || ui.external_action_requested.is_some()
    {
        return false;
    }
    if ui.font_panel.open
        || ui.color_popover.open
        || ui.model_popover.open
        || ui.marker_popover.open
        || ui.ruler_popover.open
        || ui.number_popover.open
        || ui.arrow_popover.open
        || ui.line_popover.open
        || ui.filter_popover.open
        || ui.external_panel.is_visible()
    {
        return false;
    }
    true
}

/// 【快速拖动】【整数矩形差】按 a、b 返回覆盖 a 减 b 的物理像素矩形列表
fn physical_difference(a: DamageRect, b: DamageRect) -> Vec<DamageRect> {
    let (ax, ay, aw, ah) = a;
    let (bx, by, bw, bh) = b;
    let (ar, ab) = (ax.saturating_add(aw), ay.saturating_add(ah));
    let (br, bb) = (bx.saturating_add(bw), by.saturating_add(bh));
    let (il, it) = (ax.max(bx), ay.max(by));
    let (ir, ib) = (ar.min(br), ab.min(bb));
    if il >= ir || it >= ib {
        return vec![a];
    }
    let mut out = Vec::with_capacity(4);
    let mut push = |x: u32, y: u32, w: u32, h: u32| {
        if w > 0 && h > 0 {
            out.push((x, y, w, h));
        }
    };
    if it > ay {
        push(ax, ay, aw, it - ay);
    }
    if ib < ab {
        push(ax, ib, aw, ab - ib);
    }
    if il > ax {
        push(ax, it, il - ax, ib - it);
    }
    if ir < ar {
        push(ir, it, ar - ir, ib - it);
    }
    out
}

/// 【快速拖动】【物理互斥】把 rect 扣除已登记矩形的结果加入列表，避免重叠区域重复合成
fn push_physical_disjoint(list: &mut Vec<DamageRect>, rect: DamageRect) {
    let mut pending = vec![rect];
    for existing in list.iter() {
        if pending.is_empty() {
            return;
        }
        let mut next = Vec::new();
        for piece in pending {
            next.extend(physical_difference(piece, *existing));
        }
        pending = next;
    }
    list.extend(pending);
}

/// 【快速拖动】【包围盒】按物理矩形清单返回并集包围盒
fn damage_union(rects: &[DamageRect]) -> Option<DamageRect> {
    let mut iter = rects.iter().copied();
    let (x, y, w, h) = iter.next()?;
    let (mut left, mut top) = (x, y);
    let (mut right, mut bottom) = (x.saturating_add(w), y.saturating_add(h));
    for (x, y, w, h) in iter {
        left = left.min(x);
        top = top.min(y);
        right = right.max(x.saturating_add(w));
        bottom = bottom.max(y.saturating_add(h));
    }
    Some((left, top, right - left, bottom - top))
}

/// 【快速拖动】【多矩形绘制】仅对选区、放大镜与可见面板做局部重建，返回损坏清单与包围盒；不满足条件返回 None
pub(super) fn render_fast_monitor(
    editor_state: &mut EditorState,
    i: usize,
    frame: &Frame,
    dimmed_for: &mut Option<Rect>,
) -> Option<(Option<DamageRect>, Vec<DamageRect>)> {
    if !fast_path_eligible(editor_state) {
        return None;
    }
    let placement = editor_state.placements[i].clone();
    let scale = placement.scale;
    let offset = placement.offset();
    let screen_size = (placement.size.0 as f32, placement.size.1 as f32);
    let selection_zone = editor_state.selection.zone;
    let local_sel = selection_zone
        .and_then(|sel| editor_state.canvas_transform().rect(sel))
        .and_then(|sel| crate::tools::selection::global_selection_to_local(&sel, &placement));
    let edges = selection_zone
        .map(|sel| crate::tools::selection::selection_edges_for_monitor(&sel, &placement));
    let handles = !editor_state.selection_locked();
    let rects = editor_state.fast_dirty_rects(i);
    if rects.is_empty() {
        return None;
    }
    let is_mag_monitor = editor_state.magnifier_shown()
        && editor_state.selected_tool != Tool::Ocr
        && editor_state
            .magnifier
            .current
            .as_ref()
            .is_some_and(|mag| mag.monitor_idx == i);
    for rect in &rects {
        let rect = *rect;
        renderer::clear_overlay_rect(&mut editor_state.canvas[i], &rect, scale);
        if let Some(local) = local_sel.as_ref() {
            renderer::draw_selection_chrome_rect(
                &mut editor_state.canvas[i],
                scale,
                rect,
                local,
                edges.as_ref(),
                0.0,
                handles,
            );
        }
        let mut painter = renderer::Painter::new(&mut editor_state.canvas[i])
            .with_scale(scale)
            .with_icons(&editor_state.icons_cache)
            .with_text(
                &mut editor_state.text.font_system,
                &mut editor_state.text.swash_cache,
            );
        {
            let overlay = super::selection_size::panels::overlay(&editor_state.selection_size, i);
            if let Some(overlay) = overlay.as_ref().filter(|overlay| overlay.under_toolbars)
                && overlay.rect.intersect(&rect).is_some()
            {
                crate::ui::selection_size::cache::composite(&mut painter, overlay, Some(rect));
            }
        }
        if is_mag_monitor
            && let Some(mag) = editor_state.magnifier.current.as_ref()
            && mag.monitor_idx == i
        {
            let point = (
                mag.pos.0 + f64::from(offset.0),
                mag.pos.1 + f64::from(offset.1),
            );
            let frozen = renderer::FrozenImage::from_parts(
                None,
                &editor_state.captures,
                &editor_state.placements,
            );
            if let Some((pixels, native)) = frozen.native_source((point.0 as f32, point.1 as f32)) {
                painter.clipped(Some(rect), |painter| {
                    crate::ui::magnifier::draw_at(
                        painter,
                        pixels,
                        native,
                        (mag.pos.0 as f32, mag.pos.1 as f32),
                        screen_size,
                    );
                });
            }
        }
        {
            use crate::ui::panel::UiPanel;
            let toolbar = &mut editor_state.toolbar;
            if toolbar.monitor_idx() == i
                && toolbar.is_visible()
                && toolbar
                    .rect()
                    .is_some_and(|panel| panel.intersect(&rect).is_some())
            {
                painter.clipped_panel(toolbar.rect(), Some(rect), |painter| {
                    crate::ui::toolbar::draw_toolbar(painter, toolbar)
                });
            }
            let action_toolbar = &mut editor_state.action_toolbar;
            if action_toolbar.monitor_idx() == i
                && action_toolbar.is_visible()
                && action_toolbar
                    .rect()
                    .is_some_and(|panel| panel.intersect(&rect).is_some())
            {
                painter.clipped_panel(action_toolbar.rect(), Some(rect), |painter| {
                    crate::ui::toolbar::draw_toolbar(painter, action_toolbar)
                });
            }
            let settings_panel = &mut editor_state.settings_panel;
            if settings_panel.monitor_idx() == i
                && settings_panel.visible
                && settings_panel
                    .rect()
                    .is_some_and(|panel| panel.intersect(&rect).is_some())
            {
                painter.clipped_panel(settings_panel.rect(), Some(rect), |painter| {
                    crate::ui::settings_panel::draw_settings_panel(
                        painter,
                        settings_panel,
                        frame.current_color,
                        frame.outline_color,
                    )
                });
            }
        }
        {
            let overlay = super::selection_size::panels::overlay(&editor_state.selection_size, i);
            if let Some(overlay) = overlay.as_ref().filter(|overlay| !overlay.under_toolbars)
                && overlay.rect.intersect(&rect).is_some()
            {
                crate::ui::selection_size::cache::composite(&mut painter, overlay, Some(rect));
            }
        }
    }
    let (canvas_width, canvas_height) = (
        editor_state.canvas[i].width(),
        editor_state.canvas[i].height(),
    );
    let mut physical: Vec<DamageRect> = Vec::new();
    for rect in &rects {
        let Some(scaled) = renderer::scale_rect(rect, scale) else {
            continue;
        };
        if let Some((x, y, width, height)) =
            renderer::rect_bounds(&scaled, canvas_width, canvas_height)
        {
            push_physical_disjoint(&mut physical, (x, y, width, height));
        }
    }
    *dimmed_for = selection_zone;
    let key = crate::editor::canvas_navigation::state::FrameKey {
        baked_background: false,
        dim: crate::theme::color::selection_dim(),
        view: editor_state.canvas_transform(),
        selection: local_sel,
        offset,
        scale,
        radius: 0.0,
        size: placement.size,
    };
    editor_state
        .navigation
        .frames
        .resize(editor_state.placements.len(), None);
    editor_state.navigation.frames[i] = Some(key);
    let union = damage_union(&physical);
    Some((union, physical))
}
