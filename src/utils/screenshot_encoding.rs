//! 【截图保存】【文件编码】仅在写入 JPEG XL 文件时转换冻结的 PNG 原件

use std::{borrow::Cow, io, path::Path};
use zune_core::{bit_depth::BitDepth, colorspace::ColorSpace, options::EncoderOptions};

/// 【截图保存】【格式识别】按 path 检查是否指定 JPEG XL 后缀，忽略大小写
pub(crate) fn is_jxl(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("jxl"))
}

/// 【截图保存】【无损转换】按 path 为 png 选择文件编码，返回原始借用或包含透明通道的 JPEG XL 字节
pub(crate) fn for_path<'a>(png: &'a [u8], path: &Path) -> io::Result<Cow<'a, [u8]>> {
    if !is_jxl(path) {
        return Ok(Cow::Borrowed(png));
    }
    let pixels = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(io::Error::other)?
        .into_rgba8();
    let options = EncoderOptions::new(
        pixels.width() as usize,
        pixels.height() as usize,
        ColorSpace::RGBA,
        BitDepth::Eight,
    );
    let mut encoded = Vec::new();
    zune_jpegxl::JxlSimpleEncoder::new(pixels.as_raw(), options)
        .encode(&mut encoded)
        .map_err(|error| io::Error::other(format!("JPEG XL: {error:?}")))?;
    Ok(Cow::Owned(encoded))
}
