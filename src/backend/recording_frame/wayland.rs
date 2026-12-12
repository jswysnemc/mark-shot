//! 【录制边框】【Wayland 浮层】四个透明输入区域的窄表面锚定到选定输出，不获取键盘焦点

use super::{COLOR, geometry, output};
use crate::backend::wayland::{
    overlay::state::OverlayRunTime,
    utils::shm::{ShmBuffer, create_shm_buffer},
};
use smithay_client_toolkit::{
    compositor::Region,
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerSurface},
    },
};
use std::{
    sync::mpsc::{Receiver, TryRecvError},
    time::Duration,
};
use wayland_client::{Connection, protocol::wl_output::WlOutput};

pub(crate) struct Edge {
    layer: LayerSurface,
    buffer: ShmBuffer,
    attached: bool,
}

impl Edge {
    /// 【录制边框】【配置应答】按 layer 匹配边线，首次配置后提交静态像素，返回是否消费本次事件
    pub(crate) fn configure(&mut self, layer: &LayerSurface) -> bool {
        if &self.layer != layer {
            return false;
        }
        if !self.attached {
            let surface = layer.wl_surface();
            if let Err(error) = self.buffer.buffer.attach_to(surface) {
                log::error!("【录制边框】【缓冲提交】{error}");
            } else {
                surface.damage(0, 0, i32::MAX, i32::MAX);
                layer.commit();
                self.attached = true;
            }
        }
        true
    }
}

/// 【录制边框】【表面创建】在 runtime 的 monitor 上以逻辑坐标 rect 建立窄边线，返回拥有独立缓冲的浮层
fn create(
    runtime: &mut OverlayRunTime,
    monitor: Option<&WlOutput>,
    rect: tiny_skia::IntRect,
) -> crate::AppResult<Edge> {
    let state = &mut runtime.state;
    let layers = state
        .layer_shell
        .as_ref()
        .ok_or("compositor has no layer-shell")?;
    let qh = runtime.event_queue.handle();
    let surface = state.compositor_state.create_surface(&qh);
    let region = Region::new(&state.compositor_state)?;
    surface.set_input_region(Some(region.wl_region()));
    let layer = layers.create_layer_surface(
        &qh,
        surface,
        Layer::Overlay,
        Some("mark-shot-recording-frame"),
        monitor,
    );
    layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    layer.set_exclusive_zone(-1);
    layer.set_anchor(Anchor::TOP | Anchor::LEFT);
    layer.set_margin(rect.top(), 0, 0, rect.left());
    layer.set_size(rect.width(), rect.height());
    let mut buffer = create_shm_buffer(&mut state.pool, rect.width(), rect.height())?;
    buffer.write_pixels(
        &mut state.pool,
        &COLOR.repeat((rect.width() * rect.height()) as usize),
    );
    layer.commit();
    Ok(Edge {
        layer,
        buffer,
        attached: false,
    })
}

/// 【录制边框】【协议循环】按 connection、输出 name、选区 crop 和物理帧 size 显示边线，收到 stop 后返回并释放浮层
pub(super) fn run(
    connection: Connection,
    name: &str,
    crop: [u32; 4],
    size: (u32, u32),
    stop: &Receiver<()>,
) -> crate::AppResult {
    use rustix::event::{PollFd, PollFlags, poll};
    let mut runtime = OverlayRunTime::new(&connection)?;
    let monitor = output(&runtime.state.outputs, name)?;
    let logical = monitor
        .info
        .logical_size()
        .ok_or("missing logical output size")?;
    let monitor = monitor.wl_output.clone().ok_or("missing Wayland output")?;
    for rect in geometry::edges(crop, size, logical) {
        let edge = create(&mut runtime, Some(&monitor), rect)?;
        runtime.state.recording_edges.push(edge);
    }
    // 1. 【录制边框】【事件等待】空闲时仅等待合成器事件，定期检查录制是否结束
    let timeout = rustix::time::Timespec::try_from(Duration::from_millis(80))?;
    while stop.try_recv() == Err(TryRecvError::Empty) {
        runtime.event_queue.dispatch_pending(&mut runtime.state)?;
        connection.flush()?;
        let Some(read) = runtime.event_queue.prepare_read() else {
            continue;
        };
        let fd = read.connection_fd();
        let mut fds = [PollFd::new(&fd, PollFlags::IN)];
        if poll(&mut fds, Some(&timeout))? > 0 {
            read.read()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::wayland::utils::shm_pool::test_server::Server;

    /// 【录制边框测试】【协议配置】使用私有显示服务确认配置前不提交像素，重复配置不重复附着
    #[test]
    fn layer_waits_for_configure_and_attaches_once() {
        let (server, connection) = Server::new();
        let mut runtime = OverlayRunTime::new(&connection).unwrap();
        let edge = create(
            &mut runtime,
            None,
            tiny_skia::IntRect::from_xywh(30, 60, 400, 2).unwrap(),
        )
        .unwrap();
        runtime.state.recording_edges.push(edge);
        runtime.event_queue.roundtrip(&mut runtime.state).unwrap();
        assert!(server.snapshot().attached_buffers.is_empty());
        for _ in 0..2 {
            server.configure_layer();
            runtime.event_queue.roundtrip(&mut runtime.state).unwrap();
            runtime.event_queue.roundtrip(&mut runtime.state).unwrap();
            assert_eq!(server.snapshot().attached_buffers.len(), 1);
        }
    }
}
