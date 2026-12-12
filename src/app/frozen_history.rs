//! 【历史截图】【冻结背景】使用历史像素创建截图会话，保留重新框选、标注和原图裁切能力

use super::{Launch, capture_setup::Desktop, history_source, init};
use crate::{
    AppResult,
    backend::{ScreenOverlay, output_selection},
    editor::file_canvas::FileCanvas,
    features::{
        capture_history::region,
        pinned_image::{actions, transport},
    },
    types::{Capture, Placement, frozen_pixmap::FrozenPixmap},
};
use tiny_skia::{IntRect, Pixmap, PixmapPaint, Transform};

#[cfg(test)]
mod tests;

pub(super) struct Source {
    background: Pixmap,
    selection: Option<IntRect>,
    pin: Option<String>,
}

impl Source {
    /// 【历史截图】【入口分流】按 launch 读取已验证的重选快照或贴图配对原件，普通截图及缺失原件的贴图返回空值
    pub(super) fn load(launch: &Launch) -> AppResult<Option<Self>> {
        if !launch.reselect {
            return Ok(None);
        }
        let path = launch.image.as_ref().ok_or("missing history snapshot")?;
        if !launch.windowless {
            return Ok(Some(Self {
                background: Pixmap::load_png(path)?,
                selection: None,
                pin: None,
            }));
        }
        let Some(name) = transport::history_name() else {
            return Ok(None);
        };
        let Some(original) = region::original(&name) else {
            return Ok(None);
        };
        let image = Pixmap::load_png(path)?;
        Ok(Self::restore(&original, image, name))
    }

    /// 【贴图编辑】【原位恢复】将贴图 image 放回 name 对应的 original，返回带原选区的背景；不把旋转过的图像拉伸到旧框
    fn restore(original: &[u8], image: Pixmap, name: String) -> Option<Self> {
        let mut background = Pixmap::decode_png(original).ok()?;
        let size = (background.width(), background.height());
        let selection = region::read(original, size).or_else(|| {
            (size == (image.width(), image.height())).then_some(())?;
            IntRect::from_xywh(0, 0, size.0, size.1)
        })?;
        let ratio = (image.width() as f64 * selection.height() as f64)
            / (image.height() as f64 * selection.width() as f64);
        if (ratio - 1.0).abs() > 0.02 {
            return None;
        }
        let transform = Transform::from_scale(
            selection.width() as f32 / image.width() as f32,
            selection.height() as f32 / image.height() as f32,
        )
        .post_translate(selection.x() as f32, selection.y() as f32);
        background.draw_pixmap(
            0,
            0,
            image.as_ref(),
            &PixmapPaint::default(),
            transform,
            None,
        );
        Some(Self {
            background,
            selection: Some(selection),
            pin: Some(name),
        })
    }

    /// 【历史截图】【显示布局】根据 overlay 当前显示器选择原生像素布局，返回冻结桌面，分辨率变化时等比适配并保留原图
    pub(super) fn prepare(self, overlay: &mut dyn ScreenOverlay) -> AppResult<Desktop> {
        let active = overlay.active_output();
        let outputs = overlay.discovered_outputs();
        let placements = init::build_placements(outputs, overlay.hidpi());
        let preferred = self
            .pin
            .as_ref()
            .and_then(|_| actions::handoff_from_env().position)
            .and_then(|pos| output_selection::containing_point(outputs, pos))
            .or(active)
            .filter(|&i| i < placements.len())
            .unwrap_or(0);
        self.layout(placements, preferred)
    }

    /// 【历史截图】【画布映射】以 placements 和首选屏 preferred 生成可交付的画布及逻辑选区，缺少显示器时返回错误
    fn layout(self, placements: Vec<Placement>, preferred: usize) -> AppResult<Desktop> {
        let size = (self.background.width(), self.background.height());
        let mut desktop = Desktop {
            pin: self.pin,
            ..Default::default()
        };
        // 1. 【历史截图】【原尺寸显示】优先使用当前屏，尺寸匹配时直接交付原始截图像素
        let exact = std::iter::once(preferred)
            .chain(0..placements.len())
            .find(|&i| placements.get(i).is_some_and(|p| p.px_size() == size));
        if let Some(index) = exact {
            let placement = &placements[index];
            desktop.selection = self.selection.and_then(|area| {
                history_source::logical(area, placement.offset(), placement.scale)
            });
            desktop.captures.push(Capture {
                pixmap: FrozenPixmap::cached(self.background),
                scale: placement.scale,
            });
            desktop.placements.push(placement.clone());
            desktop.targets.push(index);
            return Ok(desktop);
        }
        // 2. 【历史截图】【多屏还原】同倍率连续工作区按全图坐标拆回各屏，保留负坐标和跨屏框选
        if let Some((origin, scale, parts)) = split(&placements, size) {
            desktop.selection = self
                .selection
                .and_then(|area| history_source::logical(area, origin, scale));
            for (index, part) in parts.into_iter().enumerate() {
                let pixels = self
                    .background
                    .clone_rect(part)
                    .ok_or("invalid history output bounds")?;
                desktop.captures.push(Capture {
                    pixmap: FrozenPixmap::cached(pixels),
                    scale,
                });
                desktop.targets.push(index);
            }
            desktop.placements = placements;
            return Ok(desktop);
        }
        // 3. 【历史截图】【异屏适配】仅生成覆盖层预览，导出始终从原始像素裁切，不创建图片窗口
        let placement = placements.get(preferred).ok_or("missing history display")?;
        let bounds = crate::utils::get_full_workspace_rect(std::slice::from_ref(placement))
            .ok_or("invalid history display")?;
        let file = FileCanvas::new(self.background, bounds).ok_or("invalid history viewport")?;
        let origin = (file.viewport.left(), file.viewport.top());
        desktop.selection = self.selection.and_then(|area| {
            history_source::logical(area, origin, size.0 as f32 / file.viewport.width())
        });
        let pixmap = super::file_canvas_theme::preview(
            &file,
            placement,
            crate::theme::Mode::current(),
            true,
        )
        .ok_or("cannot allocate history preview")?;
        desktop.captures.push(Capture {
            pixmap,
            scale: placement.scale,
        });
        desktop.placements.push(placement.clone());
        desktop.targets.push(preferred);
        desktop.file = Some(file);
        Ok(desktop)
    }
}

/// 【历史截图】【分屏范围】按 placements 和原图 size 返回工作区原点、比例及每屏像素范围，不匹配时返回空值
fn split(placements: &[Placement], size: (u32, u32)) -> Option<((f32, f32), f32, Vec<IntRect>)> {
    let scale = placements.first()?.scale;
    if placements.len() < 2 || placements.iter().any(|p| p.scale != scale) {
        return None;
    }
    let workspace = crate::utils::get_full_workspace_rect(placements)?;
    let origin = (workspace.left(), workspace.top());
    let map = |rect| crate::renderer::pixel_bounds::map(rect, origin, scale.into());
    let full = map(workspace)?;
    if (full.width(), full.height()) != size {
        return None;
    }
    let parts = placements
        .iter()
        .map(|p| {
            let area = map(crate::utils::get_full_workspace_rect(
                std::slice::from_ref(p),
            )?)?;
            ((area.width(), area.height()) == p.px_size()).then_some(area)
        })
        .collect::<Option<Vec<_>>>()?;
    Some((origin, scale, parts))
}
