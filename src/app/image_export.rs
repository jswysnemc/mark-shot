use std::collections::HashMap;

use crate::editor::EditorState;

/// 【图片编辑】【原图导出】按editor的原件与选区合成标注并保留透明度，返回PNG、逻辑位置与像素比例
pub(super) fn render_precise(editor: &mut EditorState) -> Option<(Vec<u8>, (f64, f64), f32)> {
    let file = editor.file_canvas.as_ref()?;
    let crop = file.crop(editor.selection.zone.unwrap_or(file.viewport))?;
    let mut pixels = crop.pixels;
    let origin = (
        crop.global_origin.0 * crop.scale,
        crop.global_origin.1 * crop.scale,
    );
    let mut editors = HashMap::new();
    let blurs = HashMap::new();
    let bounds = tiny_skia::Rect::from_xywh(
        origin.0,
        origin.1,
        pixels.width() as f32,
        pixels.height() as f32,
    )?;
    let scaled_list: Vec<_> = editor
        .annotations
        .iter()
        .map(|ann| ann.scaled(crop.scale))
        .collect();
    let last_focus = scaled_list
        .iter()
        .rposition(crate::features::filter::focus::enabled);
    for (idx, annotation) in scaled_list.iter().enumerate() {
        if crate::features::filter::focus::enabled(annotation) {
            if Some(idx) == last_focus {
                crate::features::filter::focus::draw_group(
                    &mut crate::renderer::Painter::new(&mut pixels)
                        .with_frozen_image(
                            crate::renderer::FrozenImage::image(&file.original, file.viewport)
                                .mapped(crop.scale, (0.0, 0.0)),
                        )
                        .with_drawing_bounds(Some(bounds))
                        .with_origin(origin),
                    scaled_list.iter(),
                );
            }
            continue;
        }
        crate::renderer::draw_annotation(
            &mut crate::renderer::Painter::new(&mut pixels)
                .with_frozen_image(
                    crate::renderer::FrozenImage::image(&file.original, file.viewport)
                        .mapped(crop.scale, (0.0, 0.0)),
                )
                .with_drawing_bounds(Some(bounds))
                .with_text(&mut editor.text.font_system, &mut editor.text.swash_cache)
                .with_origin(origin),
            annotation,
            false,
            &mut editors,
            &blurs,
            None,
        );
    }
    let rulers = editor.annotations.iter().filter_map(|annotation| {
        if let crate::types::AnnotationShape::Ruler { measurement } = annotation.shape {
            Some((
                measurement.scaled(crop.scale),
                annotation.stroke_width * crop.scale,
            ))
        } else {
            None
        }
    });
    let labels =
        crate::features::ruler::labels::prepare_all(rulers, bounds, &mut editor.text.font_system);
    crate::renderer::ruler_overlay::draw_labels(
        &mut crate::renderer::Painter::new(&mut pixels)
            .with_origin(origin)
            .with_text(&mut editor.text.font_system, &mut editor.text.swash_cache),
        &labels,
    );
    // 1. 【图像原件】【导出读取结束】编码输入已经持有独立输出像素，原件采样页可以归还
    file.original.release_pages();
    Some((
        crate::utils::encode_png_with_alpha(pixels),
        (
            f64::from(crop.global_origin.0),
            f64::from(crop.global_origin.1),
        ),
        if editor.windowless {
            file.density
        } else {
            crop.scale
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::file_canvas::FileCanvas;
    use tiny_skia::{Color, Pixmap, Rect};

    /// 【原图导出测试】【比例隔离】验证普通图片编辑保留裁切比例，无边框贴图编辑保留来源密度
    #[test]
    fn render_precise_keeps_crop_scale_for_windowed_and_density_for_windowless() {
        let mut state = crate::app::input::tests::editor();
        let mut original = Pixmap::new(400, 200).unwrap();
        original.fill(Color::from_rgba8(40, 120, 220, 255));
        let mut file =
            FileCanvas::new(original, Rect::from_xywh(0.0, 0.0, 640.0, 480.0).unwrap()).unwrap();
        file.viewport = Rect::from_xywh(50.0, 50.0, 200.0, 100.0).unwrap();
        file.density = 1.0;
        state.selection.zone = Some(file.viewport);
        state.file_canvas = Some(file);

        // 1. 【原图导出测试】【窗口模式】普通图片编辑返回 crop.scale，不受默认 density 影响
        state.windowless = false;
        let (_, _, windowed_scale) = render_precise(&mut state).unwrap();
        assert_eq!(windowed_scale, 2.0);

        // 2. 【原图导出测试】【贴图模式】缩放后的贴图编辑仍保留原始密度，避免重复叠加缩放倍率
        state.windowless = true;
        let file = state.file_canvas.as_mut().unwrap();
        file.density = 1.5;
        file.viewport = Rect::from_xywh(50.0, 50.0, 300.0, 150.0).unwrap();
        state.selection.zone = Some(file.viewport);
        let (_, _, windowless_scale) = render_precise(&mut state).unwrap();
        assert_eq!(windowless_scale, 1.5);
    }
}
