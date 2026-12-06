//! 【贴图】【图像交接】编辑和 OCR 使用匿名快照，保存使用统一原生文件选择器

use crate::AppResult;

pub const EDIT_ARG: &str = "--pin-edit-snapshot";
pub const OCR_ARG: &str = "--pin-ocr-snapshot";
pub const OCR_COPY_ARG: &str = "--pin-ocr-copy-snapshot";
pub const OWNER_ENV: &str = "MARK_SHOT_PIN_OWNER_PID";
pub const DENSITY_ENV: &str = "MARK_SHOT_PIN_EDIT_DENSITY";
pub const POSITION_ENV: &str = "MARK_SHOT_PIN_POSITION";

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

/// 【贴图】【全屏编辑】按 png、density 与 position 交给全屏编辑进程；完成后编辑器替换原贴图
pub fn edit(png: &[u8], density: f32, position: (i32, i32)) -> AppResult {
    let owner = std::process::id().to_string();
    let density = density.to_string();
    let position = format!("{},{}", position.0, position.1);
    crate::utils::spawn_self_with_env(
        &[EDIT_ARG],
        png,
        &[
            (OWNER_ENV, &owner),
            (DENSITY_ENV, &density),
            (POSITION_ENV, &position),
        ],
    )
}

/// 【贴图】【位置解析】无参数，读取环境变量中的来源贴图全局逻辑左上角，缺失或非法时返回空值
pub fn origin_from_env() -> Option<(i32, i32)> {
    let value = std::env::var(POSITION_ENV).ok()?;
    let (x, y) = value.split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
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
