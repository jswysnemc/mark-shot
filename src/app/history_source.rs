//! 【截图历史】【完整原图】冻结原图独立于裁切、标注及导出外框保存

use crate::{editor::EditorState, features::capture_history::region, image_source::PixelView};
use tiny_skia::IntRect;

/// 【截图历史】【原件编码】按 state 编码完整未标注原图及像素选区，历史停用或合成失败返回空值
pub(super) fn png(state: &EditorState) -> Option<Vec<u8>> {
    if state.multi_capture.is_some() || !crate::config::history::current().enabled {
        return None;
    }
    // 1. 【截图历史】【二次编辑】优先复用原件，避免贴图上已有的标注覆盖干净背景
    let prior = state.history_pin.as_deref().and_then(region::original);
    let (png, selected) = if let Some(file) = &state.file_canvas {
        let source = file.source_region(state.selection.zone.unwrap_or(file.viewport))?;
        let png = prior.unwrap_or_else(|| {
            crate::utils::encode_png_with_alpha(file.original.pixels_view().to_owned())
        });
        (png, source.bounds)
    } else {
        let workspace = crate::utils::get_full_workspace_rect(&state.placements)?;
        let scale = crate::renderer::capture_scale(&state.captures, &state.placements, workspace);
        let origin = (workspace.left(), workspace.top());
        let selected = crate::renderer::pixel_bounds::map(
            state.selection.zone.unwrap_or(workspace),
            origin,
            scale.into(),
        )?;
        let bounds = crate::renderer::pixel_bounds::map(workspace, origin, scale.into())?;
        let png = match prior {
            Some(png) => png,
            None => {
                let (image, _, _) = crate::renderer::composite_precise(
                    &state.captures,
                    &state.placements,
                    workspace,
                    Some(scale),
                )?;
                crate::utils::encode_png(&image)
            }
        };
        (png, selected.intersect(&bounds)?)
    };
    Some(region::attach(png, selected))
}

/// 【截图历史】【坐标还原】按原件像素框 area、画布原点 origin 和比例 scale 返回逻辑选区
pub(super) fn logical(area: IntRect, origin: (f32, f32), scale: f32) -> Option<tiny_skia::Rect> {
    tiny_skia::Rect::from_ltrb(
        origin.0 + area.left() as f32 / scale,
        origin.1 + area.top() as f32 / scale,
        origin.0 + area.right() as f32 / scale,
        origin.1 + area.bottom() as f32 / scale,
    )
}
