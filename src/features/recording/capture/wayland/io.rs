//! 【Wayland录制】【非阻塞通信】回退到共享内存后继续使用同一连接，暂时不可读写时交回事件循环

use std::io::ErrorKind;
use wayland_client::{DispatchError, backend::WaylandError};

/// 【Wayland录制】【读写结果】按 result 返回本次操作是否完成，保留断连和协议错误
pub(super) fn progress<T>(result: Result<T, WaylandError>) -> Result<bool, String> {
    match result {
        Ok(_) => Ok(true),
        Err(WaylandError::Io(error))
            if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) =>
        {
            Ok(false)
        }
        Err(error) => Err(error.to_string()),
    }
}

/// 【Wayland录制】【队列分派】检查 result 中的底层连接状态，返回不可恢复的分派错误
pub(super) fn pending(result: Result<usize, DispatchError>) -> Result<(), String> {
    match result {
        Ok(_) => Ok(()),
        Err(DispatchError::Backend(error)) => progress::<()>(Err(error)).map(|_| ()),
        Err(error) => Err(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【Wayland录制测试】【读就绪竞态】无参数，空套接字返回 EAGAIN 后仍可继续分派，断连不能静默忽略
    #[test]
    fn transient_io_allows_the_next_frame_but_disconnect_fails() {
        let (socket, peer) = std::os::unix::net::UnixStream::pair().unwrap();
        let connection = wayland_client::Connection::from_socket(socket).unwrap();
        let read = connection.prepare_read().unwrap().read();
        assert!(!progress(read).unwrap());
        let again = WaylandError::Io(std::io::Error::from_raw_os_error(11));
        pending(Err(DispatchError::Backend(again))).unwrap();
        assert!(progress(connection.flush()).unwrap());
        drop(peer);
        assert!(progress(connection.prepare_read().unwrap().read()).is_err());
    }
}
