//! 【Windows捕获】【WGC】用 Windows.Graphics.Capture 与 D3D11 读取桌面合成结果，一次性读取后立即释放会话

use super::{Bounds, Monitor};
use std::{
    cell::RefCell,
    time::{Duration, Instant},
};
use windows::{
    Graphics::{
        Capture::{Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem},
        DirectX::{Direct3D11::IDirect3DDevice as WinrtDevice, DirectXPixelFormat},
    },
    Win32::{
        Foundation::{HMODULE, HWND},
        Graphics::{
            Direct3D::{
                D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL,
            },
            Direct3D11::{
                D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ,
                D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC,
                D3D11_USAGE_STAGING, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext,
                ID3D11Multithread, ID3D11Resource, ID3D11Texture2D,
            },
            Dxgi::{Common::DXGI_FORMAT_B8G8R8A8_UNORM, IDXGIDevice},
            Gdi::HMONITOR,
        },
        System::WinRT::{
            Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess},
            Graphics::Capture::IGraphicsCaptureItemInterop,
            RO_INIT_MULTITHREADED, RoInitialize,
        },
    },
    core::{Interface, factory},
};

/// 【Windows捕获】【首帧等待】WGC 在静态桌面上也只交付启动后的第一帧，最多等待这段时间再回退
const FRAME_TIMEOUT: Duration = Duration::from_millis(400);

/// 【Windows捕获】【推理设备】进程内共享的 D3D11 设备与 WinRT 桥接，避免每次截图重新创建
struct Device {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    winrt: WinrtDevice,
}

/// 【Windows捕获】【设备创建】无参数，初始化 WinRT 并创建支持 BGRA 的硬件设备，硬件不可用时退回 WARP
fn create_device() -> Result<Device, String> {
    // 1. 【Windows捕获】【WinRT初始化】同一线程重复初始化返回 S_FALSE 仍可用，失败原因在线程进入 STA 时也不阻塞截图
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let (device, context) =
        unsafe { create_raw(D3D_DRIVER_TYPE_HARDWARE) }.or_else(|hardware| {
            unsafe { create_raw(D3D_DRIVER_TYPE_WARP) }
                .map_err(|warp| format!("D3D11 hardware: {hardware}; WARP: {warp}"))
        })?;
    // 2. 【Windows捕获】【线程保护】截图来自异步工作线程，设备必须允许同一资源跨线程调用
    if let Ok(protection) = device.cast::<ID3D11Multithread>() {
        let _ = unsafe { protection.SetMultithreadProtected(true) };
    }
    let dxgi: IDXGIDevice = device.cast().map_err(|error| error.to_string())?;
    let winrt: WinrtDevice = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi) }
        .and_then(|object| object.cast())
        .map_err(|error| error.to_string())?;
    Ok(Device {
        device,
        context,
        winrt,
    })
}

/// 【Windows捕获】【裸设备】按 driver 创建 D3D11 设备与立即上下文，返回系统错误
unsafe fn create_raw(
    driver: D3D_DRIVER_TYPE,
) -> windows::core::Result<(ID3D11Device, ID3D11DeviceContext)> {
    let mut device = None;
    let mut context = None;
    unsafe {
        D3D11CreateDevice(
            None,
            driver,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None::<&[D3D_FEATURE_LEVEL]>,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )?;
    }
    let device =
        device.ok_or_else(|| windows::core::Error::from(windows::core::HRESULT(-2147467259)))?;
    let context =
        context.ok_or_else(|| windows::core::Error::from(windows::core::HRESULT(-2147467259)))?;
    Ok((device, context))
}

thread_local! {
    /// 【Windows捕获】【线程设备】每线程缓存 D3D11 设备；WinRT 桥接接口不是 Send/Sync，不能放进进程级静态
    static DEVICE: RefCell<Option<Result<Device, String>>> = const { RefCell::new(None) };
}

/// 【Windows捕获】【设备借用】在当前线程按需建立并缓存设备，f 使用期间保持独占，失败后仍回退 GDI
fn with_device<T>(f: impl FnOnce(&Device) -> Result<T, String>) -> Result<T, String> {
    DEVICE.with(|slot| {
        let mut slot = slot.borrow_mut();
        match slot.get_or_insert_with(create_device) {
            Ok(device) => f(device),
            Err(error) => Err(error.clone()),
        }
    })
}

/// 【Windows捕获】【显示器条目】按 monitor 返回 WGC 捕获项，句柄失效时返回系统错误
fn monitor_item(monitor: &Monitor) -> Result<GraphicsCaptureItem, String> {
    let interop: IGraphicsCaptureItemInterop =
        factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
            .map_err(|error| error.to_string())?;
    unsafe { interop.CreateForMonitor::<GraphicsCaptureItem>(HMONITOR(monitor.handle as *mut _)) }
        .map_err(|error| error.to_string())
}

/// 【Windows捕获】【窗口条目】按 hwnd 返回 WGC 捕获项；窗口在捕获期间关闭时返回系统错误
fn window_item(hwnd: isize) -> Result<GraphicsCaptureItem, String> {
    let interop: IGraphicsCaptureItemInterop =
        factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
            .map_err(|error| error.to_string())?;
    unsafe { interop.CreateForWindow::<GraphicsCaptureItem>(HWND(hwnd as *mut _)) }
        .map_err(|error| error.to_string())
}

/// 【Windows捕获】【首帧】按 pool 在有限时间内取回第一帧，静态桌面或设备忙时返回最后一次系统错误
fn first_frame(pool: &Direct3D11CaptureFramePool) -> Result<Direct3D11CaptureFrame, String> {
    let deadline = Instant::now() + FRAME_TIMEOUT;
    loop {
        match pool.TryGetNextFrame() {
            Ok(frame) => return Ok(frame),
            Err(error) => {
                if Instant::now() >= deadline {
                    return Err(format!("WGC frame timeout: {error}"));
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }
}

/// 【Windows捕获】【纹理读取】把 item 的合成画面读回紧密 BGRA 行，返回像素与条目尺寸
fn grab(item: GraphicsCaptureItem, include_cursor: bool) -> Result<(Vec<u8>, u32, u32), String> {
    let size = item.Size().map_err(|error| error.to_string())?;
    let width = size.Width as u32;
    let height = size.Height as u32;
    if width == 0 || height == 0 {
        return Err("WGC item has no pixels".into());
    }
    with_device(|device| {
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &device.winrt,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            size,
        )
        .map_err(|error| error.to_string())?;
        let session = pool
            .CreateCaptureSession(&item)
            .map_err(|error| error.to_string())?;
        // 1. 【Windows捕获】【隐私边框】WGC 默认在捕获项外画黄色边框；旧系统没有该接口时放弃 WGC，交给 GDI
        session
            .SetIsBorderRequired(false)
            .map_err(|error| format!("WGC border: {error}"))?;
        session
            .SetIsCursorCaptureEnabled(include_cursor)
            .map_err(|error| format!("WGC cursor: {error}"))?;
        session.StartCapture().map_err(|error| error.to_string())?;
        let frame = first_frame(&pool)?;
        // 2. 【Windows捕获】【尺寸校验】窗口在启动与首帧之间改变大小时，纹理不再匹配请求尺寸
        let content = frame.ContentSize().map_err(|error| error.to_string())?;
        if (content.Width as u32, content.Height as u32) != (width, height) {
            let _ = frame.Close();
            let _ = session.Close();
            let _ = pool.Close();
            return Err(format!(
                "WGC content size {}x{} changed while capturing",
                content.Width, content.Height
            ));
        }
        let pixels = (|| {
            let access: IDirect3DDxgiInterfaceAccess = frame
                .Surface()
                .map_err(|error| error.to_string())?
                .cast()
                .map_err(|error| error.to_string())?;
            let texture: ID3D11Texture2D = unsafe {
                access
                    .GetInterface::<ID3D11Texture2D>()
                    .map_err(|error| error.to_string())?
            };
            read_texture(device, &texture, width, height)
        })();
        let _ = frame.Close();
        let _ = session.Close();
        let _ = pool.Close();
        pixels.map(|pixels| (pixels, width, height))
    })
}

/// 【Windows捕获】【回读】把 GPU 纹理复制到可映射暂存纹理，按 RowPitch 拼成紧密 BGRA 并强制不透明
fn read_texture(
    device: &Device,
    texture: &ID3D11Texture2D,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let description = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_STAGING,
        BindFlags: 0,
        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
        MiscFlags: 0,
    };
    let mut staging = None;
    unsafe {
        device
            .device
            .CreateTexture2D(&description, None, Some(&mut staging))
            .map_err(|error| error.to_string())?;
    }
    let staging = staging.ok_or("D3D11 did not return a staging texture")?;
    let destination: ID3D11Resource = staging.cast().map_err(|error| error.to_string())?;
    let source: ID3D11Resource = texture.cast().map_err(|error| error.to_string())?;
    let row = width as usize * 4;
    let mut pixels = vec![0u8; row * height as usize];
    unsafe {
        device.context.CopyResource(&destination, &source);
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        device
            .context
            .Map(&destination, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
            .map_err(|error| error.to_string())?;
        for line in 0..height as usize {
            let start = (mapped.pData as *const u8).add(line * mapped.RowPitch as usize);
            std::ptr::copy_nonoverlapping(start, pixels.as_mut_ptr().add(line * row), row);
        }
        device.context.Unmap(&destination, 0);
    }
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel[3] = 255;
    }
    Ok(pixels)
}

/// 【Windows捕获】【区域】按 bounds 在显示器列表中找出完全包含它的显示器；跨屏或不匹配时返回 None
fn containing(bounds: Bounds) -> Option<Monitor> {
    super::monitors().ok()?.into_iter().find(|monitor| {
        let area = monitor.bounds;
        let right = i64::from(bounds.left) + i64::from(bounds.width);
        let bottom = i64::from(bounds.top) + i64::from(bounds.height);
        bounds.left >= area.left
            && bounds.top >= area.top
            && right <= i64::from(area.left) + i64::from(area.width)
            && bottom <= i64::from(area.top) + i64::from(area.height)
    })
}

/// 【Windows捕获】【区域读取】按 bounds 捕获所属显示器并裁出请求区域，返回紧密 BGRA
pub(super) fn capture(bounds: Bounds, include_cursor: bool) -> Result<Vec<u8>, String> {
    let monitor = containing(bounds).ok_or("WGC region spans displays or no display matches")?;
    if monitor.bounds.width != bounds.width || monitor.bounds.height != bounds.height {
        log::debug!("【Windows捕获】【子区域】裁切显示器 {}", monitor.name);
    }
    let item = monitor_item(&monitor)?;
    let (pixels, width, height) = grab(item, include_cursor)?;
    // 2. 【Windows捕获】【尺寸校验】显示器方向或 DPI 变化时条目尺寸会与枚举结果不同，回退 GDI 避免错位
    if width != monitor.bounds.width || height != monitor.bounds.height {
        return Err(format!(
            "WGC monitor size {width}x{height} does not match {}",
            monitor.name
        ));
    }
    let x = (bounds.left - monitor.bounds.left) as usize;
    let y = (bounds.top - monitor.bounds.top) as usize;
    Ok(crop(&pixels, width, x, y, bounds.width, bounds.height))
}

/// 【Windows捕获】【窗口读取】按 hwnd 捕获窗口自身的合成内容，返回像素与窗口尺寸
pub(super) fn window(hwnd: isize, include_cursor: bool) -> Result<(Vec<u8>, u32, u32), String> {
    let item = window_item(hwnd)?;
    grab(item, include_cursor)
}

/// 【Windows捕获】【裁剪】按 source 宽度从 (x,y) 取出 width×height 的 BGRA 行，越界时返回空图
fn crop(pixels: &[u8], source: u32, x: usize, y: usize, width: u32, height: u32) -> Vec<u8> {
    let row = width as usize * 4;
    let mut result = Vec::with_capacity(row * height as usize);
    let stride = source as usize * 4;
    for line in 0..height as usize {
        let start = (y + line) * stride + x * 4;
        match pixels.get(start..start + row) {
            Some(slice) => result.extend_from_slice(slice),
            None => result.resize((line + 1) * row, 0),
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【Windows捕获测试】【裁切】无参数，验证源行跨度与起点被正确应用，输出为紧密 BGRA
    #[test]
    fn crop_extracts_rows_from_source_stride() {
        let pixels: Vec<u8> = (0..5 * 4 * 4).map(|value| value as u8).collect();
        let result = crop(&pixels, 5, 1, 1, 2, 3);
        assert_eq!(result.len(), 2 * 3 * 4);
        for line in 0..3usize {
            let source = (1 + line) * 5 * 4 + 4;
            assert_eq!(&result[line * 8..line * 8 + 8], &pixels[source..source + 8]);
        }
    }
}
