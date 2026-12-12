//! 【贴图】【进程交接】各平台共用图片、翻译种子和历史记录身份，外部图像不携带历史信息

use crate::{
    AppResult,
    features::{
        capture_history::identity,
        image_translation::seed::{self, Seed},
    },
};

pub(super) const HISTORY_ENV: &str = "MARK_SHOT_PIN_HISTORY";

/// 【贴图】【历史身份】无参数，仅返回符合历史记录命名规则的文件名
pub(crate) fn history_name() -> Option<String> {
    std::env::var(HISTORY_ENV)
        .ok()
        .filter(|name| identity::timestamp(name).is_some())
}

/// 【贴图】【独立启动】把 png 和密度 scale 交给独立贴图进程，返回启动结果
pub fn spawn(png: &[u8], scale: f32) -> AppResult {
    spawn_at(png, scale, None, None)
}

/// 【贴图】【定位启动】按 position 和 zoom 显示密度为 scale 的 png，返回启动结果
pub fn spawn_at(
    png: &[u8],
    scale: f32,
    position: Option<(i32, i32)>,
    zoom: Option<f32>,
) -> AppResult {
    spawn_linked(png, scale, position, zoom, None, None)
}

/// 【贴图】【译文启动】将 png、密度 scale、位置 position、缩放 zoom 和 seed 交给贴图，返回启动结果
pub fn spawn_translated(
    png: &[u8],
    scale: f32,
    position: Option<(i32, i32)>,
    zoom: Option<f32>,
    seed: &Seed,
) -> AppResult {
    spawn_linked(png, scale, position, zoom, Some(seed), None)
}

/// 【贴图】【关联启动】按 scale、position 和 zoom 打开 png，附带可选翻译 seed 与历史编号 history，返回启动结果
pub(crate) fn spawn_linked(
    png: &[u8],
    scale: f32,
    position: Option<(i32, i32)>,
    zoom: Option<f32>,
    seed: Option<&Seed>,
    history: Option<&str>,
) -> AppResult {
    let scale = scale.to_string();
    let mut arguments = vec![PIN_ARG, SCALE_ARG, &scale];
    let payload = seed.map(|seed| seed::encode(png, seed)).transpose()?;
    if payload.is_some() {
        arguments.push(seed::ARG);
    }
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
    // 1. 【贴图】【隐私隔离】只传递历史编号，复制、保存和外部程序收到的图像不包含屏幕背景
    let env = history.map(|name| (HISTORY_ENV, name));
    crate::utils::spawn_self_with_env(
        &arguments,
        payload.as_deref().unwrap_or(png),
        env.as_slice(),
    )
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
use crate::features::pinned_image::native_window as runtime;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub use runtime::run;
pub const PIN_ARG: &str = "--pin";
pub const SCALE_ARG: &str = "--scale";
pub const POSITION_ARG: &str = "--position";
pub const ZOOM_ARG: &str = "--zoom";

#[cfg(any(target_os = "macos", target_os = "windows"))]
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
