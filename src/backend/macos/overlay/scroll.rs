use super::{Overlay, Role, Window, appkit};
use crate::{
    AppResult,
    types::scroll_panel::{ScrollPanelFrame, edge_bounds, edge_pixels},
};

#[derive(Default)]
pub(super) struct Panel {
    pub monitor: Option<usize>,
    pub rect: Option<tiny_skia::IntRect>,
    outline: Option<(tiny_skia::Rect, f32, tiny_skia::Color)>,
    edges: Vec<Window>,
}

impl Panel {
    pub fn clear_edges(&mut self) {
        self.edges.clear();
        self.outline = None;
    }
}

impl Overlay {
    pub(super) fn start_scroll(&mut self, index: usize) -> AppResult {
        let rect = self
            .scroll
            .rect
            .ok_or("missing macOS scroll panel bounds")?;
        let bounds = self
            .surfaces
            .get(index)
            .ok_or("invalid macOS scroll display")?
            .bounds;
        let panel = Window::new("Mark Shot", Role::Panel, bounds.local(rect), (1, 1), None)?;
        self.pending.clear();
        self.focus = None;
        self.popup = None;
        for surface in &mut self.surfaces {
            surface.window = None;
        }
        self.surfaces[index].window = Some(panel);
        self.scroll.monitor = Some(index);
        appkit::restore_focus();
        Ok(())
    }

    pub(super) fn paint_scroll(&mut self, index: usize, frame: &ScrollPanelFrame<'_>) -> AppResult {
        if self.scroll.monitor != Some(index) {
            return Err("macOS scroll target changed".into());
        }
        let display = self.surfaces[index].bounds;
        let panel = self.window(index)?;
        panel.set_frame(display.local(frame.bounds));
        panel.stage(frame.pixels, frame.size, None)?;
        let key = (frame.region, frame.scale, frame.border);
        if self.scroll.outline != Some(key) {
            self.scroll.clear_edges();
            for area in edge_bounds(frame.region) {
                let rect = area.round_out().ok_or("invalid macOS scroll edge")?;
                let pixels = edge_pixels(rect, frame.region, frame.scale, frame.border)
                    .ok_or("cannot allocate macOS scroll edge")?;
                let mut edge =
                    Window::new("Mark Shot", Role::Edge, display.local(rect), (1, 1), None)?;
                edge.stage(pixels.data(), (pixels.width(), pixels.height()), None)?;
                edge.flush(false);
                self.scroll.edges.push(edge);
            }
            self.scroll.outline = Some(key);
        }
        Ok(())
    }
}
