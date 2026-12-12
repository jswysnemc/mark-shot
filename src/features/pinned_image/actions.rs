//! 【贴图】【图像交接】编辑和 OCR 使用匿名快照，保存使用统一原生文件选择器

use crate::AppResult;

pub const EDIT_ARG: &str = "--pin-edit-snapshot";
pub const OCR_ARG: &str = "--pin-ocr-snapshot";
pub const OCR_COPY_ARG: &str = "--pin-ocr-copy-snapshot";
pub const OWNER_ENV: &str = "MARK_SHOT_PIN_OWNER_PID";
pub const DENSITY_ENV: &str = "MARK_SHOT_PIN_EDIT_DENSITY";
pub const POSITION_ENV: &str = "MARK_SHOT_PIN_POSITION";
pub const ZOOM_ENV: &str = "MARK_SHOT_PIN_ZOOM";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditHandoff {
    pub owner: Option<u32>,
    pub density: f32,
    pub zoom: f32,
    pub position: Option<(i32, i32)>,
}

/// 【贴图】【编辑交接】将 png 交给独立窗口编辑或 OCR 进程；ocr 决定模式，编辑交接传递来源进程用于临时隐藏，返回启动结果
pub fn open(png: &[u8], ocr: bool) -> AppResult {
    if !ocr {
        let owner = std::process::id().to_string();
        return crate::utils::spawn_self_with_env(
            &["--history-edit-snapshot"],
            png,
            &[(OWNER_ENV, &owner)],
        );
    }
    crate::utils::spawn_self(&[OCR_ARG], png)
}

/// 【贴图】【全屏编辑】按 png、density、zoom 与可选 position 交给全屏编辑进程；完成后编辑器替换原贴图
pub fn edit(png: &[u8], density: f32, zoom: f32, position: Option<(i32, i32)>) -> AppResult {
    let owner = std::process::id().to_string();
    let density = density.to_string();
    let zoom = zoom.to_string();
    let position_value = position.map(|(x, y)| format!("{x},{y}"));
    let mut env = vec![
        (OWNER_ENV, owner.as_str()),
        (DENSITY_ENV, density.as_str()),
        (ZOOM_ENV, zoom.as_str()),
    ];
    if let Some(position) = position_value.as_deref() {
        env.push((POSITION_ENV, position));
    }
    let history = super::transport::history_name();
    if let Some(name) = history.as_deref() {
        env.push((super::transport::HISTORY_ENV, name));
    }
    crate::utils::spawn_self_with_env(&[EDIT_ARG], png, &env)
}

/// 【贴图】【交接读取】无参数，从环境变量读取来源贴图进程、密度、缩放与位置，缺失或非法字段回退默认值
pub fn handoff_from_env() -> EditHandoff {
    parse_handoff(
        std::env::var(OWNER_ENV).ok().as_deref(),
        std::env::var(DENSITY_ENV).ok().as_deref(),
        std::env::var(ZOOM_ENV).ok().as_deref(),
        std::env::var(POSITION_ENV).ok().as_deref(),
    )
}

/// 【贴图】【环境清理】从子进程 command 移除一次性贴图编辑交接环境变量，防止传播到后续辅助进程
pub fn clear_handoff_env(command: &mut std::process::Command) {
    for variable in [
        OWNER_ENV,
        DENSITY_ENV,
        POSITION_ENV,
        ZOOM_ENV,
        super::transport::HISTORY_ENV,
    ] {
        command.env_remove(variable);
    }
}

/// 【贴图】【交接解析】按原始环境变量字符串解析来源进程、密度、缩放与全局逻辑位置，返回归一化结果
fn parse_handoff(
    owner: Option<&str>,
    density: Option<&str>,
    zoom: Option<&str>,
    position: Option<&str>,
) -> EditHandoff {
    let owner = owner.and_then(|value| value.trim().parse::<u32>().ok());
    let density = density
        .and_then(|value| value.trim().parse::<f32>().ok())
        .filter(|value| value.is_finite() && *value > 0.0)
        .unwrap_or(1.0);
    let zoom = zoom
        .and_then(|value| value.trim().parse::<f32>().ok())
        .filter(|value| value.is_finite() && *value > 0.0)
        .map(|value| value.clamp(0.1, 6.0))
        .unwrap_or(1.0);
    let position = position.and_then(|value| {
        let (x, y) = value.split_once(',')?;
        Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
    });
    EditHandoff {
        owner,
        density,
        zoom,
        position,
    }
}

/// 【贴图】【另存为】以原始 png 打开统一对话框；返回保存、取消或失败结果，不写入重复历史
pub fn save(png: Vec<u8>, density: f32) -> AppResult {
    let path = crate::features::save_as::initial_path(None)?;
    let mut snapshot = crate::features::save_as::Snapshot::new(png, density, String::new())?;
    snapshot.record_history = false;
    match crate::features::save_as::run(snapshot, &path)? {
        crate::features::save_as::Outcome::Saved(saved) => {
            crate::features::save_as::remember_dir(&saved, None);
            Ok(())
        }
        crate::features::save_as::Outcome::Failed(error) => Err(error.into()),
        _ => Ok(()),
    }
}

/// 【贴图】【文字复制交接】识别 png 并保留完成后复制的意图；首次模型下载引导不丢失该动作
pub fn copy_text(png: &[u8]) -> AppResult {
    crate::utils::spawn_self(&[OCR_COPY_ARG], png)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【贴图交接测试】【完整解析】验证有效进程号、密度、缩放与负坐标均完整保留
    #[test]
    fn parse_handoff_preserves_valid_values_including_negative_origin() {
        let handoff = parse_handoff(Some("4242"), Some("1.5"), Some("1.75"), Some("-40, 140"));
        assert_eq!(handoff.owner, Some(4242));
        assert_eq!(handoff.density, 1.5);
        assert_eq!(handoff.zoom, 1.75);
        assert_eq!(handoff.position, Some((-40, 140)));
    }

    /// 【贴图交接测试】【非法回退】验证缺失、非正数与越界缩放安全回退，不污染交接状态
    #[test]
    fn parse_handoff_sanitizes_missing_invalid_and_clamped_values() {
        let handoff = parse_handoff(Some("bad"), Some("-2.0"), Some("99.0"), Some("broken"));
        assert_eq!(handoff.owner, None);
        assert_eq!(handoff.density, 1.0);
        assert_eq!(handoff.zoom, 6.0);
        assert_eq!(handoff.position, None);

        let defaults = parse_handoff(None, Some("NaN"), Some("0"), None);
        assert_eq!(defaults.density, 1.0);
        assert_eq!(defaults.zoom, 1.0);
    }
}
