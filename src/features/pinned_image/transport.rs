//! 【贴图】【进程交接】各平台共用图片、翻译种子和历史记录身份，外部图像不携带历史信息

use crate::{
    AppResult,
    backend::pin::{PIN_ARG, POSITION_ARG, SCALE_ARG, ZOOM_ARG},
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
