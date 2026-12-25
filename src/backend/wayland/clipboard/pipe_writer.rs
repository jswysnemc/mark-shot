//! 【图片剪贴板】【管道写入】等待接收端可写，持续阻塞时释放传输线程和文件

use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fs::{OFlags, fcntl_getfl, fcntl_setfl},
};
use std::{
    fs::File,
    io::{self, Write},
    os::fd::OwnedFd,
    time::{Duration, Instant},
};

pub(super) struct PipeWriter {
    file: File,
    timeout: Duration,
}

impl PipeWriter {
    /// 【图片剪贴板】【管道设置】按 fd 和 timeout 创建非阻塞写入器，返回描述符或设置错误
    pub(super) fn new(fd: OwnedFd, timeout: Duration) -> io::Result<Self> {
        fcntl_setfl(&fd, fcntl_getfl(&fd)? | OFlags::NONBLOCK)?;
        Ok(Self {
            file: fd.into(),
            timeout,
        })
    }
}

impl Write for PipeWriter {
    /// 【图片剪贴板】【写入进度】按 bytes 写入可用空间，返回字节数或错误；期限只计算本次无进展的等待
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let deadline = Instant::now() + self.timeout;
        loop {
            match self.file.write(bytes) {
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                result => return result,
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(io::ErrorKind::TimedOut.into());
            }
            let timeout = Timespec {
                tv_sec: remaining.as_secs() as _,
                tv_nsec: remaining.subsec_nanos().into(),
            };
            match poll(
                &mut [PollFd::new(&self.file, PollFlags::OUT)],
                Some(&timeout),
            ) {
                Ok(0) => return Err(io::ErrorKind::TimedOut.into()),
                Ok(_) | Err(rustix::io::Errno::INTR) => {}
                Err(error) => return Err(error.into()),
            }
        }
    }

    /// 【图片剪贴板】【刷新描述符】无参数，返回底层刷新结果
    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【图片剪贴板测试】【接收停止】无参数，接收端保持打开且不读时大额写入超时，无返回值
    #[test]
    fn a_reader_that_stops_consuming_cannot_hold_the_worker_open() {
        let (_read, write) = nix::unistd::pipe().unwrap();
        let mut pipe = PipeWriter::new(write, Duration::from_millis(20)).unwrap();
        let error = pipe.write_all(&vec![0; 2_000_000]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    }
}
