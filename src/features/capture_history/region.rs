//! 【截图历史】【原选区】只在私有原图的结束块前保存原图像素坐标，不修改完成图

use super::{Store, png_metadata};
use tiny_skia::IntRect;

const KIND: &[u8; 4] = b"msRC";
const CHUNK: usize = 28;
const END: usize = 12;

/// 【截图历史】【配对读取】按合法记录名 name 读取当前历史目录中的完整原图，记录缺失或校验失败时返回空值
pub(crate) fn original(name: &str) -> Option<Vec<u8>> {
    let settings = crate::config::history::current();
    Store::new(settings.path().ok()?, settings.byte_limit())
        .read_original(name)
        .ok()
        .map(|(png, _)| png)
}

/// 【截图历史】【选区块定位】按 png 检查结束块前的固定长度私有块，返回通过校验的起点和坐标数据
fn block(png: &[u8]) -> Option<(usize, &[u8])> {
    let offset = png.len().checked_sub(END + CHUNK)?;
    let bytes = &png[offset..offset + CHUNK];
    if bytes[..4] != 16u32.to_be_bytes()
        || &bytes[4..8] != KIND
        || crc32fast::hash(&bytes[4..24]).to_be_bytes() != bytes[24..]
    {
        return None;
    }
    Some((offset, &bytes[8..24]))
}

/// 【截图历史】【选区写入】把原图范围 rect 写入已编码的 png，覆盖旧范围，返回保持原像素的 PNG
pub(crate) fn attach(mut png: Vec<u8>, rect: IntRect) -> Vec<u8> {
    let Some(end) = png.len().checked_sub(END) else {
        return png;
    };
    let mut data = [0; 16];
    for (dest, value) in data.as_chunks_mut::<4>().0.iter_mut().zip([
        rect.left(),
        rect.top(),
        rect.right(),
        rect.bottom(),
    ]) {
        dest.copy_from_slice(&value.to_be_bytes());
    }
    let tail: [u8; END] = png[end..].try_into().unwrap();
    png.truncate(block(&png).map_or(end, |(start, _)| start));
    png_metadata::chunk(&mut png, KIND, &data);
    png.extend_from_slice(&tail);
    png
}

/// 【截图历史】【选区读取】按完整 png 和原图 size 返回有效像素矩形，旧记录和越界坐标返回空值
pub(crate) fn read(png: &[u8], size: (u32, u32)) -> Option<IntRect> {
    let (_, data) = block(png)?;
    let mut values = data
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(i32::from_be_bytes);
    let rect = IntRect::from_ltrb(
        values.next()?,
        values.next()?,
        values.next()?,
        values.next()?,
    )?;
    let bounds = IntRect::from_xywh(0, 0, size.0, size.1)?;
    (bounds.intersect(&rect) == Some(rect)).then_some(rect)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【截图历史测试】【选区关联】验证写入、重复重选、成对存储以及对完成图和旧记录的隔离
    #[test]
    fn paired_png_round_trip_keeps_only_the_latest_region() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::new(directory.path(), 1024 * 1024);
        let original = super::super::tests::png(320, 180);
        let crop = super::super::tests::png(80, 60);
        let region = IntRect::from_xywh(22, 15, 80, 60).unwrap();
        let length = original.len();
        assert_eq!(read(&original, (320, 180)), None);
        let original = attach(original, IntRect::from_xywh(0, 0, 10, 10).unwrap());
        let original = attach(original, region);
        assert_eq!(original.len(), length + CHUNK);
        let entry = store
            .append_with_original(&crop, 1.5, "", 10, Some(&original))
            .unwrap();
        let (png, _) = store.read_original(&entry.name).unwrap();
        assert_eq!(read(&png, (320, 180)), Some(region));
        assert_eq!(read(&png, (100, 50)), None);
        assert_eq!(read(&store.read(&entry.name).unwrap().0, (320, 180)), None);
    }
}
