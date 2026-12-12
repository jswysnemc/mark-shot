//! 【系统资源】【平台隔离】保留Linux实现并按目标系统选择原生资源

#[cfg(unix)]
mod linux;
#[cfg(unix)]
pub(crate) use linux::*;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub(crate) use windows::*;
