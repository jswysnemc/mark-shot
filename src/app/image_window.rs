//! 【图片编辑】【窗口画布】窗口调整只改变显示资源与视图，原件和标注坐标保持稳定

use crate::{
    backend::ScreenOverlay,
    editor::{EditorState, file_canvas::FileCanvas},
    types::{Capture, Placement},
};
use tiny_skia::Rect;

pub(crate) mod input;
pub(crate) mod layout;

#[cfg(test)]
#[path = "image_window_tests.rs"]
mod tests;

/// 【图片编辑】【初始窗口】按 file 原图及 placement 输出请求窗口尺寸；存在 pin_handoff 时铺满覆盖层并原位保持贴图位置与缩放，返回协议结果
pub(super) fn prepare(
    overlay: &mut dyn ScreenOverlay,
    file: &mut FileCanvas,
    placement: &mut Placement,
    output: usize,
    pin_handoff: Option<crate::features::pinned_image::actions::EditHandoff>,
) -> crate::AppResult {
    let maximum = (placement.size.0 as f32 * 0.9, placement.size.1 as f32 * 0.9);
    let pixels = (file.original.width(), file.original.height());
    let source = (pixels.0 as f32, pixels.1 as f32);
    let factor = (maximum.0 / source.0).min(maximum.1 / source.1).min(1.0);
    if let Some(handoff) = pin_handoff {
        file.viewport = pin_viewport(
            pixels,
            file.density,
            handoff.zoom,
            handoff.position,
            placement,
        )
        .ok_or("invalid image viewport")?;
        overlay.present(&[output])?;
        return Ok(());
    }
    let minimum = layout::minimum();
    let requested = (
        ((source.0 * factor).round() as u32).max(minimum.0),
        ((source.1 * factor).round() as u32).max(minimum.1),
    );
    let window = overlay.configure_image_window(requested, minimum);
    overlay.present(&[output])?;
    if window && let Some(size) = overlay.image_window_size() {
        placement.position = (0, 0);
        placement.size = (size.0 as i32, size.1 as i32);
        placement.native_size = overlay.image_window_pixel_size();
        #[cfg(target_os = "macos")]
        sync_backing_scale(placement);
        let viewport = layout::viewport(size);
        let navigation = crate::features::canvas_navigation::model::Navigation::new(
            (file.original.width(), file.original.height()),
            (viewport.width() as u32, viewport.height() as u32),
            true,
        )
        .ok_or("invalid editor window size")?;
        let fitted = navigation.projection().widget_rect;
        file.viewport = Rect::from_xywh(
            viewport.left() + fitted.x as f32,
            viewport.top() + fitted.y as f32,
            fitted.width as f32,
            fitted.height as f32,
        )
        .ok_or("invalid editor image viewport")?;
    }
    Ok(())
}

/// 【图片编辑】【贴图视口】按原图像素、density、zoom、origin 与 placement 计算全屏编辑视口；已知位置原位保留并夹紧在屏内，未知时居中
pub(super) fn pin_viewport(
    pixels: (u32, u32),
    density: f32,
    zoom: f32,
    origin: Option<(i32, i32)>,
    placement: &Placement,
) -> Option<Rect> {
    let density = if density.is_finite() && density > 0.0 {
        density
    } else {
        1.0
    };
    let zoom = if zoom.is_finite() && zoom > 0.0 {
        zoom.clamp(0.1, 6.0)
    } else {
        1.0
    };
    let maximum = (placement.size.0 as f32 * 0.9, placement.size.1 as f32 * 0.9);
    let desired = (
        pixels.0 as f32 / density * zoom,
        pixels.1 as f32 / density * zoom,
    );
    let factor = (maximum.0 / desired.0).min(maximum.1 / desired.1).min(1.0);
    let width = (desired.0 * factor).round().max(1.0);
    let height = (desired.1 * factor).round().max(1.0);
    let (left, top) = if let Some((x, y)) = origin {
        let min_x = placement.position.0 as f32;
        let max_x = (min_x + placement.size.0 as f32 - width).max(min_x);
        let min_y = placement.position.1 as f32;
        let max_y = (min_y + placement.size.1 as f32 - height).max(min_y);
        (
            (x as f32).clamp(min_x, max_x),
            (y as f32).clamp(min_y, max_y),
        )
    } else {
        (
            placement.position.0 as f32 + (placement.size.0 as f32 - width) / 2.0,
            placement.position.1 as f32 + (placement.size.1 as f32 - height) / 2.0,
        )
    };
    Rect::from_xywh(left, top, width, height)
}

/// 【图片编辑】【全屏视口】按原图像素、density 及 placement 返回居中、最多占显示器九成且不放大原图的显示区域，无 overlay 依赖
#[cfg(test)]
pub(super) fn centered_viewport(
    pixels: (u32, u32),
    density: f32,
    placement: &Placement,
) -> Option<Rect> {
    pin_viewport(pixels, density, 1.0, None, placement)
}

/// 【图片编辑】【画布调整】按 size 与 native_size 重建 state 的逻辑及物理窗口资源，dirty 返回完整损坏；保留原件和标注，无返回值
pub(super) fn resize(
    state: &mut EditorState,
    size: (u32, u32),
    native_size: Option<(u32, u32)>,
    dirty: &mut u32,
) {
    if state.file_canvas.is_none()
        || size.0 == 0
        || size.1 == 0
        || (state.placements[0].size == (size.0 as i32, size.1 as i32)
            && native_size.is_none_or(|size| state.placements[0].px_size() == size))
    {
        return;
    }
    state.ensure_navigation();
    state.placements[0].size = (size.0 as i32, size.1 as i32);
    state.placements[0].native_size = native_size;
    #[cfg(target_os = "macos")]
    sync_backing_scale(&mut state.placements[0]);
    let viewport = if state.image_window.enabled {
        layout::viewport(size)
    } else {
        Rect::from_xywh(0.0, 0.0, size.0 as f32, size.1 as f32).unwrap()
    };
    state.navigation.window = Some(viewport);
    if let Some(view) = &mut state.navigation.view {
        view.resize((viewport.width() as u32, viewport.height() as u32), true);
    }
    state.navigation.frames.fill(None);
    state.toolbar.user_position = None;
    state.action_toolbar.user_position = None;
    // 1. 【图片编辑】【资源替换】只重建窗口大小的显示缓冲，不缩放原件或改写标注几何
    let (canvas, dimmed, annotations) =
        super::init::build_layers_with_transparency(&state.placements, true);
    state.canvas = canvas;
    state.dimmed = dimmed;
    state.annotations_layer = annotations;
    // 2. 【图片编辑】【按需预览】变换视图直接采样原件，连续调整窗口无需额外缩放整图或反复回收原件页
    if state.canvas_transform().is_identity()
        && let Some(preview) = super::file_canvas_theme::preview(
            state.file_canvas.as_ref().unwrap(),
            &state.placements[0],
            crate::theme::Mode::current(),
            !state.windowless,
        )
    {
        state.captures = vec![Capture {
            pixmap: preview,
            scale: state.placements[0].scale,
        }];
    }
    state.annotations_dirty = true;
    state.enable_region_rendering();
    super::input::refresh_panels(state, dirty);
    crate::editor::dirty::mark_all_dirty(dirty, state.placements.len());
}

#[cfg(target_os = "macos")]
fn sync_backing_scale(placement: &mut Placement) {
    if let Some((pixels, _)) = placement.native_size {
        placement.scale = pixels as f32 / placement.size.0.max(1) as f32;
    }
}
