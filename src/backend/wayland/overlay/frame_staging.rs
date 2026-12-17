//! 【截图覆盖层】【原生帧】最多两个前景缓冲，活动帧只读，透明整页及释放后的备用页按需归还

use super::frame_pixels::FramePixels;
use super::{WaylandOverlay, state, state::OverlayState};
use crate::{
    AppResult,
    backend::wayland::utils::{shm::create_shm_buffer, surface::SurfaceData},
    image_source::ImageSource,
    types::{DamageRect, OverlayEvent},
};
use smithay_client_toolkit::compositor::FrameCallbackData;
use std::time::Instant;
wayland_client::delegate_noop!(state::OverlayState: ignore crate::backend::wayland::activation::XdgActivationV1);

/// 【截图覆盖层】【可写检查】按surface返回是否有已释放缓冲或尚可创建第二缓冲，不把帧回调视为释放
pub(crate) fn has_writable_buffer(surface: &SurfaceData) -> bool {
    surface
        .shm_buffer
        .as_ref()
        .is_none_or(|buffer| !buffer.active())
        || surface
            .spare_buffer
            .as_ref()
            .is_none_or(|buffer| !buffer.active())
}

/// 【截图覆盖层】【释放进度】按state处理服务端释放；reclaim仅允许透明模式回收备用页，唤醒等待槽位的输出，无返回值
pub(super) fn released(state: &mut state::OverlayState, reclaim: bool) {
    let now = Instant::now();
    for (&monitor, surface) in &mut state.surfaces {
        if (reclaim || surface.buffer_history.due(now))
            && let Some(spare) = &mut surface.spare_buffer
            && !spare.active()
        {
            // 1. 回收空闲备用槽位的完整共享页并保留缓冲对象，无密封 mmap 映射会自动跟随新分配页
            spare.reclaim(&mut state.pool);
            surface.buffer_history.reclaimed(spare.reclaimed());
        }
        if surface.waiting_release && surface.frame_sent.is_none() && has_writable_buffer(surface) {
            surface.waiting_release = false;
            state.events.push_back(OverlayEvent::FrameDone {
                monitor_idx: monitor,
            });
        }
    }
}

/// 【截图覆盖层】【空闲等待】按 state 返回最早可回收备用帧的剩余时间，活动槽位等待真实释放事件，避免零期限轮询
pub(super) fn idle_timeout(state: &OverlayState) -> Option<std::time::Duration> {
    let now = Instant::now();
    state
        .surfaces
        .values()
        .filter(|surface| {
            surface
                .spare_buffer
                .as_ref()
                .is_some_and(|spare| !spare.active() && !spare.reclaimed())
        })
        .filter_map(|surface| surface.buffer_history.timeout(now))
        .min()
}

impl WaylandOverlay {
    /// 【截图覆盖层】【像素交付】按monitor_idx、pixels、background和damage写入已释放槽位，返回协议结果；局部帧继承最新完整内容
    pub(super) fn stage_pixels(
        &mut self,
        monitor_idx: usize,
        pixels: &[u8],
        background: Option<&ImageSource>,
        damage: Option<DamageRect>,
    ) -> AppResult {
        self.stage_with_pixels(
            monitor_idx,
            FramePixels::Borrowed(pixels),
            background,
            damage,
        )
    }

    /// 【截图覆盖层】【统一像素交付】按monitor_idx、pixels、background和damage写入可用槽位，返回协议结果；场景帧支持多个互不重叠的损坏矩形
    pub(super) fn stage_with_pixels(
        &mut self,
        monitor_idx: usize,
        mut pixels: FramePixels<'_>,
        background: Option<&ImageSource>,
        damage: Option<DamageRect>,
    ) -> AppResult {
        let runtime = &mut self.runtime;
        let qh = runtime.event_queue.handle();
        let surface = runtime
            .state
            .surfaces
            .get_mut(&monitor_idx)
            .ok_or("surface not found")?;
        let size = surface.buffer_size();
        let length = size.0 as usize * size.1 as usize * 4;
        if pixels.len() != length {
            return Err("the native frame does not match the configured buffer".into());
        }
        let full_rect = (0, 0, size.0, size.1);
        let explicit: Vec<DamageRect> = pixels.scene_damage_rects().to_vec();
        // 1. 【截图覆盖层】【损坏归一】显式清单优先；覆盖整屏的矩形直接退化为完整帧
        let (full, rects): (bool, Vec<DamageRect>) = if !explicit.is_empty() {
            if explicit.contains(&full_rect) {
                (true, Vec::new())
            } else {
                (false, explicit)
            }
        } else {
            match damage {
                Some(area) if area != full_rect => (false, vec![area]),
                _ => (true, Vec::new()),
            }
        };
        let write_damage = if full {
            None
        } else {
            union_damage(&rects).or(Some(full_rect))
        };
        let current = surface
            .shm_buffer
            .as_ref()
            .ok_or("SHM buffer is not configured yet")?;
        let pool = &mut runtime.state.pool;
        // 2. 【截图覆盖层】【服务端隔离】当前缓冲活动时只修改空闲备用槽位，完整帧直接覆盖，局部帧先复制最新可读内容
        let swapped = current.active();
        if swapped {
            if surface
                .spare_buffer
                .as_ref()
                .is_some_and(|buffer| buffer.active())
            {
                return Err("both native frame buffers are still active".into());
            }
            let fresh = surface.spare_buffer.is_none();
            let mut spare = match surface.spare_buffer.take() {
                Some(buffer) => buffer,
                None => create_shm_buffer(pool, size.0, size.1)?,
            };
            if !full {
                if fresh {
                    spare.copy_from(pool, current)?;
                } else {
                    let missing = surface.buffer_history.missing.as_deref();
                    spare.copy_region(pool, current, missing)?;
                }
            }
            let old = surface.shm_buffer.replace(spare).unwrap();
            surface.spare_buffer = Some(old);
        }
        let buffer = surface.shm_buffer.as_mut().unwrap();
        // 3. 【截图覆盖层】【局部合成】场景帧按清单逐矩形合成；其他批次沿用单矩形路径
        buffer.write(pool, |native| {
            if let Some(background) = background {
                pixels.write_composited_to(native, background, size, write_damage)?;
            } else {
                pixels.write_to(native, size, write_damage)?;
            }
            Ok(())
        })?;
        surface.buffer_history.changed(
            (!rects.is_empty()).then_some(rects.as_slice()),
            full,
            swapped,
            Instant::now(),
        );
        // 4. 【截图覆盖层】【活动登记】通过槽位接口附着并保持所有权，只有wl_buffer.release允许后续修改或回收
        buffer.buffer.attach_to(&surface.surface)?;
        if full {
            surface
                .surface
                .damage_buffer(0, 0, size.0 as i32, size.1 as i32);
        } else {
            for &(x, y, width, height) in &rects {
                surface
                    .surface
                    .damage_buffer(x as i32, y as i32, width as i32, height as i32);
            }
        }
        surface
            .surface
            .frame(&qh, FrameCallbackData(surface.surface.clone()));
        surface.frame_sent = Some(Instant::now());
        surface.waiting_release = true;
        surface.surface.commit();
        surface.bootstrap_buffer = None;
        crate::backend::wayland::activation::activate(&runtime.globals, &qh, &surface.surface);
        Ok(())
    }
}

/// 【截图覆盖层】【矩形并集】按物理损坏矩形列表返回包围盒，空列表返回空值
pub(super) fn union_damage(rects: &[DamageRect]) -> Option<DamageRect> {
    let mut iter = rects.iter().copied();
    let (x, y, w, h) = iter.next()?;
    let (mut left, mut top) = (x, y);
    let (mut right, mut bottom) = (x.saturating_add(w), y.saturating_add(h));
    for (x, y, w, h) in iter {
        left = left.min(x);
        top = top.min(y);
        right = right.max(x.saturating_add(w));
        bottom = bottom.max(y.saturating_add(h));
    }
    Some((left, top, right - left, bottom - top))
}
