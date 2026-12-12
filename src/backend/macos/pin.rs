pub use crate::features::pinned_image::transport::*;

pub fn system_scale() -> Option<f32> {
    let outputs = super::display::outputs().ok()?;
    let active = super::display::active(&outputs).unwrap_or_default();
    outputs.get(active).map(crate::types::Output::scale)
}

pub fn display_scale(scale: f32, _position: Option<(i32, i32)>) -> f32 {
    scale
}
