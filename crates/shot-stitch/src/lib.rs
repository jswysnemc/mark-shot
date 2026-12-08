//! 【长图拼接】【模块入口】双向滚动长图拼接器及主程序视图与像素交付适配

#![forbid(unsafe_code)]

mod adjacent;
mod algorithm;
mod backdrop;
mod backdrop_translucent;
mod comparison;
pub mod fixed_regions;
mod image_view;
mod line_matching;
mod long_image;
mod matching;
mod motion_mask;
mod overlay;
mod owned_image;
pub mod profile;
mod session;
mod types;

pub use image_view::StitchedView;
pub use owned_image::StitchedImage;
pub use session::Stitcher;
pub use types::{Axis, Config, Edge, PixelStorage, Stats, Status, StitchResult};
