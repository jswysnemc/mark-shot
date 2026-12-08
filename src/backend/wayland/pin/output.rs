//! 【贴图】【输出生命周期】首次定位只执行一次，之后输出更新不覆盖用户移动与缩放

use super::runtime::{Pin, Shell};
use crate::features::pinned_image::{
    model::PinnedImage,
    placement::{self, Geometry},
};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use wayland_client::{Connection, QueueHandle, protocol::wl_output};

/// 【贴图】【初始缩放】按 bounds 与可选 zoom 设置 image 初始倍率；显式非一倍率保留原缩放，默认适配屏幕九成
pub(super) fn apply_initial_zoom(image: &mut PinnedImage, bounds: (u32, u32), zoom: Option<f32>) {
    match zoom {
        Some(zoom) if zoom.is_finite() && zoom > 0.0 && (zoom - 1.0).abs() > f32::EPSILON => {
            image.scale(zoom);
        }
        _ => {
            image.set_zoom(1.0, (bounds.0 * 9 / 10, bounds.1 * 9 / 10));
        }
    }
}

/// 【贴图】【预期尺寸】按 image、bounds 与可选 zoom 计算初始逻辑宽高，不修改图像状态
fn expected_size(image: &PinnedImage, bounds: (u32, u32), zoom: Option<f32>) -> (u32, u32) {
    let base_w = (image.image.width() as f32 / image.density)
        .round()
        .max(1.0);
    let base_h = (image.image.height() as f32 / image.density)
        .round()
        .max(1.0);
    match zoom {
        Some(zoom) if zoom.is_finite() && zoom > 0.0 && (zoom - 1.0).abs() > f32::EPSILON => {
            let clamped = zoom.clamp(0.1, 6.0);
            (
                (base_w * clamped).round().max(24.0) as u32,
                (base_h * clamped).round().max(24.0) as u32,
            )
        }
        _ => {
            let max_w = bounds.0 * 9 / 10;
            let max_h = bounds.1 * 9 / 10;
            let fit = (max_w as f32 * image.density / image.image.width() as f32)
                .min(max_h as f32 * image.density / image.image.height() as f32)
                .max(0.001);
            let applied = 1.0_f32.clamp(0.1_f32.min(fit), 6.0_f32.min(fit));
            (
                (image.image.width() as f32 / image.density * applied)
                    .round()
                    .max(1.0) as u32,
                (image.image.height() as f32 / image.density * applied)
                    .round()
                    .max(1.0) as u32,
            )
        }
    }
}

/// 【贴图】【输出命中】判断由 initial_position 与 size 构成的矩形是否与 screen 存在有效交集，兼容负坐标与部分越界
fn matches_screen(screen: Geometry, initial_position: (i32, i32), size: (u32, u32)) -> bool {
    let hit = Geometry::new(initial_position, size).intersection(screen);
    hit.width > 0 && hit.height > 0
}

/// 【贴图】【初始坐标】按 screen、size、initial_position 与 preserve_off_edge 计算首次逻辑左上角，确保超大尺寸不触发越界崩溃
fn resolve_initial_position(
    screen: Geometry,
    size: (u32, u32),
    initial_position: Option<(i32, i32)>,
    preserve_off_edge: bool,
) -> (i32, i32) {
    if let Some(position) = initial_position
        && preserve_off_edge
    {
        return position;
    }
    let raw = initial_position.unwrap_or((
        screen
            .left
            .saturating_add((screen.width.saturating_sub(size.0) / 2) as i32),
        screen
            .top
            .saturating_add((screen.height.saturating_sub(size.1) / 2) as i32),
    ));
    let min_x = i64::from(screen.left);
    let max_x = (screen.right() - i64::from(size.0)).max(min_x);
    let min_y = i64::from(screen.top);
    let max_y = (screen.bottom() - i64::from(size.1)).max(min_y);
    (
        i64::from(raw.0)
            .clamp(min_x, max_x)
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        i64::from(raw.1)
            .clamp(min_y, max_y)
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
    )
}

impl OutputHandler for Pin {
    /// 【贴图】【输出状态】返回当前连接的输出状态，不创建新连接
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    /// 【贴图】【新增输出】将 output 完整属性交给首次定位逻辑，conn、qh 用于协议更新
    fn new_output(
        &mut self,
        conn: &Connection,
        qh: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        self.update_output(conn, qh, output);
    }

    /// 【贴图】【输出更新】按 output 的逻辑属性初始化位置，之后只适配目标屏幕变化；qh 用于角色重建
    fn update_output(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        let Some(info) = self.outputs.info(&output) else {
            return;
        };
        let Some((width, height)) = info.logical_size else {
            return;
        };
        if width <= 0 || height <= 0 {
            return;
        }
        let origin = info.logical_position.unwrap_or_default();
        let screen = Geometry::new(origin, (width as u32, height as u32));
        if !self.initialized {
            if let Some(position) = self.initial_position {
                let size = expected_size(
                    &self.image,
                    (width as u32, height as u32),
                    self.initial_zoom,
                );
                if !matches_screen(screen, position, size) {
                    return;
                }
            } else if self.output.as_ref() != Some(&output) {
                return;
            }
            self.bounds = (width as u32, height as u32);
            apply_initial_zoom(&mut self.image, self.bounds, self.initial_zoom);
            let size = self.image.size();
            // 1. 【贴图】【首次放置】新建贴图默认限制在屏幕内，替换已编辑贴图时保留其边缘裁切坐标交给 resize 校验
            self.position = resolve_initial_position(
                screen,
                size,
                self.initial_position.take(),
                self.initial_zoom.is_some(),
            );
            self.initialized = true;
            self.resize(false, qh);
        } else if self.output.as_ref() == Some(&output) {
            self.bounds = (width as u32, height as u32);
            self.resize(false, qh);
        } else if self.drag.is_none() && matches!(self.shell, Shell::Layer(_)) {
            // 2. 【贴图】【跨屏就绪】启动期多输出按任意顺序到达时，按最大相交面积切到真正所属输出
            let screens = self.screens();
            let rects: Vec<_> = screens.iter().map(|item| item.1).collect();
            if placement::best_output(self.geometry(), &rects)
                .is_some_and(|index| self.output.as_ref() != Some(&screens[index].0))
            {
                self.resize(false, qh);
            }
        }
    }

    /// 【贴图】【输出移除】目标输出移除时将图像交给剩余输出；所有输出消失才退出
    fn output_destroyed(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        if self.output.as_ref() == Some(&output)
            || self
                .preview
                .as_ref()
                .is_some_and(|preview| preview.output == output)
        {
            self.preview = None;
            self.drag = None;
            if self.screens().is_empty() {
                self.exit = true;
            } else if matches!(self.shell, Shell::Layer(_)) {
                self.resize(false, qh);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【贴图输出测试】【构造原图】按 width、height 和 density 创建纯色贴图，用于首次定位与缩放验证
    fn sample_image(width: u32, height: u32, density: f32) -> PinnedImage {
        let rgba = vec![255; (width * height * 4) as usize];
        PinnedImage::decode(&crate::utils::encode_rgba(&rgba, width, height), density).unwrap()
    }

    /// 【贴图输出测试】【越界替换】验证部分位于屏幕左边缘外的替换贴图可命中输出并保留原坐标
    #[test]
    fn off_edge_replacement_pin_matches_screen_and_keeps_origin() {
        let screen = Geometry::new((0, 0), (1280, 800));
        let image = sample_image(240, 160, 1.0);
        let size = expected_size(&image, (1280, 800), Some(1.0));
        assert!(matches_screen(screen, (-40, 140), size));
        assert_eq!(
            resolve_initial_position(screen, size, Some((-40, 140)), true),
            (-40, 140)
        );
    }

    /// 【贴图输出测试】【缩放恢复】验证替换贴图按显式缩放恢复显示尺寸，不会重置回一倍
    #[test]
    fn explicit_initial_zoom_restores_scaled_pin_size() {
        let mut image = sample_image(240, 160, 1.0);
        apply_initial_zoom(&mut image, (1280, 800), Some(1.5));
        assert_eq!(image.size(), (360, 240));
        assert_eq!(expected_size(&image, (1280, 800), Some(1.5)), (360, 240));
    }

    /// 【贴图输出测试】【超大防崩】验证图片尺寸大于输出时夹紧不触发范围反转崩溃
    #[test]
    fn oversized_pin_clamp_never_panics() {
        let screen = Geometry::new((100, 50), (800, 600));
        assert_eq!(
            resolve_initial_position(screen, (1200, 900), Some((200, 100)), false),
            (100, 50)
        );
        assert_eq!(
            resolve_initial_position(screen, (1200, 900), None, false),
            (100, 50)
        );
    }
}
