mod input;
mod scroll;

use super::{
    appkit::{self, Rect, Role, Window, popup::Popup},
    display,
};
use crate::{
    AppResult,
    backend::{ScreenOverlay, task_wake},
    image_source::ImageSource,
    theme::config_watch,
    types::{
        Capture, CursorIcon, DamageRect, Output, OverlayEvent,
        capture_scene::Frame,
        image_window::Action,
        popup::PopupFrame,
        popup_tree::Placement,
        scroll_panel::ScrollPanelFrame,
        text_input::{Focus, Snapshot},
    },
};
use std::{collections::VecDeque, time::Duration};

struct Surface {
    output: usize,
    bounds: Rect,
    pixels: (u32, u32),
    window: Option<Window>,
}

struct Image {
    size: (u32, u32),
    minimum: (u32, u32),
}

pub struct Overlay {
    outputs: Vec<Output>,
    surfaces: Vec<Surface>,
    image: Option<Image>,
    scroll: scroll::Panel,
    pending: VecDeque<OverlayEvent>,
    popup: Option<Popup>,
    wake: task_wake::Source,
    theme: Option<config_watch::Watch>,
    focus: Option<Focus>,
    target: Option<u64>,
    composited: bool,
    suspended: bool,
    active: usize,
}

fn validate_layout(selected: &[Output], current: &[Output]) -> AppResult {
    for output in selected {
        let screen = current
            .iter()
            .find(|screen| screen.info.id == output.info.id)
            .ok_or("显示器已断开 / Display removed")?;
        if screen.logical_size() != output.logical_size() || screen.scale() != output.scale() {
            return Err("显示器分辨率已改变 / Display resolution changed".into());
        }
    }
    Ok(())
}

impl Overlay {
    pub fn new() -> AppResult<Self> {
        Ok(Self {
            outputs: display::outputs()?,
            surfaces: Vec::new(),
            image: None,
            scroll: Default::default(),
            pending: VecDeque::new(),
            popup: None,
            wake: task_wake::Source::new()?,
            theme: config_watch::Watch::current(),
            focus: None,
            target: None,
            composited: true,
            suspended: false,
            active: 0,
        })
    }

    fn window(&mut self, index: usize) -> AppResult<&mut Window> {
        self.surfaces
            .get_mut(index)
            .and_then(|surface| surface.window.as_mut())
            .ok_or_else(|| "macOS capture surface is unavailable".into())
    }

    fn install<'a>(
        &mut self,
        index: usize,
        size: (u32, u32),
        source: impl FnOnce() -> &'a [u8],
    ) -> AppResult {
        if self.composited {
            self.window(index)?.background(None)
        } else {
            self.window(index)?.background(Some((source(), size)))
        }
    }
}

impl ScreenOverlay for Overlay {
    fn enable_capture_scene(&mut self, _captures: &mut [Capture]) -> AppResult<bool> {
        Ok(self.image.is_none() && self.composited)
    }

    fn stage_capture_scene(&mut self, index: usize, frame: Frame<'_>) -> AppResult {
        self.window(index)?.scene(frame)
    }

    fn configure_image_window(&mut self, size: (u32, u32), minimum: (u32, u32)) -> bool {
        self.image = Some(Image { size, minimum });
        true
    }

    fn image_window_size(&self) -> Option<(u32, u32)> {
        self.image.as_ref().map(|image| image.size)
    }

    fn image_window_pixel_size(&self) -> Option<(u32, u32)> {
        self.image.as_ref()?;
        Some(self.surfaces.first()?.pixels)
    }

    fn image_window_action(&mut self, action: Action, _serial: Option<u32>) -> AppResult {
        self.image
            .as_ref()
            .ok_or("image editor window is not active")?;
        self.window(0)?.action(action, false);
        Ok(())
    }

    fn set_composited_background(&mut self, enabled: bool) -> bool {
        self.composited = enabled;
        enabled
    }

    fn prefault(&mut self) {
        self.surfaces.reserve(self.outputs.len());
        self.pending.reserve(16);
    }

    fn present(&mut self, targets: &[usize]) -> AppResult {
        if targets.is_empty() || self.image.is_some() && targets.len() != 1 {
            return Err("invalid macOS window targets".into());
        }
        self.popup = None;
        self.scroll = Default::default();
        self.surfaces.clear();
        self.pending.clear();
        self.suspended = false;
        self.active = display::active(&self.outputs)
            .and_then(|index| targets.iter().position(|target| *target == index))
            .unwrap_or_default();
        for &output in targets {
            let screen = self.outputs.get(output).ok_or("unknown macOS output")?;
            let bounds = Rect::output(screen)?;
            let (role, frame, minimum) = if let Some(image) = &self.image {
                (Role::Window, bounds.center(image.size), image.minimum)
            } else {
                (Role::Overlay, bounds, (1, 1))
            };
            let window = Window::new("Mark Shot", role, frame, minimum, None)?;
            let pixels = if let Some(image) = &mut self.image {
                let actual = window.frame();
                image.size = (actual.w, actual.h);
                window.pixel_size()
            } else {
                crate::types::px_size((bounds.w, bounds.h), screen.scale())
            };
            self.surfaces.push(Surface {
                output,
                bounds,
                pixels,
                window: Some(window),
            });
        }
        Ok(())
    }

    fn stage_frame(
        &mut self,
        index: usize,
        pixels: &[u8],
        damage: Option<DamageRect>,
    ) -> AppResult {
        let size = self
            .surfaces
            .get(index)
            .ok_or("invalid macOS capture target")?
            .pixels;
        self.window(index)?.stage(pixels, size, damage)
    }

    fn flush(&mut self) -> AppResult {
        if !self.suspended {
            for (index, surface) in self.surfaces.iter_mut().enumerate() {
                if let Some(window) = &mut surface.window {
                    window.flush(index == self.active && self.scroll.monitor.is_none());
                }
            }
        }
        Ok(())
    }

    fn next_event(&mut self, timeout: Option<Duration>) -> AppResult<OverlayEvent> {
        self.wait(timeout)
    }

    fn discovered_outputs(&self) -> &[Output] {
        &self.outputs
    }

    fn sync_outputs(&mut self, selected: &[Output]) -> AppResult {
        let current = display::outputs()?;
        validate_layout(selected, &current)?;
        self.outputs = current;
        Ok(())
    }

    fn surface_output(&self, index: usize) -> Option<&Output> {
        self.outputs.get(self.surfaces.get(index)?.output)
    }

    fn hidpi(&self) -> bool {
        true
    }

    fn ready(&self, index: usize) -> bool {
        !self.suspended
            && self
                .surfaces
                .get(index)
                .is_some_and(|surface| surface.window.is_some())
    }

    fn active_output(&mut self) -> Option<usize> {
        display::active(&self.outputs)
    }

    fn retain_outputs(&mut self, keep: &[usize]) -> AppResult {
        if keep
            .iter()
            .enumerate()
            .any(|(i, &index)| index >= self.surfaces.len() || keep[..i].contains(&index))
        {
            return Err("invalid retained macOS capture targets".into());
        }
        self.active = keep
            .iter()
            .position(|index| *index == self.active)
            .unwrap_or_default();
        let mut old = std::mem::take(&mut self.surfaces)
            .into_iter()
            .map(Some)
            .collect::<Vec<_>>();
        self.surfaces = keep
            .iter()
            .map(|&index| old[index].take().unwrap())
            .collect();
        Ok(())
    }

    fn set_background(
        &mut self,
        index: usize,
        pixels: &[u8],
        width: u32,
        height: u32,
    ) -> AppResult {
        if u64::from(width) * u64::from(height) != (pixels.len() / 4) as u64
            || !pixels.len().is_multiple_of(4)
        {
            return Err("invalid macOS frozen frame".into());
        }
        self.install(index, (width, height), || pixels)
    }

    fn set_background_source(&mut self, index: usize, source: &ImageSource) -> AppResult {
        self.install(index, (source.width(), source.height()), || source.data())
    }

    fn clear_background(&mut self, index: usize) -> AppResult {
        self.window(index)?.background(None)
    }

    fn set_cursor(&mut self, icon: CursorIcon) {
        for surface in &mut self.surfaces {
            if let Some(window) = &mut surface.window {
                window.cursor(icon);
            }
        }
    }

    fn set_input_rect(&mut self, index: usize, rect: Option<(i32, i32, i32, i32)>) {
        if let Ok(window) = self.window(index) {
            window.ignore(rect.is_none());
        }
    }

    fn task_wake(&mut self) -> AppResult<task_wake::Wake> {
        Ok(self.wake.wake())
    }

    fn set_text_input(&mut self, snapshot: Option<&Snapshot>) -> AppResult {
        self.target = snapshot.map(|s| s.target_id);
        for (index, surface) in self.surfaces.iter_mut().enumerate() {
            if let Some(window) = &mut surface.window {
                window.input(snapshot.filter(|s| s.monitor_idx == index));
            }
        }
        Ok(())
    }

    fn set_popup(&mut self, frame: Option<PopupFrame<'_>>) -> AppResult<bool> {
        let Some(frame) = frame else {
            self.popup = None;
            return Ok(true);
        };
        if let Some(menu) = &mut self.popup
            && menu.id == frame.id
        {
            menu.paint(&frame)?;
        } else {
            self.popup = None;
            let parent = self.window(frame.monitor_idx)?;
            let menu = Popup::open(parent, Placement::Point, &frame)?;
            let event = menu.configured(parent);
            self.pending.push_back(OverlayEvent::Popup {
                id: frame.id,
                event,
            });
            self.popup = Some(menu);
        }
        Ok(true)
    }

    fn suspend(&mut self) -> AppResult {
        self.popup = None;
        self.suspended = true;
        self.scroll.clear_edges();
        for surface in &mut self.surfaces {
            if let Some(window) = &mut surface.window {
                window.hide();
            }
        }
        Ok(())
    }

    fn resume(&mut self) -> AppResult {
        self.suspended = false;
        Ok(())
    }

    fn begin_scroll(&mut self, index: usize) -> AppResult {
        self.start_scroll(index)
    }

    fn configure_scroll_panel(&mut self, rect: tiny_skia::Rect, _paused: bool) -> AppResult {
        self.scroll.rect = Some(rect.round_out().ok_or("invalid macOS scroll panel")?);
        Ok(())
    }

    fn is_scroll_window(&self) -> bool {
        self.scroll.monitor.is_some()
    }

    fn stage_scroll_panel(&mut self, index: usize, frame: &ScrollPanelFrame<'_>) -> AppResult {
        self.paint_scroll(index, frame)
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.popup = None;
        self.scroll.clear_edges();
        if !self.surfaces.is_empty() {
            self.surfaces.clear();
            appkit::restore_focus();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refreshed_layout_must_match_the_selected_display_and_pixel_grid() {
        let screen =
            |id, name: &str, x, scale| Output::new(id, name.into(), (x, 0), (1440, 900), scale);
        let selected = [screen(3, "Desk", 0, 2.0)];
        let moved = [screen(8, "New", 0, 1.0), screen(3, "Desk", -1440, 2.0)];
        assert!(validate_layout(&selected, &moved).is_ok());
        assert!(validate_layout(&selected, &[screen(4, "Desk", 0, 2.0)]).is_err());
        assert!(validate_layout(&selected, &[screen(3, "Desk", 0, 1.0)]).is_err());
        let resized = Output::new(3, "Desk".into(), (0, 0), (1280, 800), 2.0);
        assert!(validate_layout(&selected, &[resized]).is_err());
    }
}
