//! 【应用设置】【识别页回归】验证云端与本地选项随引擎切换，且引擎行在桌面端可见

use super::*;

/// 【应用设置】【引擎切换】无参数，验证云端引擎只显示云端字段、本地引擎只显示本地字段，无返回值
#[test]
fn cloud_and_local_rows_are_mutually_exclusive() {
    assert!(ocr_visible("ocr", "engine", "paddle"));
    assert!(ocr_visible("ocr", "engine", "deepseek"));

    assert!(ocr_visible("ocr", "deepseek.api_key", "deepseek"));
    assert!(ocr_visible("ocr", "deepseek.endpoint", "deepseek"));
    assert!(ocr_visible("ocr", "deepseek.purpose", "deepseek"));
    assert!(!ocr_visible("ocr", "deepseek.api_key", "paddle"));
    assert!(!ocr_visible("ocr", "deepseek.endpoint", "paddle"));

    assert!(!ocr_visible("ocr", "mode", "deepseek"));
    assert!(!ocr_visible("ocr", "download_mirror", "deepseek"));
    assert!(!ocr_visible("ocr", "device", "deepseek"));
    assert!(!ocr_visible("ocr", "resources", "deepseek"));
    assert!(ocr_visible("ocr", "mode", "paddle"));
    assert!(ocr_visible("ocr", "resources", "paddle"));
}

/// 【应用设置】【系统引擎与结果项】无参数，验证系统引擎隐藏本地模型选项、结果相关行始终显示，无返回值
#[test]
fn system_engine_hides_local_model_rows_and_results_stay_visible() {
    assert!(!ocr_visible("ocr", "mode", "system"));
    assert!(!ocr_visible("ocr", "device", "system"));
    assert!(!ocr_visible("ocr", "download_mirror", "system"));
    assert!(ocr_visible("ocr", "result_panel", "system"));
    assert!(ocr_visible("ocr", "result_panel", "deepseek"));
    assert!(ocr_visible(
        "ocr_result_window",
        "always_on_top",
        "deepseek"
    ));
    assert!(ocr_visible("ui", "theme", "deepseek"));
}

/// 【应用设置】【条目登记】无参数，验证云端字段已登记到识别页并带中英文标签与敏感标记，无返回值
#[test]
fn deepseek_entries_are_registered_with_labels() {
    for key in ["deepseek.api_key", "deepseek.endpoint", "deepseek.purpose"] {
        let entry = ENTRIES
            .iter()
            .find(|entry| entry.section == "ocr" && entry.key == key)
            .unwrap_or_else(|| panic!("missing {key}"));
        assert_eq!(entry.page, catalog::Page::Ocr);
        assert!(!entry.labels.0.is_empty());
        assert!(!entry.labels.1.is_empty());
        assert_eq!(entry.path(), format!("ocr.{key}"));
    }
    let key = ENTRIES
        .iter()
        .find(|entry| entry.key == "deepseek.api_key")
        .unwrap();
    assert!(key.secret());
    assert!(
        !ENTRIES
            .iter()
            .find(|entry| entry.key == "deepseek.endpoint")
            .unwrap()
            .secret()
    );
}
