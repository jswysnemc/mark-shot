//! 【图片剪贴板】【交接收尾】管理独立传输，保证取消选区后已接收的请求仍能完成

use std::{io, thread::JoinHandle};

#[derive(Default)]
pub(super) struct Transfers(Vec<JoinHandle<()>>);

impl Transfers {
    /// 【图片剪贴板】【传输启动】按 send 启动独立传输并回收已结束任务，无返回值
    pub(super) fn start(&mut self, send: impl FnOnce() -> io::Result<()> + Send + 'static) {
        self.0.retain(|worker| !worker.is_finished());
        if self.0.len() >= super::transfer::MAX_TRANSFERS {
            log::error!("【图片剪贴板】【发送启动】并发传输已达到上限");
            return;
        }
        match std::thread::Builder::new()
            .name("clipboard-send".into())
            .spawn(move || {
                if let Err(error) = send() {
                    log::info!("【图片剪贴板】【发送结束】{error}");
                }
            }) {
            Ok(worker) => self.0.push(worker),
            Err(error) => log::error!("【图片剪贴板】【发送启动】{error}"),
        }
    }

    /// 【图片剪贴板】【等待结束】无参数，等待有期限的传输退出，无返回值
    pub(super) fn finish(self) {
        for worker in self.0 {
            if worker.join().is_err() {
                log::error!("【图片剪贴板】【发送结束】传输线程异常退出");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::wayland::clipboard::{image_formats, image_source::ImageSource};
    use std::{fs::File, io::Read, sync::mpsc};

    /// 【图片剪贴板测试】【选择权接管】无参数，让大图传输开始后接管选区，验证收尾等待及输出字节，无返回值
    #[test]
    fn finishing_after_takeover_keeps_a_pending_transfer_alive() {
        let directory = tempfile::tempdir().unwrap();
        let data: Vec<_> = (0..2_000_000).map(|index| (index % 251) as u8).collect();
        let image = ImageSource::receive(data.as_slice(), directory.path()).unwrap();
        let (read, write) = nix::unistd::pipe().unwrap();
        let mut transfers = Transfers::default();
        transfers.start(move || image.send_fd(write, image_formats::PNG));
        let (finished, observed) = mpsc::channel();
        let closer = std::thread::spawn(move || {
            transfers.finish();
            finished.send(()).unwrap();
        });
        assert!(
            observed
                .recv_timeout(std::time::Duration::from_millis(20))
                .is_err()
        );
        let mut received = Vec::new();
        File::from(read).read_to_end(&mut received).unwrap();
        closer.join().unwrap();
        assert_eq!(received, data);
    }
}
