use crate::editor::EditorState;
use crate::interaction::ScrollAccumulator;
use crate::theme::size;
use crate::types::SpecialKey;
use crate::ui::color_popover::ColorTarget;
use crate::ui::panel::{HoverablePanel, PanelItem, UiPanel};
use crate::ui::text_field::CursorInit;
use crate::ui::text_field::{TextFieldGroup, is_stepper_char};
use tiny_skia::{Pixmap, Rect};

use std::collections::HashMap;

use super::widgets::*;

pub struct SettingsPanel {
    pub cells: Vec<Rect>,
    pub widgets: &'static [SettingsWidget],
    pub active_source: Option<SettingsSource>,
    pub position: (f32, f32),
    pub render_pos: (f32, f32),
    pub size: (f32, f32),
    pub monitor_idx: usize,
    pub visible: bool,
    pub dirty: bool,
    pub hovered: Option<usize>,
    pub hovered_arrow: Option<(usize, StepperArrow)>,
    pub selected: Option<usize>,
    pub opacity: f32,
    pub text_background: tiny_skia::Color,
    pub text_callout: bool,
    pub text_layout: Option<crate::ui::text_properties::layout::TextLayout>,
    pub text_points: f32,
    pub text_alpha: i32,
    pub(crate) collection_title: Option<crate::ui::annotation_collection::title::Title>,
    pub panel_pixmap: Option<Pixmap>,
    pub fields: TextFieldGroup<usize>,
    pub arrow_held: Option<ArrowHoldState>,
    pub toggled: HashMap<usize, bool>,
    pub pre_edit_snapshot: Option<crate::editor::history_snapshot::HistorySnapshot>,
    /// % of download progress if any
    pub download: Option<u8>,
    pub marker_shape: crate::types::MarkerShape,
    pub marker_filled: bool,
    pub ruler_mode: crate::features::ruler::RulerMode,
    pub ruler_readouts_open: bool,
    pub ruler_metrics: Option<crate::features::ruler::LengthMetrics>,
    pub number_style: crate::features::number::NumberStyle,
    pub arrow_style: crate::features::arrow::ArrowStyle,
    pub line_style: crate::features::line::LineStyle,
    pub filter_mode: crate::features::filter::FilterMode,
    pub(crate) recording: crate::config::recording::Recording,
    pub(crate) recording_ready: bool,

    /// Scroll accumulator for scrollable fields (hex/rgba)
    /// Keeps scroll fractional state separate from raw events to avoid
    /// processing every single scroll event, trackpad or mouse wheel held
    /// will flood thousands of events that would freeze
    pub scroll: ScrollAccumulator<usize>,
}

impl Default for SettingsPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl SettingsPanel {
    pub fn has_outline_swatch(&self) -> bool {
        self.widgets
            .iter()
            .any(|w| matches!(w, SettingsWidget::ColorSwatch(ColorTarget::Outline)))
    }

    pub fn new() -> Self {
        Self {
            cells: Vec::new(),
            widgets: &[],
            active_source: None,
            position: (0.0, 0.0),
            render_pos: (0.0, 0.0),
            size: (0.0, size::panel_height()),
            monitor_idx: 0,
            visible: false,
            dirty: true,
            hovered: None,
            hovered_arrow: None,
            selected: None,
            opacity: 1.0,
            text_background: tiny_skia::Color::TRANSPARENT,
            text_callout: false,
            text_layout: None,
            text_points: 20.0,
            text_alpha: 100,
            collection_title: None,
            panel_pixmap: None,
            fields: TextFieldGroup::new(),
            arrow_held: None,
            toggled: HashMap::new(),
            scroll: ScrollAccumulator::new(),
            pre_edit_snapshot: None,
            download: None,
            marker_shape: crate::types::MarkerShape::default(),
            marker_filled: true,
            ruler_mode: crate::features::ruler::RulerMode::Length,
            ruler_readouts_open: false,
            ruler_metrics: None,
            number_style: crate::features::number::NumberStyle::Arabic,
            arrow_style: crate::features::arrow::ArrowStyle::Direct,
            line_style: crate::features::line::LineStyle::Solid,
            filter_mode: crate::features::filter::FilterMode::Pixelate,
            recording: crate::config::recording::Recording::default(),
            recording_ready: false,
        }
    }

    pub fn hit_test(&self, local: (f64, f64)) -> (bool, Option<usize>) {
        let Some(rect) = self.rect() else {
            return (false, None);
        };
        let px = local.0 as f32;
        let py = local.1 as f32;

        if py < rect.top() || py > rect.bottom() || px < rect.left() || px > rect.right() {
            return (false, None);
        }
        if let Some(layout) = self.text_layout {
            return (
                true,
                layout
                    .hit((px - rect.left(), py - rect.top()))
                    .map(|control| control.index()),
            );
        }

        for idx in 0..self.widgets.len() {
            let Some(cell) = self.cell(idx) else { continue };
            let point = (px - rect.left(), py - rect.top());
            if crate::ui::toolbar::contains(cell, point) {
                return (true, self.widgets[idx].is_button().then_some(idx));
            }
        }
        (true, None)
    }

    /// 【属性面板】【控件单元】按 index 返回本地绘制矩形，首次排版前保留单行布局，越界返回空值
    pub fn cell(&self, index: usize) -> Option<Rect> {
        if self.cells.len() == self.widgets.len() {
            return self.cells.get(index).copied();
        }
        let widget = self.widgets.get(index)?;
        let padding = size::padding().max(7.0);
        let mut x = padding;
        for (i, item) in self.widgets[..index].iter().enumerate() {
            let next_is_sep = matches!(self.widgets.get(i + 1), Some(SettingsWidget::Separator));
            let gap = if next_is_sep {
                0.0
            } else {
                item.trailing_padding()
            };
            x += self.widget_width(item) + gap;
        }
        let height = self.item_height();
        Rect::from_xywh(
            x,
            (self.size.1 - height) / 2.0,
            self.widget_width(widget),
            height,
        )
    }

    pub fn item_height(&self) -> f32 {
        self.size.1 * crate::config::get().settings_panel.item_height
    }

    /// 【属性面板】【控件矩形】返回 widget_idx 的显示器本地矩形，文字控件使用原版布局，越界返回空值
    pub fn widget_rect(&self, widget_idx: usize) -> Option<Rect> {
        let (x, y, width, height) = self.widget_local_rect(widget_idx)?;
        Rect::from_xywh(x, y, width, height)
    }

    /// 【属性面板】【控件坐标】返回 widget_idx 的位置和尺寸元组，不包含面板外留白
    fn widget_local_rect(&self, widget_idx: usize) -> Option<(f32, f32, f32, f32)> {
        let rect = self.rect()?;
        if let Some(layout) = self.text_layout {
            let control = crate::ui::text_properties::layout::Control::from_index(widget_idx)?;
            let cell = layout.control(control, self.render_pos)?;
            return Some((cell.left(), cell.top(), cell.width(), cell.height()));
        }
        let cell = self.cell(widget_idx)?;
        Some((
            rect.left() + cell.left(),
            rect.top() + cell.top(),
            cell.width(),
            cell.height(),
        ))
    }

    pub fn stepper_arrow_hit(&self, widget_idx: usize, local: (f64, f64)) -> Option<StepperArrow> {
        if !matches!(
            self.widgets.get(widget_idx),
            Some(SettingsWidget::Stepper { .. })
        ) {
            return None;
        }
        let (item_x, item_y, item_w, item_h) = self.widget_local_rect(widget_idx)?;

        let px = local.0 as f32;
        let py = local.1 as f32;

        let zone_left = item_x + item_w - crate::config::get().settings_panel.stepper_arrow_zone;
        if px < zone_left || px > item_x + item_w || py < item_y || py > item_y + item_h {
            return None;
        }

        let mid_y = item_y + item_h / 2.0;
        Some(if py < mid_y {
            StepperArrow::Up
        } else {
            StepperArrow::Down
        })
    }

    // ── editing input fields ─────────────────────────────────────────
    // wrapper around TextFieldGroup: same external signature, but with dirty flag management
    pub fn begin_edit(&mut self, widget_idx: usize, initial_text: String, cursor: CursorInit) {
        self.fields.begin_edit(widget_idx, initial_text, cursor);
        self.dirty = true;
    }

    pub fn commit_edit(&mut self) -> Option<(usize, String)> {
        let result = self.fields.commit_edit();
        if result.is_some() {
            self.dirty = true;
        }
        result
    }

    pub fn is_editing(&self) -> bool {
        self.fields.is_editing()
    }

    pub fn insert_char(&mut self, ch: char) -> bool {
        let inserted = self.fields.insert_char(ch, is_stepper_char);
        if inserted {
            self.dirty = true;
        }
        inserted
    }

    pub fn handle_key(&mut self, key: SpecialKey, ctrl: bool, shift: bool) -> (bool, bool) {
        let result = self.fields.handle_key(key, ctrl, shift, is_stepper_char);
        if result.0 {
            self.dirty = true;
        }
        result
    }

    pub fn sync_value(&mut self, idx: usize, text: String) {
        self.fields.sync_value(idx, text);
    }

    /// 【属性面板】【文本起点】返回 widget_idx 步进输入框的文本起始横坐标，兼容多行换行布局
    pub fn widget_text_x(&self, widget_idx: usize) -> Option<f32> {
        let item = self.widget_rect(widget_idx)?;
        Some(item.left() + size::padding())
    }

    pub fn is_toggled(&self, idx: usize) -> bool {
        self.toggled.get(&idx).copied().unwrap_or(false)
    }
    pub fn set_toggled(&mut self, idx: usize, value: bool) {
        self.toggled.insert(idx, value);
        self.dirty = true;
    }
    pub fn toggle(&mut self, idx: usize) -> bool {
        let v = !self.is_toggled(idx);
        self.set_toggled(idx, v);
        v
    }

    /// Accumulate a fractional scroll `delta` (already in "steps", not raw
    /// pixels) for the given field and return how many whole steps have
    /// accumulated since the last call (may be negative). Switching fields
    /// discards the leftover from the previous one.
    ///
    /// Delegates to [`ScrollAccumulator`], see its docs for the two
    /// flood-prevention safeguards (rate limit + step cap)
    pub fn scroll_step(&mut self, widget_idx: usize, delta: f32) -> i32 {
        self.scroll.step(widget_idx, delta)
    }

    /// scroll reset. Call on any non-scroll user action
    /// (click, key press) so stale queued events don't trigger afterwards
    pub fn cancel_scroll(&mut self) {
        self.scroll.cancel();
    }
}

impl UiPanel for SettingsPanel {
    type Item = SettingsWidget;

    fn render_pos(&self) -> (f32, f32) {
        self.render_pos
    }
    fn size(&self) -> (f32, f32) {
        self.size
    }
    fn items(&self) -> &[Self::Item] {
        self.widgets
    }
    fn padding(&self) -> f32 {
        size::padding()
    }
    fn monitor_idx(&self) -> usize {
        self.monitor_idx
    }
    fn set_dirty(&mut self) {
        self.dirty = true;
    }
    fn is_dirty(&self) -> bool {
        self.dirty
    }
    fn is_visible(&self) -> bool {
        self.visible
    }

    fn rect(&self) -> Option<Rect> {
        if !self.visible {
            return None;
        }
        let (x, y) = self.render_pos();
        let (w, h) = self.size();
        Rect::from_xywh(x, y, w, h)
    }
}

impl HoverablePanel for SettingsPanel {
    type Hover = (Option<usize>, Option<(usize, StepperArrow)>);

    fn hovered(&self) -> Self::Hover {
        (self.hovered, self.hovered_arrow)
    }
    fn set_hovered(&mut self, hover: Self::Hover) {
        self.hovered = hover.0;
        self.hovered_arrow = hover.1;
    }
}

// ── Placement ─────────────────────────────────────────

/// 【属性面板】【智能定位】围绕主工具栏按远离选区与避开标注的原则计算最佳本地坐标与显示器索引
pub fn compute_settings_placement(editor_state: &EditorState) -> ((f32, f32), usize) {
    if let Some(position) = super::docking::position(editor_state) {
        return position;
    }
    use crate::app::panels::avoidance::{self, CollectOptions, Weights};
    let tb = &editor_state.toolbar;
    let monitor = tb.monitor_idx;
    let (panel_w, panel_h) = editor_state.settings_panel.size;
    let bounds = editor_state.placements[monitor].size;
    let screen = Rect::from_xywh(0.0, 0.0, bounds.0 as f32, bounds.1 as f32).unwrap();
    let margin = 8.0;
    let (render_x, render_y) = tb.render_pos;
    let anchor = Rect::from_xywh(render_x, render_y, tb.size.0.max(1.0), tb.size.1.max(1.0))
        .unwrap_or(screen);
    let scene = avoidance::collect(
        editor_state,
        monitor,
        CollectOptions {
            exclude_toolbar: false,
            exclude_action_toolbar: false,
            exclude_settings: true,
            exclude_selection_size: true,
            exclude_popovers: true,
            exclude_translation: true,
            include_pointer: false,
            pointer_radius: 0.0,
        },
    );
    let align_x = if render_x + panel_w > bounds.0 as f32 - margin {
        render_x + tb.size.0 - 1.0 - panel_w
    } else {
        render_x
    };
    let vertical = tb.orientation == crate::ui::toolbar::Orientation::Vertical;
    let candidates = avoidance::anchored_sides(
        anchor,
        align_x,
        (panel_w, panel_h),
        9.0,
        screen,
        margin,
        scene.selection,
        !vertical,
    );
    let chosen = avoidance::best_candidate(candidates, &scene, Weights::default());
    let position = chosen.map_or((margin, margin), |rect| (rect.left(), rect.top()));
    (position, monitor)
}
