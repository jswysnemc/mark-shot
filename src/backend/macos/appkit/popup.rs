use super::{Rect, Role, Window};
use crate::{
    AppResult,
    types::{
        popup::{PopupEvent, PopupFrame},
        popup_tree::Placement,
    },
};

pub(crate) struct Popup {
    pub id: u64,
    pub window: Window,
}

fn place(
    parent: Rect,
    screen: Rect,
    placement: Placement,
    anchor: (f32, f32),
    size: (u32, u32),
) -> Rect {
    let (x, y, above) = match placement {
        Placement::Point => (anchor.0, anchor.1, anchor.1),
        Placement::BelowControl(control) => {
            (control.left(), control.bottom() + 4.0, control.top() - 4.0)
        }
        Placement::Submenu {
            parent_width,
            row_top,
            item_inset,
        } => (parent_width - 2.0, row_top - item_inset, 0.0),
    };
    let w = size.0 as i32;
    let h = size.1 as i32;
    let max_x = screen.x + screen.w as i32 - w;
    let max_y = screen.y + screen.h as i32 - h;
    let mut left = parent.x.saturating_add(x.round() as i32);
    let mut top = parent.y.saturating_add(y.round() as i32);
    if matches!(placement, Placement::Submenu { .. }) {
        if left > max_x {
            left = parent.x - w + 2;
        }
    } else if top > max_y {
        top = parent.y + above.round() as i32 - h;
    }
    Rect::new(
        (
            left.clamp(screen.x, max_x.max(screen.x)),
            top.clamp(screen.y, max_y.max(screen.y)),
        ),
        size,
    )
}

impl Popup {
    pub fn open(parent: &Window, placement: Placement, frame: &PopupFrame<'_>) -> AppResult<Self> {
        crate::types::popup::validate(frame)?;
        let bounds = place(
            parent.frame(),
            parent.screen(),
            placement,
            frame.anchor,
            frame.size,
        );
        let window = Window::new("Mark Shot", Role::Menu, bounds, (1, 1), Some(parent))?;
        let mut menu = Self {
            id: frame.id,
            window,
        };
        menu.paint(frame)?;
        Ok(menu)
    }

    pub fn paint(&mut self, frame: &PopupFrame<'_>) -> AppResult {
        crate::types::popup::validate(frame)?;
        let bounds = self.window.frame();
        if (bounds.w, bounds.h) != frame.size {
            self.window
                .set_frame(Rect::new((bounds.x, bounds.y), frame.size));
        }
        self.window.stage(frame.pixels, frame.pixel_size, None)?;
        self.window.flush(false);
        Ok(())
    }

    pub fn configured(&self, root: &Window) -> PopupEvent {
        let frame = self.window.frame();
        let origin = root.frame();
        PopupEvent::Configured {
            position: (frame.x - origin.x, frame.y - origin.y),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn submenu_flips_and_clamps_on_a_negative_origin_display() {
        let menu = place(
            Rect::new((-220, 370), (200, 100)),
            Rect::new((-880, -120), (880, 600)),
            Placement::Submenu {
                parent_width: 200.0,
                row_top: 28.0,
                item_inset: 4.0,
            },
            (0.0, 0.0),
            (180, 140),
        );
        assert_eq!(menu, Rect::new((-398, 340), (180, 140)));
    }
}
