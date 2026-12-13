//! 【Windows贴图】【命令入口】共享贴图参数与进程交接，原生运行时独立实现

use crate::AppResult;
use crate::features::pinned_image::native_window as runtime;
pub use runtime::run;
pub const PIN_ARG: &str = "--pin";
pub const SCALE_ARG: &str = "--scale";
pub const POSITION_ARG: &str = "--position";
pub const ZOOM_ARG: &str = "--zoom";

/// 【贴图】【系统比例】按主显示器 DPI 返回显示比例；显示器查询失败时返回空值
pub fn system_scale() -> Option<f32> {
    static SCALE: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *SCALE.get_or_init(|| {
        let monitors = crate::backend::windows::native::monitors().ok()?;
        let monitor = monitors
            .iter()
            .find(|monitor| monitor.primary)
            .or_else(|| monitors.first())?;
        Some((monitor.dpi as f32 / 96.0).max(0.25))
    })
}

/// 【贴图】【显示比例】按逻辑坐标所在显示器的 DPI 返回贴图密度；位置缺失时使用主屏
pub fn display_scale(scale: f32, position: Option<(i32, i32)>) -> f32 {
    let Ok(monitors) = crate::backend::windows::native::monitors() else {
        return scale;
    };
    let monitor = position
        .and_then(|(x, y)| {
            monitors
                .iter()
                .find(|monitor| contains_logical(monitor.bounds, monitor.dpi, x, y))
        })
        .or_else(|| monitors.iter().find(|monitor| monitor.primary))
        .or_else(|| monitors.first());
    monitor.map_or(scale, |monitor| scale_of(monitor.dpi))
}

/// 【贴图】【显示器比例】按显示器 DPI 返回受限的显示比例，异常 DPI 不放大或缩小到不可用尺寸
pub(crate) fn scale_of(dpi: u32) -> f32 {
    (dpi as f32 / 96.0).clamp(0.25, 8.0)
}

/// 【贴图】【逻辑包含】按 bounds 与 DPI 换算的逻辑矩形判断逻辑点是否落在显示器范围内
fn contains_logical(
    bounds: crate::backend::windows::native::Bounds,
    dpi: u32,
    x: i32,
    y: i32,
) -> bool {
    let scale = f64::from(scale_of(dpi));
    let left = (f64::from(bounds.left) / scale).round() as i64;
    let top = (f64::from(bounds.top) / scale).round() as i64;
    let right = left + (f64::from(bounds.width) / scale).round().max(1.0) as i64;
    let bottom = top + (f64::from(bounds.height) / scale).round().max(1.0) as i64;
    i64::from(x) >= left && i64::from(y) >= top && i64::from(x) < right && i64::from(y) < bottom
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【贴图测试】【逻辑命中】逻辑点按各显示器比例匹配，混合 DPI 布局不会命中相邻物理范围
    #[test]
    fn logical_hit_tests_use_per_monitor_scale() {
        let primary = crate::backend::windows::native::Bounds {
            left: 0,
            top: 0,
            width: 3840,
            height: 2160,
        };
        let secondary = crate::backend::windows::native::Bounds {
            left: 3840,
            top: 0,
            width: 1920,
            height: 1080,
        };
        // 150% primary: logical 0..2560; 100% secondary starts at logical 2560.
        assert!(contains_logical(primary, 144, 2559, 1079));
        assert!(!contains_logical(primary, 144, 2560, 100));
        assert!(contains_logical(secondary, 96, 2560, 100));
        assert!(contains_logical(secondary, 96, 4479, 1079));
        assert!(!contains_logical(secondary, 96, 4480, 100));
    }
}

/// 【贴图】【内部参数】从 args 读取文件或有界标准输入；返回窗口运行结果，非法比例直接拒绝
pub fn cli(mut args: impl Iterator<Item = String>) -> AppResult {
    use std::io::Read;
    let mut scale = 1.0;
    let mut path = None;
    let mut position = None;
    let mut zoom = None;
    let mut translation_seed = false;
    while let Some(argument) = args.next() {
        if argument == crate::features::image_translation::seed::ARG {
            translation_seed = true;
        } else if argument == SCALE_ARG {
            scale = args
                .next()
                .ok_or("--scale requires a number")?
                .parse::<f32>()?;
            if !scale.is_finite() || scale <= 0.0 {
                return Err("--scale requires a finite positive number".into());
            }
        } else if argument == POSITION_ARG {
            let value = args.next().ok_or("--position requires x,y")?;
            let (x, y) = value.split_once(',').ok_or("--position requires x,y")?;
            position = Some((x.parse::<i32>()?, y.parse::<i32>()?));
        } else if argument == ZOOM_ARG {
            let value = args
                .next()
                .ok_or("--zoom requires a number")?
                .parse::<f32>()?;
            if !value.is_finite() || value <= 0.0 {
                return Err("--zoom requires a finite positive number".into());
            }
            zoom = Some(value.clamp(0.1, 6.0));
        } else if argument.starts_with('-') {
            return Err("unknown pin argument".into());
        } else if path.replace(argument).is_some() {
            return Err("pin accepts one file".into());
        }
    }
    let bytes = if let Some(path) = path {
        std::fs::read(path)?
    } else {
        let mut bytes = Vec::new();
        std::io::stdin()
            .lock()
            .take(crate::features::image_translation::seed::LIMIT as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > crate::features::image_translation::seed::LIMIT {
            return Err("pin image exceeds the byte limit".into());
        }
        bytes
    };
    if translation_seed {
        let (seed, png) = crate::features::image_translation::seed::decode(&bytes)?;
        runtime::run_at_seed(png, scale, position, zoom, Some(seed))
    } else {
        if bytes.len() > 64 * 1024 * 1024 {
            return Err("pin image exceeds the byte limit".into());
        }
        runtime::run_at(&bytes, scale, position, zoom)
    }
}

pub use crate::features::pinned_image::transport::{spawn, spawn_at, spawn_translated};
