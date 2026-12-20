//! 【DMA-BUF】【像素读回】通过 GBM 导入并映射图形缓冲，向 CPU 交付紧密排列的原始像素

use pipewire::spa::{self, buffer::Data, param::video::VideoInfoRaw};
use std::{
    ffi::c_void,
    fs::OpenOptions,
    os::{
        fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd, RawFd},
        raw::{c_int, c_uint},
    },
    path::{Path, PathBuf},
    ptr,
};

const GBM_BO_IMPORT_FD_MODIFIER: c_uint = 0x5504;
const GBM_BO_TRANSFER_READ: c_uint = 1;
#[cfg(test)]
const GBM_BO_TRANSFER_READ_WRITE: c_uint = 3;
#[cfg(test)]
const GBM_BO_USE_LINEAR: c_uint = 1 << 4;
#[cfg(test)]
const GBM_BO_USE_WRITE: c_uint = 1 << 3;
const MAX_PLANES: usize = 4;

type GbmDevice = c_void;
type GbmBo = c_void;
type CreateDevice = unsafe extern "C" fn(c_int) -> *mut GbmDevice;
type DestroyDevice = unsafe extern "C" fn(*mut GbmDevice);
type ImportBo = unsafe extern "C" fn(*mut GbmDevice, c_uint, *mut c_void, c_uint) -> *mut GbmBo;
#[cfg(test)]
type CreateBo = unsafe extern "C" fn(*mut GbmDevice, c_uint, c_uint, c_uint, c_uint) -> *mut GbmBo;
type DestroyBo = unsafe extern "C" fn(*mut GbmBo);
#[cfg(test)]
type GetBoFd = unsafe extern "C" fn(*mut GbmBo) -> c_int;
#[cfg(test)]
type GetBoStride = unsafe extern "C" fn(*mut GbmBo) -> c_uint;
type MapBo = unsafe extern "C" fn(
    *mut GbmBo,
    c_uint,
    c_uint,
    c_uint,
    c_uint,
    c_uint,
    *mut c_uint,
    *mut *mut c_void,
) -> *mut c_void;
type UnmapBo = unsafe extern "C" fn(*mut GbmBo, *mut c_void);

struct Api {
    _library: libloading::Library,
    create_device: CreateDevice,
    destroy_device: DestroyDevice,
    import_bo: ImportBo,
    #[cfg(test)]
    create_bo: CreateBo,
    destroy_bo: DestroyBo,
    #[cfg(test)]
    get_bo_fd: GetBoFd,
    #[cfg(test)]
    get_bo_stride: GetBoStride,
    map_bo: MapBo,
    unmap_bo: UnmapBo,
}

impl Api {
    /// 【DMA-BUF】【加载接口】打开系统 GBM 库并解析导入、映射及销毁函数，返回动态接口表
    fn load() -> Result<Self, String> {
        let library = unsafe { libloading::Library::new("libgbm.so.1") }
            .map_err(|error| format!("cannot load libgbm.so.1: {error}"))?;
        macro_rules! symbol {
            ($name:literal, $ty:ty) => {
                *unsafe { library.get::<$ty>(concat!($name, "\0").as_bytes()) }
                    .map_err(|error| format!("cannot load GBM symbol {}: {error}", $name))?
            };
        }
        Ok(Self {
            create_device: symbol!("gbm_create_device", CreateDevice),
            destroy_device: symbol!("gbm_device_destroy", DestroyDevice),
            import_bo: symbol!("gbm_bo_import", ImportBo),
            #[cfg(test)]
            create_bo: symbol!("gbm_bo_create", CreateBo),
            destroy_bo: symbol!("gbm_bo_destroy", DestroyBo),
            #[cfg(test)]
            get_bo_fd: symbol!("gbm_bo_get_fd", GetBoFd),
            #[cfg(test)]
            get_bo_stride: symbol!("gbm_bo_get_stride", GetBoStride),
            map_bo: symbol!("gbm_bo_map", MapBo),
            unmap_bo: symbol!("gbm_bo_unmap", UnmapBo),
            _library: library,
        })
    }
}

struct Device<'a> {
    api: &'a Api,
    ptr: *mut GbmDevice,
    _fd: OwnedFd,
}

impl Drop for Device<'_> {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe { (self.api.destroy_device)(self.ptr) };
        }
    }
}

struct Buffer<'a> {
    api: &'a Api,
    ptr: *mut GbmBo,
}

impl Drop for Buffer<'_> {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe { (self.api.destroy_bo)(self.ptr) };
        }
    }
}

#[repr(C)]
struct ImportFdModifier {
    width: u32,
    height: u32,
    format: u32,
    num_fds: u32,
    fds: [c_int; MAX_PLANES],
    strides: [c_int; MAX_PLANES],
    offsets: [c_int; MAX_PLANES],
    modifier: u64,
}

pub(crate) struct ReadbackFrame {
    pub bytes: Vec<u8>,
    pub stride: i32,
}

/// 【DMA-BUF】【帧读回】按协商格式导入 DMA-BUF 并通过 GBM 映射，返回紧密排列的原始像素
pub(crate) fn read(data: &mut Data, format: &VideoInfoRaw) -> Result<ReadbackFrame, String> {
    use spa::{buffer::DataType, param::video::VideoFormat};
    if data.type_() != DataType::DmaBuf {
        return Err("PipeWire buffer is not a DMA-BUF".into());
    }
    let (width, height) = (format.size().width, format.size().height);
    let drm_format = match format.format() {
        VideoFormat::BGRx => u32::from_le_bytes(*b"XR24"),
        VideoFormat::BGRA => u32::from_le_bytes(*b"AR24"),
        VideoFormat::RGBx => u32::from_le_bytes(*b"XB24"),
        VideoFormat::RGBA => u32::from_le_bytes(*b"AB24"),
        other => return Err(format!("unsupported DMA-BUF video format {other:?}")),
    };
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > 33554432 {
        return Err("DMA-BUF frame exceeds pixel budget".into());
    }
    let raw = data.as_raw();
    if raw.fd < 0 {
        return Err("DMA-BUF has no valid file descriptor".into());
    }
    let chunk = data.chunk();
    let row_bytes = u64::from(width) * 4;
    let stride = i64::from(chunk.stride());
    if stride == 0 || stride.unsigned_abs() < row_bytes {
        return Err("DMA-BUF stride is shorter than a visible row".into());
    }
    let span = u64::from(height - 1)
        .checked_mul(stride.unsigned_abs())
        .and_then(|value| value.checked_add(row_bytes))
        .ok_or("DMA-BUF frame span overflow")?;
    let plane_offset = u64::from(raw.mapoffset)
        .checked_add(u64::from(chunk.offset()))
        .ok_or("DMA-BUF plane offset overflow")?;
    if span > u64::from(chunk.size())
        || (raw.maxsize != 0
            && plane_offset
                .checked_add(span)
                .is_none_or(|end| end > u64::from(raw.maxsize)))
    {
        return Err("DMA-BUF chunk exceeds the advertised mapping".into());
    }
    let api = Api::load()?;
    let nodes = render_nodes();
    let mut last_error = "no usable DRM render node".to_owned();
    for node in nodes {
        match import_and_map(
            &api,
            &node,
            raw.fd as RawFd,
            width,
            height,
            stride,
            plane_offset,
            format.modifier(),
            drm_format,
        ) {
            Ok(frame) => return Ok(frame),
            Err(error) => last_error = format!("{}: {error}", node.display()),
        }
    }
    Err(format!("cannot import DMA-BUF through GBM: {last_error}"))
}

/// 【DMA-BUF】【设备遍历】按设备节点排序返回 render 节点，导入失败时继续尝试另一块 GPU
fn render_nodes() -> Vec<PathBuf> {
    let mut nodes: Vec<_> = std::fs::read_dir("/dev/dri")
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("renderD"))
        })
        .collect();
    nodes.sort();
    nodes
}

/// 【DMA-BUF】【设备导入】在单个 render 节点上创建 GBM 设备、导入缓冲并复制映射像素
fn import_and_map(
    api: &Api,
    node: &Path,
    fd: RawFd,
    width: u32,
    height: u32,
    source_stride: i64,
    plane_offset: u64,
    modifier: u64,
    drm_format: u32,
) -> Result<ReadbackFrame, String> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(node)
        .or_else(|_| OpenOptions::new().read(true).open(node))
        .map_err(|error| format!("cannot open render node: {error}"))?;
    let device_fd = unsafe { OwnedFd::from_raw_fd(file.into_raw_fd()) };
    let device_ptr = unsafe { (api.create_device)(device_fd.as_raw_fd()) };
    if device_ptr.is_null() {
        return Err("gbm_create_device failed".into());
    }
    let device = Device {
        api,
        ptr: device_ptr,
        _fd: device_fd,
    };
    let mut imported = ImportFdModifier {
        width,
        height,
        format: drm_format,
        num_fds: 1,
        fds: [fd, 0, 0, 0],
        strides: [
            c_int::try_from(source_stride.unsigned_abs())
                .map_err(|_| "DMA-BUF stride exceeds i32")?,
            0,
            0,
            0,
        ],
        offsets: [
            i32::try_from(plane_offset).map_err(|_| "DMA-BUF plane offset exceeds i32")?,
            0,
            0,
            0,
        ],
        modifier,
    };
    let bo_ptr = unsafe {
        (api.import_bo)(
            device.ptr,
            GBM_BO_IMPORT_FD_MODIFIER,
            (&mut imported as *mut ImportFdModifier).cast::<c_void>(),
            0,
        )
    };
    if bo_ptr.is_null() {
        return Err("gbm_bo_import failed".into());
    }
    let buffer = Buffer { api, ptr: bo_ptr };
    map_buffer(api, &buffer, width, height, source_stride)
}

/// 【DMA-BUF】【缓冲映射】读取 GBM staging 映射并按 PipeWire 行方向复制紧密行数据
fn map_buffer(
    api: &Api,
    buffer: &Buffer<'_>,
    width: u32,
    height: u32,
    source_stride: i64,
) -> Result<ReadbackFrame, String> {
    let row_bytes = usize::try_from(width).unwrap() * 4;
    let mut mapped_stride = 0;
    let mut map_data = ptr::null_mut();
    let mapped = unsafe {
        (api.map_bo)(
            buffer.ptr,
            0,
            0,
            width,
            height,
            GBM_BO_TRANSFER_READ,
            &mut mapped_stride,
            &mut map_data,
        )
    };
    if mapped.is_null() || mapped_stride < u32::try_from(row_bytes).unwrap() {
        if !mapped.is_null() {
            unsafe { (api.unmap_bo)(buffer.ptr, map_data) };
        }
        return Err("gbm_bo_map failed or returned a short stride".into());
    }
    let result = (|| {
        let mapped_len = usize::try_from(mapped_stride)
            .ok()
            .and_then(|stride| stride.checked_mul(height as usize))
            .ok_or("GBM mapped stride overflow")?;
        let bytes = unsafe { std::slice::from_raw_parts(mapped.cast::<u8>(), mapped_len) };
        let mut output = Vec::with_capacity(row_bytes * height as usize);
        let mapped_stride = mapped_stride as usize;
        for row in 0..height as usize {
            let source_row = if source_stride < 0 {
                height as usize - 1 - row
            } else {
                row
            };
            let start = source_row * mapped_stride;
            output.extend_from_slice(
                bytes
                    .get(start..start + row_bytes)
                    .ok_or("GBM mapped row exceeds the buffer")?,
            );
        }
        Ok(ReadbackFrame {
            bytes: output,
            stride: i32::try_from(row_bytes).map_err(|_| "DMA-BUF output stride exceeds i32")?,
        })
    })();
    unsafe { (api.unmap_bo)(buffer.ptr, map_data) };
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::fd::AsRawFd;

    /// 【DMA-BUF测试】【真实设备回环】在可用 render 节点上创建、导出、导入并读回确定像素；无 GPU 设备时跳过
    #[test]
    fn gbm_import_map_roundtrip_preserves_pixels() {
        let api = match Api::load() {
            Ok(api) => api,
            Err(_) => return,
        };
        let Some(node) = render_nodes().into_iter().next() else {
            return;
        };
        let file = match OpenOptions::new().read(true).write(true).open(node) {
            Ok(file) => file,
            Err(_) => return,
        };
        let device_fd = unsafe { OwnedFd::from_raw_fd(file.into_raw_fd()) };
        let device_ptr = unsafe { (api.create_device)(device_fd.as_raw_fd()) };
        if device_ptr.is_null() {
            return;
        }
        let device = Device {
            api: &api,
            ptr: device_ptr,
            _fd: device_fd,
        };
        let format = u32::from_le_bytes(*b"XR24");
        let source_ptr = unsafe {
            (api.create_bo)(
                device.ptr,
                2,
                2,
                format,
                GBM_BO_USE_LINEAR | GBM_BO_USE_WRITE,
            )
        };
        if source_ptr.is_null() {
            return;
        }
        let source = Buffer {
            api: &api,
            ptr: source_ptr,
        };
        let source_stride = unsafe { (api.get_bo_stride)(source.ptr) } as usize;
        let mut map_stride = 0;
        let mut map_data = ptr::null_mut();
        let mapped = unsafe {
            (api.map_bo)(
                source.ptr,
                0,
                0,
                2,
                2,
                GBM_BO_TRANSFER_READ_WRITE,
                &mut map_stride,
                &mut map_data,
            )
        };
        if mapped.is_null() {
            return;
        }
        let pattern = [1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
        unsafe {
            let mapped_bytes = mapped.cast::<u8>();
            std::ptr::copy_nonoverlapping(pattern.as_ptr(), mapped_bytes, 8);
            std::ptr::copy_nonoverlapping(
                pattern[8..].as_ptr(),
                mapped_bytes.add(map_stride as usize),
                8,
            );
            (api.unmap_bo)(source.ptr, map_data);
        }
        let exported = unsafe { (api.get_bo_fd)(source.ptr) };
        if exported < 0 || source_stride < 8 {
            return;
        }
        let exported = unsafe { OwnedFd::from_raw_fd(exported) };
        let mut import = ImportFdModifier {
            width: 2,
            height: 2,
            format,
            num_fds: 1,
            fds: [exported.as_raw_fd(), 0, 0, 0],
            strides: [source_stride as c_int, 0, 0, 0],
            offsets: [0, 0, 0, 0],
            modifier: 0,
        };
        let imported_ptr = unsafe {
            (api.import_bo)(
                device.ptr,
                GBM_BO_IMPORT_FD_MODIFIER,
                (&mut import as *mut ImportFdModifier).cast(),
                0,
            )
        };
        assert!(
            !imported_ptr.is_null(),
            "GBM could not import its own exported buffer"
        );
        let imported = Buffer {
            api: &api,
            ptr: imported_ptr,
        };
        let frame = map_buffer(&api, &imported, 2, 2, 8).unwrap();
        assert_eq!(&frame.bytes[..16], &pattern);
    }
}
