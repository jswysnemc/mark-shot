use crate::editor::{DamageZone, EditorState};
use crate::tools::selection::global_selection_to_local;
use crate::types::Placement;
use crate::types::annotations::Annotation;
use crate::ui::magnifier::MagnifierState;
use crate::utils::get_overlapping_monitors;

use tiny_skia::Rect;

impl EditorState {
    /// 【标注选框】【窗口损坏】按annotation与selected返回专用正文或类矩形选框范围，未选普通标注返回空值
    pub(super) fn annotation_window_damage(
        &self,
        annotation: &Annotation,
        selected: bool,
    ) -> Option<Rect> {
        self.ruler_window_damage(annotation, selected).or_else(|| {
            if selected {
                crate::features::annotation_selection::frame::editing_bounds(
                    annotation,
                    self.hit_window_units(),
                )
            } else {
                None
            }
        })
    }

    pub fn monitor_dirty_rect(&self, monitor_idx: usize) -> Option<Rect> {
        let placement = &self.placements[monitor_idx];
        let mut dirty: Option<Rect> = None;

        dirty = union_rect(dirty, self.calc_selection_dirty(placement));
        dirty = union_rect(dirty, self.calc_magnifier_dirty(monitor_idx, placement));
        dirty = union_rect(dirty, self.calc_damage_zones_dirty(monitor_idx, placement));

        dirty
    }

    fn calc_selection_dirty(&self, placement: &Placement) -> Option<Rect> {
        if self.selection.zone == self.selection.prev_zone {
            return None;
        }
        let mut dirty = None;
        let border_width = crate::config::get().selection.border_width;
        let selection_pad = (border_width * 2.0 + 4.0).max(8.0);

        let local_sel = self
            .selection
            .zone
            .as_ref()
            .and_then(|sel| self.canvas_transform().rect(*sel))
            .and_then(|sel| global_selection_to_local(&sel, placement));

        let prev_local = self
            .selection
            .prev_zone
            .as_ref()
            .and_then(|sel| self.canvas_transform().rect(*sel))
            .and_then(|sel| global_selection_to_local(&sel, placement));

        if let Some(r) = local_sel
            .as_ref()
            .and_then(|sel| expand_rect(sel, selection_pad))
        {
            dirty = union_rect(dirty, Some(r));
        }
        if let Some(r) = prev_local
            .as_ref()
            .and_then(|sel| expand_rect(sel, selection_pad))
        {
            dirty = union_rect(dirty, Some(r));
        }
        dirty
    }

    fn calc_magnifier_dirty(&self, monitor_idx: usize, placement: &Placement) -> Option<Rect> {
        let mut dirty = None;
        if !self.magnifier_shown() {
            return dirty;
        }
        let (mw, mh) = (placement.size.0 as f32, placement.size.1 as f32);
        if mw > 0.0 && mh > 0.0 {
            let mag_pad = crate::config::get().magnifier.outline_width / 2.0 + 1.0;

            let mut add_mag_dirty = |mag_state: &Option<MagnifierState>| {
                if let Some(mag) = mag_state.as_ref().filter(|m| m.monitor_idx == monitor_idx) {
                    let rect = crate::ui::magnifier::magnifier_rect(
                        (mag.pos.0 as f32, mag.pos.1 as f32),
                        mw,
                        mh,
                    );
                    if let Some(r) = expand_rect(&rect, mag_pad) {
                        dirty = union_rect(dirty, Some(r));
                    }
                }
            };

            add_mag_dirty(&self.magnifier.current);
            add_mag_dirty(&self.magnifier.prev);
        }
        dirty
    }

    fn calc_damage_zones_dirty(&self, monitor_idx: usize, placement: &Placement) -> Option<Rect> {
        let mut dirty = None;
        let offset = placement.offset();
        let (mw, mh) = (placement.size.0 as f32, placement.size.1 as f32);

        let global_to_local_padded =
            |global_bbox: &Rect, offset: (f32, f32), pad: f32, mw: f32, mh: f32| -> Option<Rect> {
                let view = self.canvas_transform();
                let global_bbox = view.rect(*global_bbox)?;
                let pad =
                    (pad * view.scale as f32).max(if view.is_identity() { 4.0 } else { 32.0 });
                let l = global_bbox.left() - offset.0 - pad;
                let t = global_bbox.top() - offset.1 - pad;
                let r = global_bbox.right() - offset.0 + pad;
                let b = global_bbox.bottom() - offset.1 + pad;

                let ix1 = l.max(0.0);
                let iy1 = t.max(0.0);
                let ix2 = r.min(mw);
                let iy2 = b.min(mh);

                if ix2 <= ix1 || iy2 <= iy1 {
                    return None;
                }

                Rect::from_ltrb(ix1, iy1, ix2, iy2)
            };

        let is_pen_drawing = matches!(
            self.selected_tool,
            crate::tools::Tool::Pen | crate::tools::Tool::Highlighter
        ) && self.ann_drag.is_none();

        if !is_pen_drawing {
            if let Some(ann) = &self.pending {
                let area = self.annotation_window_damage(ann, self.ann_drag.is_some());
                let pad = if area.is_some() {
                    0.0
                } else {
                    ann.visual_pad()
                };
                dirty = union_rect(
                    dirty,
                    global_to_local_padded(&area.unwrap_or(ann.bbox), offset, pad, mw, mh),
                );
            }
            if let Some(ann) = &self.prev_pending {
                let area = self.annotation_window_damage(ann, self.ann_drag.is_some());
                let pad = if area.is_some() {
                    0.0
                } else {
                    ann.visual_pad()
                };
                dirty = union_rect(
                    dirty,
                    global_to_local_padded(&area.unwrap_or(ann.bbox), offset, pad, mw, mh),
                );
            }
        }
        if self.text_session.is_none()
            && let Some(ann_idx) = self.selected_annotation_index()
            && let Some(ann) = self.annotations.get(ann_idx)
        {
            let area = self.annotation_window_damage(ann, true);
            let pad = if area.is_some() {
                0.0
            } else {
                crate::renderer::selection_chrome_pad().max(ann.visual_pad())
            };
            dirty = union_rect(
                dirty,
                global_to_local_padded(&area.unwrap_or(ann.bbox), offset, pad, mw, mh),
            );
        }

        for zone in &self.damage_rects {
            match zone {
                DamageZone::Global(rect) => {
                    dirty = union_rect(dirty, global_to_local_padded(rect, offset, 4.0, mw, mh));
                }
                DamageZone::Local {
                    monitor_idx: idx,
                    rect,
                } if *idx == monitor_idx => {
                    let local_clamped = Rect::from_ltrb(
                        (rect.left() - 4.0).max(0.0),
                        (rect.top() - 4.0).max(0.0),
                        (rect.right() + 4.0).min(mw),
                        (rect.bottom() + 4.0).min(mh),
                    );
                    dirty = union_rect(dirty, local_clamped);
                }
                DamageZone::Local { .. } => {}
            }
        }

        dirty
    }

    pub fn monitor_layer_dirty_rect(&self, monitor_idx: usize) -> Option<Rect> {
        let placement = &self.placements[monitor_idx];
        let offset = placement.offset();
        let (mw, mh) = (placement.size.0 as f32, placement.size.1 as f32);
        let mut dirty: Option<Rect> = None;

        for rect in &self.layer_damage_rects {
            let l = rect.left() - offset.0;
            let t = rect.top() - offset.1;
            let r = rect.right() - offset.0;
            let b = rect.bottom() - offset.1;

            let ix1 = l.max(0.0);
            let iy1 = t.max(0.0);
            let ix2 = r.min(mw);
            let iy2 = b.min(mh);

            if ix2 > ix1
                && iy2 > iy1
                && let Some(local_r) = Rect::from_ltrb(ix1, iy1, ix2, iy2)
            {
                dirty = union_rect(dirty, Some(local_r));
            }
        }

        dirty
    }

    pub fn record_history_damage(
        damage_rects: &mut Vec<DamageZone>,
        layer_damage_rects: &mut Vec<Rect>,
        state_a: &[Annotation],
        state_b: &[Annotation],
    ) {
        for ann_a in state_a {
            if let Some(ann_b) = state_b.iter().find(|b| b.id == ann_a.id) {
                if ann_a != ann_b {
                    damage_annotation(damage_rects, layer_damage_rects, ann_a);
                    damage_annotation(damage_rects, layer_damage_rects, ann_b);
                }
            } else {
                damage_annotation(damage_rects, layer_damage_rects, ann_a);
            }
        }

        for ann_b in state_b {
            if !state_a.iter().any(|a| a.id == ann_b.id) {
                damage_annotation(damage_rects, layer_damage_rects, ann_b);
            }
        }
    }

    pub fn damage_local(&mut self, monitor_idx: usize, rect: Rect) {
        self.damage_rects
            .push(DamageZone::Local { monitor_idx, rect });
    }
}

pub fn expand_rect(rect: &Rect, pad: f32) -> Option<Rect> {
    Rect::from_ltrb(
        rect.left() - pad,
        rect.top() - pad,
        rect.right() + pad,
        rect.bottom() + pad,
    )
}

/// 【截图选框】【矩形差】按 a、b 返回覆盖 a 减 b 的至多四个互不重叠矩形，空差返回空列表
pub(crate) fn rect_difference(a: Rect, b: Rect) -> Vec<Rect> {
    let Some(ix) = a.intersect(&b) else {
        return vec![a];
    };
    let mut out = Vec::with_capacity(4);
    let mut push = |left: f32, top: f32, right: f32, bottom: f32| {
        if let Some(rect) = Rect::from_ltrb(left, top, right, bottom)
            && rect.width() > 0.0
            && rect.height() > 0.0
        {
            out.push(rect);
        }
    };
    if ix.top() > a.top() {
        push(a.left(), a.top(), a.right(), ix.top());
    }
    if ix.bottom() < a.bottom() {
        push(a.left(), ix.bottom(), a.right(), a.bottom());
    }
    if ix.left() > a.left() {
        push(a.left(), ix.top(), ix.left(), ix.bottom());
    }
    if ix.right() < a.right() {
        push(ix.right(), ix.top(), a.right(), ix.bottom());
    }
    out
}

/// 【截图选框】【边缘窄带】合并新旧选区四边范围，按外侧边框余量与内侧把手半宽生成四条窄带，覆盖描边与八点把手
fn push_selection_chrome_pair(out: &mut Vec<Rect>, a: Rect, b: Rect, outside: f32, inside: f32) {
    let left = a.left().min(b.left());
    let left_max = a.left().max(b.left());
    let right = a.right().max(b.right());
    let right_min = a.right().min(b.right());
    let top = a.top().min(b.top());
    let top_max = a.top().max(b.top());
    let bottom = a.bottom().max(b.bottom());
    let bottom_min = a.bottom().min(b.bottom());
    for rect in [
        Rect::from_ltrb(
            left - outside,
            top - outside,
            right + outside,
            top_max + inside,
        ),
        Rect::from_ltrb(
            left - outside,
            bottom_min - inside,
            right + outside,
            bottom + outside,
        ),
        Rect::from_ltrb(
            left - outside,
            top - outside,
            left_max + inside,
            bottom + outside,
        ),
        Rect::from_ltrb(
            right_min - inside,
            top - outside,
            right + outside,
            bottom + outside,
        ),
    ] {
        if let Some(rect) = rect
            && rect.width() > 0.0
            && rect.height() > 0.0
        {
            out.push(rect);
        }
    }
}

impl EditorState {
    /// 【截图选框】【选择变化】按 monitor 返回新旧选区对称差条带及边框/把手窄带，无变化返回空列表
    pub(crate) fn selection_change_rects(&self, monitor_idx: usize) -> Vec<Rect> {
        let placement = &self.placements[monitor_idx];
        let view = self.canvas_transform();
        let local = |zone: Option<Rect>| {
            zone.and_then(|sel| view.rect(sel))
                .and_then(|sel| crate::tools::selection::global_selection_to_local(&sel, placement))
        };
        let prev = local(self.selection.prev_zone);
        let cur = local(self.selection.zone);
        if prev == cur {
            return Vec::new();
        }
        let border_width = crate::config::get().selection.border_width.max(1.0);
        let outside = (border_width + 2.0).max(4.5);
        let inside = 4.5;
        let dim_pad = 2.0;
        let mut out = Vec::new();
        match (prev, cur) {
            (Some(a), Some(b)) => {
                // 1. 【选区变化】【遮罩差集】只重合成对称差条带，避免大选区移动时整块遮罩重排
                for rect in rect_difference(a, b)
                    .into_iter()
                    .chain(rect_difference(b, a))
                {
                    if let Some(rect) = expand_rect(&rect, dim_pad) {
                        out.push(rect);
                    }
                }
                // 2. 【选区变化】【描边把手】合并新旧四边窄带，重叠部分只保留一次
                push_selection_chrome_pair(&mut out, a, b, outside, inside);
            }
            (Some(rect), None) | (None, Some(rect)) => {
                if let Some(rect) = Rect::from_ltrb(
                    rect.left() - outside,
                    rect.top() - outside,
                    rect.right() + outside,
                    rect.bottom() + outside,
                ) {
                    out.push(rect);
                }
            }
            (None, None) => {}
        }
        out
    }

    /// 【截图选框】【快速损坏清单】按 monitor 汇总选区变化、放大镜与损坏区域，返回互不重叠的本地逻辑矩形
    pub(crate) fn fast_dirty_rects(&self, monitor_idx: usize) -> Vec<Rect> {
        let placement = &self.placements[monitor_idx];
        let offset = placement.offset();
        let Some(bounds) = placement.rect() else {
            return Vec::new();
        };
        let (mw, mh) = (bounds.width(), bounds.height());
        let clamp = |rect: Rect| -> Option<Rect> {
            let left = rect.left().max(0.0);
            let top = rect.top().max(0.0);
            let right = rect.right().min(mw);
            let bottom = rect.bottom().min(mh);
            (right > left && bottom > top)
                .then(|| Rect::from_ltrb(left, top, right, bottom))
                .flatten()
        };
        let mut raw = self.selection_change_rects(monitor_idx);
        if self.magnifier_shown() {
            let mag_pad = crate::config::get().magnifier.outline_width / 2.0 + 1.0;
            for mag in [
                self.magnifier.current.as_ref(),
                self.magnifier.prev.as_ref(),
            ]
            .into_iter()
            .flatten()
            {
                if mag.monitor_idx != monitor_idx {
                    continue;
                }
                let rect = crate::ui::magnifier::magnifier_rect(
                    (mag.pos.0 as f32, mag.pos.1 as f32),
                    mw,
                    mh,
                );
                if let Some(rect) = expand_rect(&rect, mag_pad) {
                    raw.push(rect);
                }
            }
        }
        let view = self.canvas_transform();
        let zone_pad = (4.0 * view.scale as f32).max(4.0);
        for zone in &self.damage_rects {
            match zone {
                DamageZone::Global(rect) => {
                    if let Some(global) = view.rect(*rect)
                        && let Some(local) = Rect::from_ltrb(
                            global.left() - offset.0 - zone_pad,
                            global.top() - offset.1 - zone_pad,
                            global.right() - offset.0 + zone_pad,
                            global.bottom() - offset.1 + zone_pad,
                        )
                    {
                        raw.push(local);
                    }
                }
                DamageZone::Local {
                    monitor_idx: idx,
                    rect,
                } if *idx == monitor_idx => {
                    if let Some(local) = Rect::from_ltrb(
                        rect.left() - 4.0,
                        rect.top() - 4.0,
                        rect.right() + 4.0,
                        rect.bottom() + 4.0,
                    ) {
                        raw.push(local);
                    }
                }
                DamageZone::Local { .. } => {}
            }
        }
        let mut out: Vec<Rect> = Vec::new();
        for rect in raw.into_iter().filter_map(clamp) {
            let contains = |outer: &Rect, inner: &Rect| {
                outer.left() <= inner.left()
                    && outer.top() <= inner.top()
                    && outer.right() >= inner.right()
                    && outer.bottom() >= inner.bottom()
            };
            if out.iter().any(|existing| contains(existing, &rect)) {
                continue;
            }
            out.retain(|existing| !contains(&rect, existing));
            out.push(rect);
            if out.len() > 48 {
                return Vec::new();
            }
        }
        out
    }
}

fn union_rect(a: Option<Rect>, b: Option<Rect>) -> Option<Rect> {
    match (a, b) {
        (None, None) => None,
        (Some(r), None) | (None, Some(r)) => Some(r),
        (Some(r1), Some(r2)) => Rect::from_ltrb(
            r1.left().min(r2.left()),
            r1.top().min(r2.top()),
            r1.right().max(r2.right()),
            r1.bottom().max(r2.bottom()),
        ),
    }
}

/// marks an annotation dirty on both the main canvas and cached layer.
/// takes separate vector references to work while the annotation is borrowed.
pub fn damage_annotation(
    damage_rects: &mut Vec<DamageZone>,
    layer_damage_rects: &mut Vec<Rect>,
    ann: &Annotation,
) {
    damage_rects.push(DamageZone::Global(ann.damage_bbox(true)));
    layer_damage_rects.push(ann.damage_bbox(false));
}

pub fn mark_dirty(mask: &mut u32, idx: usize) {
    *mask |= 1 << idx;
}

pub fn mark_all_dirty(mask: &mut u32, monitors: usize) {
    for idx in 0..monitors {
        mark_dirty(mask, idx);
    }
}

pub fn is_dirty(mask: u32, idx: usize) -> bool {
    (mask & (1 << idx)) != 0
}

pub fn apply_damage_rects(editor_state: &mut EditorState, dirty_mask: &mut u32) {
    let is_pen_drawing = matches!(
        editor_state.selected_tool,
        crate::tools::Tool::Pen | crate::tools::Tool::Highlighter
    ) && editor_state.ann_drag.is_none();

    if !is_pen_drawing {
        if let Some(ann) = &editor_state.pending {
            *dirty_mask |= editor_state
                .canvas_transform()
                .rect(ann.bbox)
                .map_or(0, |rect| {
                    get_overlapping_monitors(&rect, &editor_state.placements)
                });
        }
        if let Some(ann) = &editor_state.prev_pending {
            *dirty_mask |= editor_state
                .canvas_transform()
                .rect(ann.bbox)
                .map_or(0, |rect| {
                    get_overlapping_monitors(&rect, &editor_state.placements)
                });
        }
    }
    for rect in &editor_state.layer_damage_rects {
        *dirty_mask |= editor_state
            .canvas_transform()
            .rect(*rect)
            .map_or(0, |rect| {
                get_overlapping_monitors(&rect, &editor_state.placements)
            });
    }
    for zone in &editor_state.damage_rects {
        match zone {
            DamageZone::Global(rect) => {
                *dirty_mask |= editor_state
                    .canvas_transform()
                    .rect(*rect)
                    .map_or(0, |rect| {
                        get_overlapping_monitors(&rect, &editor_state.placements)
                    });
            }
            DamageZone::Local { monitor_idx, .. } => {
                mark_dirty(dirty_mask, *monitor_idx);
            }
        }
    }
}

#[cfg(test)]
mod rect_list_tests {
    use super::*;

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> Rect {
        Rect::from_ltrb(left, top, right, bottom).unwrap()
    }

    fn area(rect: Rect) -> f32 {
        rect.width() * rect.height()
    }

    fn overlaps(a: Rect, b: Rect) -> bool {
        a.intersect(&b)
            .is_some_and(|overlap| overlap.width() > 0.0 && overlap.height() > 0.0)
    }

    /// 【快速拖动测试】【矩形差】任意重叠或分离的矩形差都保持面积守恒且不覆盖被减区域
    #[test]
    fn rect_difference_is_exact_for_overlapping_and_disjoint_rectangles() {
        let cases = [
            (rect(0.0, 0.0, 100.0, 80.0), rect(20.0, 10.0, 60.0, 50.0)),
            (rect(10.0, 10.0, 90.0, 70.0), rect(0.0, 0.0, 100.0, 80.0)),
            (rect(0.0, 0.0, 50.0, 50.0), rect(60.0, 60.0, 90.0, 90.0)),
            (rect(5.0, 7.0, 95.0, 83.0), rect(5.0, 7.0, 95.0, 40.0)),
        ];
        for (a, b) in cases {
            let pieces = rect_difference(a, b);
            let expected = area(a) - a.intersect(&b).map_or(0.0, area);
            let total: f32 = pieces.iter().map(|piece| area(*piece)).sum();
            assert!((total - expected).abs() < 0.01, "{a:?} - {b:?}");
            for piece in &pieces {
                assert!(piece.left() >= a.left() && piece.right() <= a.right());
                assert!(piece.top() >= a.top() && piece.bottom() <= a.bottom());
                assert!(!overlaps(*piece, b));
            }
            for (i, first) in pieces.iter().enumerate() {
                for second in &pieces[i + 1..] {
                    assert!(!overlaps(*first, *second));
                }
            }
        }
    }

    /// 【快速拖动测试】【选区条带】移动大选区几个像素只产生少量窄条带，面积远小于旧新选区并集
    #[test]
    fn selection_move_damage_is_perimeter_strips_not_the_whole_box() {
        let mut state = crate::app::region_rendering_test_support::editor(1.0, true);
        state.selection.prev_zone = Some(rect(100.0, 70.0, 400.0, 300.0));
        state.selection.zone = Some(rect(104.0, 73.0, 404.0, 303.0));
        let rects = state.fast_dirty_rects(0);
        let total: f32 = rects.iter().map(|piece| area(*piece)).sum();
        let union_area = area(rect(100.0, 70.0, 404.0, 303.0));
        assert!(!rects.is_empty());
        assert!(rects.len() <= 12, "move damage rect count={}", rects.len());
        assert!(
            total < union_area * 0.4,
            "move damage area={total} union={union_area}"
        );
        for piece in &rects {
            assert!(piece.left() >= 0.0 && piece.top() >= 0.0);
        }
    }
}
