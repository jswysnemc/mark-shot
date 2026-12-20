//! 【截图历史】【入口】完成截图的私有记录与独立历史工作流

mod actions;
mod chrome;
mod clear_dialog;
mod clear_dialog_draw;
mod draw;
pub mod identity;
mod image;
mod input;
mod jobs;
mod layout;
mod list_draw;
mod model;
mod originals;
pub mod png_metadata;
mod preview;
pub(crate) mod region;
use crate::ui::scrollbar;
mod splitter;
mod text;
mod theme;
pub mod transport;
mod widgets;
mod window;

pub use window::run;
#[cfg(unix)]
mod storage;
#[cfg(target_os = "windows")]
#[path = "capture_history/storage/windows.rs"]
mod storage;
pub mod store;

pub use store::{Entry, Store};

/// 【截图历史】【自动记录】按最新设置保存已完成 png，scale 为设备比例、search 为可选搜索文字；失败仅记录错误
pub fn remember(png: &[u8], scale: f32, search: &str) {
    remember_with_original(png, scale, search, None);
}

/// 【截图历史】【原图记录】按 png、scale、search 与 original 保存完成图及可重选的完整原图，返回已保存的记录，失败返回空值
pub fn remember_with_original(
    png: &[u8],
    scale: f32,
    search: &str,
    original: Option<&[u8]>,
) -> Option<Entry> {
    let settings = crate::config::history::current();
    if !settings.enabled {
        return None;
    }
    let result = settings.path().and_then(|path| {
        Store::new(path, settings.byte_limit()).append_with_original(
            png,
            scale,
            if settings.index_annotations {
                search
            } else {
                ""
            },
            settings.limit,
            original,
        )
    });
    match result {
        Ok(entry) => {
            log::info!("【截图历史】【自动记录】已保存 {}", entry.name);
            Some(entry)
        }
        Err(error) => {
            log::error!("【截图历史】【自动记录】保存失败: {error}");
            None
        }
    }
}

#[cfg(test)]
mod tests;
