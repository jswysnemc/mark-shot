// Shot delivery: pin, save, copy to clipboard, stdout, and scrolling capture finalisation.

use std::path::Path;

use crate::app::{render_final, scroll};
use crate::backend::notify::{self, Notice};
use crate::backend::{ScreenOverlay, initialize_clipboard};
use crate::editor::EditorState;
use crate::types::Outputs;
use crate::utils::{save_to_file, write_to_stdout};

/// 【滚动截图】【用户交付】按用户操作复制或保存，标注操作返回原图及输出名称供调用方创建编辑会话
pub async fn finish_scroll(
    conn: &crate::backend::session::Session,
    editor_state: &mut EditorState,
    overlay: &mut Box<dyn ScreenOverlay>,
) -> crate::AppResult<Option<(tiny_skia::Pixmap, String)>> {
    match scroll::capture(conn, editor_state, overlay).await? {
        scroll::Outcome::Cancelled => {}
        scroll::Outcome::Annotate { image, monitor_idx } => {
            let output = overlay
                .surface_output(monitor_idx)
                .ok_or("the scroll capture output is gone")?;
            let name = crate::backend::output_selection::name(output, monitor_idx);
            return Ok(Some((image, name)));
        }
        scroll::Outcome::Copy { png, scale } => {
            deliver(
                png,
                scale,
                Outputs {
                    copy: true,
                    ..Default::default()
                },
                None,
                "",
            )
            .await;
        }
        scroll::Outcome::Saved(path) => notify::send(Notice::Saved(path)).await,
    }
    Ok(None)
}

pub async fn finish_capture(
    editor_state: &mut EditorState,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(path) = editor_state.saved_as.take() {
        // 1. 【截图另存为】【完成通知】只通知已经选定的目标，不能再次保存默认目录或执行预设复制
        notify::send(Notice::Saved(path)).await;
        return Ok(());
    }
    let Some(outputs) = editor_state.finish else {
        return Ok(());
    };
    let Some((png, _, scale)) = render_final(editor_state) else {
        return Ok(());
    };
    let combined = outputs | editor_state.to;
    let handoff = editor_state
        .windowless
        .then(crate::features::pinned_image::actions::handoff_from_env);
    let replace_owner = handoff
        .filter(|_| combined.pin)
        .and_then(|handoff| handoff.owner);
    let pin_translation = combined
        .pin
        .then(|| super::selection_translation::handoff::prepare(editor_state))
        .flatten();
    let search = if crate::config::history::current().index_annotations {
        crate::features::capture_history::png_metadata::joined_search(
            editor_state
                .annotations
                .iter()
                .filter_map(|annotation| match &annotation.shape {
                    crate::types::AnnotationShape::Text { content, .. } => Some(content.as_str()),
                    _ => None,
                }),
        )
    } else {
        String::new()
    };
    let pin_position = if replace_owner.is_some() {
        handoff.and_then(|handoff| handoff.position)
    } else {
        editor_state
            .selection
            .zone
            .map(|rect| (rect.left().round() as i32, rect.top().round() as i32))
    };
    let pin_zoom = replace_owner.and(handoff).map(|handoff| handoff.zoom);
    deliver_positioned(
        png,
        scale,
        combined,
        editor_state.output.as_deref(),
        &search,
        PinDelivery {
            position: pin_position,
            zoom: pin_zoom,
            replace_owner,
            translation: pin_translation,
        },
        true,
        super::history_source::png(editor_state),
    )
    .await;
    Ok(())
}

#[derive(Default)]
struct PinDelivery {
    position: Option<(i32, i32)>,
    zoom: Option<f32>,
    replace_owner: Option<u32>,
    translation: Option<super::selection_translation::handoff::Image>,
}

/// 【截图】【完成交付】记录最终 png 后按 outputs 贴图、保存与复制；scale 为设备比例，dir 为输出目录，search 为搜索文字
pub async fn deliver(png: Vec<u8>, scale: f32, outputs: Outputs, dir: Option<&Path>, search: &str) {
    deliver_positioned(
        png,
        scale,
        outputs,
        dir,
        search,
        PinDelivery::default(),
        false,
        None,
    )
    .await;
}

/// 【截图】【定位交付】按 pin 恢复贴图位置、缩放及来源替换顺序，其余保存、复制与历史流程保持相同
#[allow(clippy::too_many_arguments)]
async fn deliver_positioned(
    png: Vec<u8>,
    scale: f32,
    outputs: Outputs,
    dir: Option<&Path>,
    search: &str,
    pin: PinDelivery,
    user_image: bool,
    original: Option<Vec<u8>>,
) {
    // 1. 【图像导出】【共享图片】只在用户保存或复制时合成一次外框，贴图与标准输出始终使用原图
    let exported = match crate::features::export_image::for_delivery(
        &png,
        user_image && (outputs.save || outputs.copy),
    ) {
        Ok(exported) => exported,
        Err(error) => {
            log::error!("【图像导出】【外框合成】{error}");
            let notice = if outputs.save {
                Notice::SaveFailed(error.to_string())
            } else {
                Notice::CopyFailed(error.to_string())
            };
            notify::send(notice).await;
            return;
        }
    };
    // 2. 【截图】【显示比例】Windows 使用目标显示器 DPI，Linux 使用捕获比例
    let pin_scale = crate::backend::pin::display_scale(scale, pin.position);
    crate::features::capture_history::remember_with_original(
        &exported,
        pin_scale,
        search,
        Some(original.as_deref().unwrap_or(&png)),
    );
    if outputs.pin {
        // 【贴图】【外部程序】pinned.external_command 非空时交给外部看图程序，例如 `loupe {image}`
        let external_pin = crate::config::preferences::current()
            .pinned
            .external_command
            .trim()
            .to_owned();
        if !external_pin.is_empty() {
            match spawn_external_pin(&png, &external_pin) {
                Ok(()) => {
                    log::info!("【贴图】【外部程序】{external_pin}");
                    if let Some(owner) = pin.replace_owner
                        && let Err(error) = crate::backend::capture_visibility::close_process(owner)
                    {
                        log::error!("【贴图编辑】【关闭来源】{error}");
                    }
                }
                Err(error) => {
                    log::error!("【贴图】【外部程序】{error}");
                    notify::send(Notice::PinFailed(error.to_string())).await;
                }
            }
            if outputs.stdout {
                to_stdout(&png, true).await;
            }
            return;
        }
        let result = if let Some(image) = pin.translation {
            crate::backend::pin::spawn_translated(
                &image.png,
                pin_scale,
                pin.position,
                pin.zoom,
                &image.seed,
            )
        } else {
            crate::backend::pin::spawn_at(&png, pin_scale, pin.position, pin.zoom)
        };
        // 3. 【贴图编辑】【原子替换】新贴图成功启动后才关闭旧贴图，避免导出或启动失败导致原图丢失
        match result {
            Ok(()) => {
                if let Some(owner) = pin.replace_owner
                    && let Err(error) = crate::backend::capture_visibility::close_process(owner)
                {
                    log::error!("【贴图编辑】【关闭来源】{error}");
                }
            }
            Err(e) => {
                log::error!("pin failed: {e}");
                notify::send(Notice::PinFailed(e.to_string())).await;
            }
        }
    }
    if outputs.stdout {
        to_stdout(&png, true).await;
    }
    let saved = if outputs.save {
        match save_to_file(&exported, dir) {
            Ok(path) => Some(path),
            Err(e) => {
                log::error!("save failed: {e}");
                notify::send(Notice::SaveFailed(e.to_string())).await;
                None
            }
        }
    } else {
        None
    };
    if outputs.copy {
        // 1. 【截图】【剪贴板比例】把设备比例写入 PNG 文本块，贴图进程才能还原逻辑尺寸
        let clipboard_png = match crate::features::capture_history::png_metadata::with_scale(
            &exported, pin_scale,
        ) {
            Ok(png) => std::borrow::Cow::Owned(png),
            Err(error) => {
                log::error!("【截图】【剪贴板比例】{error}");
                std::borrow::Cow::Borrowed(exported.as_ref())
            }
        };
        match initialize_clipboard().copy_image_to_clipboard(&clipboard_png) {
            Ok(()) => {
                let preview = saved.is_none().then_some(exported.as_ref());
                notify::send(Notice::Copied(saved, preview)).await
            }
            Err(e) => {
                log::error!("copy failed: {e}");
                notify::send(Notice::CopyFailed(e.to_string())).await
            }
        }
    } else if outputs.save
        && let Some(path) = saved
    {
        notify::send(Notice::Saved(path)).await;
    }
}

pub(crate) async fn to_stdout(data: &[u8], binary: bool) {
    if let Err(e) = write_to_stdout(data, binary) {
        log::error!("can't write to stdout: {e}");
        notify::send(Notice::StdoutFailed(e.to_string())).await;
    }
}

/// 【贴图】【外部程序】把 png 写入临时文件并交给 external_command 指定的程序打开，支持 {image} 与 {imagePath} 占位符
fn spawn_external_pin(png: &[u8], command: &str) -> std::io::Result<()> {
    use std::process::{Command, Stdio};
    let file = crate::features::external_actions::launch::temporary_image(
        png,
        &std::env::temp_dir(),
    )?;
    let path = file.path().to_string_lossy().to_string();
    let quoted = crate::features::external_actions::launch::shell_quote(&path);
    let cmd = if command.contains("{image}") || command.contains("{imagePath}") {
        command
            .replace("{image}", &quoted)
            .replace("{imagePath}", &quoted)
    } else {
        format!("{command} {quoted}")
    };
    Command::new("/bin/sh")
        .args(["-c", &cmd])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    file.keep().map_err(|error| error.error)?;
    Ok(())
}
