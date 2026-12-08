//! 【贴图】【进程入口】以原生 Wayland 窗口显示截图，不创建截图或 OCR 运行时

mod actions;
mod clipboard;
mod geometry;
mod gesture;
mod image_surface;
mod input;
mod language_menu;
mod menu_draw;
mod ocr;
mod output;
mod popup;
mod preview;
mod protocol;
mod render;
mod runtime;
mod scale;
mod scale_query;
mod translation;

use crate::AppResult;
pub use runtime::run;
pub const PIN_ARG: &str = "--pin";
pub const SCALE_ARG: &str = "--scale";
pub const POSITION_ARG: &str = "--position";
pub const ZOOM_ARG: &str = "--zoom";

/// 【贴图】【系统比例】按首个 Wayland 输出的物理模式与逻辑尺寸返回显示比例；无 Wayland 时回退 X11 桌面 DPI
pub fn system_scale() -> Option<f32> {
    static SCALE: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *SCALE.get_or_init(|| {
        scale_query::wayland().or_else(|| {
            crate::backend::x11::connection::Display::connect()
                .ok()
                .map(|display| display.ui_scale)
        })
    })
}

/// 【贴图】【显示比例】按捕获比例和位置返回贴图密度；Wayland 捕获比例即源输出显示比例
pub fn display_scale(scale: f32, _position: Option<(i32, i32)>) -> f32 {
    scale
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

/// 【图片翻译】【贴图启动】把 png、scale、position、zoom 和 seed 交给独立贴图进程，返回启动结果，不烘焙译文到原图
pub fn spawn_translated(
    png: &[u8],
    scale: f32,
    position: Option<(i32, i32)>,
    zoom: Option<f32>,
    seed: &crate::features::image_translation::seed::Seed,
) -> AppResult {
    let payload = crate::features::image_translation::seed::encode(png, seed)?;
    let scale = scale.to_string();
    let mut arguments = vec![
        PIN_ARG,
        SCALE_ARG,
        scale.as_str(),
        crate::features::image_translation::seed::ARG,
    ];
    let position = position.map(|(x, y)| format!("{x},{y}"));
    if let Some(position) = position.as_deref() {
        arguments.extend([POSITION_ARG, position]);
    }
    let zoom = zoom
        .filter(|value| value.is_finite() && *value > 0.0)
        .map(|value| value.to_string());
    if let Some(zoom) = zoom.as_deref() {
        arguments.extend([ZOOM_ARG, zoom]);
    }
    crate::utils::spawn_self(&arguments, &payload)
}

/// 【贴图】【独立启动】把 png、scale 交给独立贴图进程；返回启动结果，不保留长期等待线程
pub fn spawn(png: &[u8], scale: f32) -> AppResult {
    crate::utils::spawn_self(&[PIN_ARG, SCALE_ARG, &scale.to_string()], png)
}

/// 【贴图】【选区位置交接】把 png、scale、全局逻辑 position 与可选 zoom 交给贴图进程，目标输出由位置确定
pub fn spawn_at(
    png: &[u8],
    scale: f32,
    position: Option<(i32, i32)>,
    zoom: Option<f32>,
) -> AppResult {
    let scale = scale.to_string();
    let mut arguments = vec![PIN_ARG, SCALE_ARG, scale.as_str()];
    let position = position.map(|(x, y)| format!("{x},{y}"));
    if let Some(position) = position.as_deref() {
        arguments.extend([POSITION_ARG, position]);
    }
    let zoom = zoom
        .filter(|value| value.is_finite() && *value > 0.0)
        .map(|value| value.to_string());
    if let Some(zoom) = zoom.as_deref() {
        arguments.extend([ZOOM_ARG, zoom]);
    }
    crate::utils::spawn_self(&arguments, png)
}

#[cfg(test)]
mod tests {
    /// 【贴图比例测试】【显示比例】无参数，验证 Wayland 直接沿用捕获比例，无返回值
    #[test]
    fn display_scale_keeps_the_capture_scale() {
        assert_eq!(super::display_scale(1.25, Some((10, 20))), 1.25);
        assert_eq!(super::display_scale(1.0, None), 1.0);
    }
}
