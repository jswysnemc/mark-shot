//! 【录制边框】【窗口生命周期】独立处理平台事件，录制暂停时保留边框，退出时同步回收

mod geometry;
#[cfg(target_os = "linux")]
pub(crate) mod wayland;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "linux")]
mod x11;

use std::{
    sync::mpsc::{self, Receiver, Sender},
    thread::{self, JoinHandle},
};

const COLOR: [u8; 4] = [242, 64, 64, 255];

pub(crate) struct Frame {
    stop: Sender<()>,
    worker: Option<JoinHandle<()>>,
}

impl Frame {
    /// 【录制边框】【启动提示】按输出名 display、可选物理选区 crop 和帧尺寸 size 启动边框，整屏或启动失败时返回空值
    pub(crate) fn start(display: &str, crop: Option<[u32; 4]>, size: (u32, u32)) -> Option<Self> {
        let crop = crop?;
        if crop == [0, 0, size.0 & !1, size.1 & !1] {
            return None;
        }
        let display = display.to_owned();
        let (stop, receive) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("recording-frame".into())
            .spawn(move || {
                if let Err(error) = run(&display, crop, size, &receive) {
                    log::error!("【录制边框】【显示失败】{error}");
                }
            })
            .inspect_err(|error| log::error!("【录制边框】【线程启动】{error}"))
            .ok()?;
        Some(Self {
            stop,
            worker: Some(worker),
        })
    }
}

impl Drop for Frame {
    /// 【录制边框】【会话退出】停止平台事件处理并等待窗口销毁，无参数和返回值
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// 【录制边框】【平台分派】按输出 display、物理选区 crop 和帧尺寸 size 创建穿透式边框，收到 stop 后返回平台结果
fn run(display: &str, crop: [u32; 4], size: (u32, u32), stop: &Receiver<()>) -> crate::AppResult {
    #[cfg(target_os = "linux")]
    {
        use crate::backend::session::Session;
        match Session::connect_to_env()? {
            Session::X11(server) => x11::run(server, display, crop, size, stop),
            Session::Wayland(connection) => wayland::run(connection, display, crop, size, stop),
        }
    }
    #[cfg(target_os = "windows")]
    windows::run(display, crop, size, stop)
}

/// 【录制边框】【输出匹配】按 name 在 outputs 中查找录制使用的同名输出，空名称默认第一个，显示器移除时返回错误
#[cfg(target_os = "linux")]
fn output<'a>(
    outputs: &'a [crate::types::Output],
    name: &str,
) -> crate::AppResult<&'a crate::types::Output> {
    outputs
        .iter()
        .enumerate()
        .find(|(index, output)| {
            name.is_empty() || crate::backend::output_selection::name(output, *index) == name
        })
        .map(|(_, output)| output)
        .ok_or_else(|| "recording display removed".into())
}
