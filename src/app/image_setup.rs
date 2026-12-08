use tiny_skia::{Pixmap, Rect};

use super::{Launch, Profiler, init};
use crate::AppResult;
use crate::backend::{ScreenOverlay, initialize_overlay, output_selection};
use crate::editor::{EditorState, Layers, TextState, file_canvas::FileCanvas};
use crate::types::Capture;

/// 【图片编辑】【启动】在单个原生覆盖层中打开本地图片；原始图像独立保存，避免导出降采样
pub(super) fn start(
    connection: crate::backend::session::Session,
    launch: &Launch,
    profiler: &mut Profiler,
) -> AppResult<(EditorState, Box<dyn ScreenOverlay>)> {
    let path = launch
        .image
        .as_deref()
        .ok_or("no image file was supplied")?;
    setup(connection, launch, profiler, |bounds| {
        FileCanvas::load(path, bounds)
    })
}

/// 【截图】【结果编辑】按 connection、launch 和 profiler 为 original 创建原生图片编辑器，返回编辑状态与窗口
pub(super) fn start_pixmap(
    connection: crate::backend::session::Session,
    launch: &Launch,
    profiler: &mut Profiler,
    original: Pixmap,
) -> AppResult<(EditorState, Box<dyn ScreenOverlay>)> {
    setup(connection, launch, profiler, |bounds| {
        FileCanvas::new(original, bounds).ok_or_else(|| "invalid capture image viewport".into())
    })
}

/// 【图片编辑】【共用初始化】以 source 提供的原图创建预览和原生编辑会话，其余参数指定输出、配置和耗时，返回编辑器与覆盖层
fn setup(
    connection: crate::backend::session::Session,
    launch: &Launch,
    profiler: &mut Profiler,
    source: impl FnOnce(Rect) -> AppResult<FileCanvas>,
) -> AppResult<(EditorState, Box<dyn ScreenOverlay>)> {
    let mut overlay = initialize_overlay(connection)?;
    // 1. 【图片编辑】【背景模式】贴图全屏编辑保持透明覆盖层，让桌面经选区块外的压暗层透出
    let preferred = if launch.windowless {
        overlay.set_composited_background(false);
        false
    } else {
        overlay.set_composited_background(true)
    };
    let outputs = overlay.discovered_outputs().to_vec();
    let names: Vec<_> = outputs
        .iter()
        .enumerate()
        .map(|(index, output)| output_selection::name(output, index))
        .collect();
    let handoff = launch
        .windowless
        .then(crate::features::pinned_image::actions::handoff_from_env);
    let preferred_output = if launch.windowless && launch.display_names.is_empty() {
        handoff
            .and_then(|handoff| {
                let origin = handoff.position?;
                let size = pin_logical_size(launch.image.as_deref(), handoff);
                output_selection::for_geometry(&outputs, origin, size)
            })
            .or_else(|| overlay.active_output())
    } else {
        overlay.active_output()
    };
    let chosen = output_selection::indices(&names, &launch.display_names, false, preferred_output)?;
    if chosen.len() != 1 {
        return Err("image editing uses one display at a time".into());
    }
    let index = chosen[0];
    let selected = vec![outputs[index].clone()];
    let mut placements = init::build_placements(&selected, overlay.hidpi());
    let placement = &placements[0];
    let bounds = Rect::from_xywh(
        placement.position.0 as f32,
        placement.position.1 as f32,
        placement.size.0 as f32,
        placement.size.1 as f32,
    )
    .ok_or("invalid display bounds")?;

    // 1. 【图片编辑】【原件预览】原图与预览分开，低分辨率显示器不会降低保存后的图像分辨率
    let mut file = source(bounds)?;
    if let Some(handoff) = handoff {
        file.density = handoff.density;
    }
    super::image_window::prepare(
        overlay.as_mut(),
        &mut file,
        &mut placements[0],
        index,
        handoff,
    )?;
    let placement = &placements[0];
    let preview = super::file_canvas_theme::preview(
        &file,
        placement,
        crate::theme::Mode::current(),
        !launch.windowless,
    )
    .ok_or("cannot allocate image preview")?;
    let (canvas, dimmed, annotations) = init::build_layers_with_transparency(&placements, true);
    let image_region = file.viewport;
    let mut editor = EditorState::new(
        Layers {
            captures: vec![Capture {
                pixmap: preview,
                scale: placement.scale,
            }],
            canvas,
            dimmed,
            annotations,
        },
        placements,
        init::load_icons_cache(),
        TextState {
            font_system: crate::fonts::ui_system::new(),
            system_fonts: Some(std::thread::spawn(crate::fonts::system)),
            swash_cache: cosmic_text::SwashCache::new(),
            editors: std::collections::HashMap::new(),
            editing: None,
        },
        super::capture_setup::build_ocr_state(),
    );
    editor.enable_region_rendering();
    editor.windowless = launch.windowless;
    super::frame_backdrop::configure(
        &mut editor,
        overlay.as_mut(),
        preferred || launch.windowless,
    );
    editor.file_canvas = Some(file);
    editor.region_detection.deferred_windows = Some(Vec::new());
    editor.image_window.enabled = overlay.image_window_size().is_some();
    editor.selection.zone = (!launch.reselect).then_some(image_region);

    // 2. 【图片编辑】【目标表面】仅映射目标显示器，背景仍使用共享内存表面，输入不影响其他显示器
    let preview = &editor.captures[0].pixmap;
    overlay.set_background_source(0, preview)?;
    profiler.mark("image loaded + preview mapped");
    Ok((editor, overlay))
}

/// 【图片编辑】【贴图逻辑尺寸】按 path 图像头尺寸与 handoff 密度缩放估算贴图逻辑宽高，读取失败时回退单像素
fn pin_logical_size(
    path: Option<&std::path::Path>,
    handoff: crate::features::pinned_image::actions::EditHandoff,
) -> (u32, u32) {
    let Some((width, height)) = path
        .and_then(|path| image::ImageReader::open(path).ok())
        .and_then(|reader| reader.with_guessed_format().ok())
        .and_then(|reader| reader.into_dimensions().ok())
    else {
        return (1, 1);
    };
    (
        (width as f32 / handoff.density * handoff.zoom)
            .round()
            .max(1.0) as u32,
        (height as f32 / handoff.density * handoff.zoom)
            .round()
            .max(1.0) as u32,
    )
}
