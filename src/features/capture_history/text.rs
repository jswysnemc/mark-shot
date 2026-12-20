//! 【截图历史】【界面文案】集中管理中英文标题、按钮、空态、状态与错误提示

use super::{clear_dialog::Button as DialogButton, layout::Control};
use crate::ui::language::Language;

/// 【截图历史】【中文判定】按 language 返回是否为中文界面，不读取全局配置
fn zh(language: Language) -> bool {
    language == Language::Chinese
}

/// 【截图历史】【窗口标题】按 language 返回历史窗口与系统标题，无其他参数
pub(super) fn window_title(language: Language) -> &'static str {
    if zh(language) {
        "截图历史"
    } else {
        "Screenshot History"
    }
}

/// 【截图历史】【按钮文本】按 control 与 language 返回操作按钮显示文字，保持稳定顺序与含义
pub(super) fn control_label(control: Control, language: Language) -> &'static str {
    let chinese = zh(language);
    match control {
        Control::Close => {
            if chinese {
                "关闭"
            } else {
                "Close"
            }
        }
        Control::Enabled => {
            if chinese {
                "保留截图历史"
            } else {
                "Keep screenshot history"
            }
        }
        Control::Copy => {
            if chinese {
                "复制"
            } else {
                "Copy"
            }
        }
        Control::Edit => {
            if chinese {
                "编辑"
            } else {
                "Edit"
            }
        }
        Control::Reselect => {
            if chinese {
                "重选"
            } else {
                "Reselect"
            }
        }
        Control::Pin => {
            if chinese {
                "贴图"
            } else {
                "Pin"
            }
        }
        Control::Save => {
            if chinese {
                "另存为"
            } else {
                "Save As"
            }
        }
        Control::Delete => {
            if chinese {
                "删除"
            } else {
                "Delete"
            }
        }
        Control::Clear => {
            if chinese {
                "清空历史"
            } else {
                "Clear History"
            }
        }
    }
}

/// 【截图历史】【确认标题】按 language 返回清空确认窗口标题，无其他参数
pub(super) fn dialog_title(language: Language) -> &'static str {
    if zh(language) {
        "清空历史"
    } else {
        "Clear History"
    }
}

/// 【截图历史】【确认说明】按 language 返回清空确认正文，英文保持既有 Qt 对齐文本
pub(super) fn dialog_message(language: Language) -> &'static str {
    if zh(language) {
        "确定清空全部截图历史吗？已保存的截图文件不会被删除。"
    } else {
        "Delete all screenshot history? Saved files will be kept."
    }
}

/// 【截图历史】【确认按钮】按 button 与 language 返回确认弹窗按钮文字，无其他参数
pub(super) fn dialog_button(button: DialogButton, language: Language) -> &'static str {
    match button {
        DialogButton::Cancel => {
            if zh(language) {
                "取消"
            } else {
                "Cancel"
            }
        }
        DialogButton::Clear => control_label(Control::Clear, language),
    }
}

/// 【截图历史】【空历史标题】按 language 返回预览区空状态标题，无其他参数
pub(super) fn preview_empty_title(language: Language) -> &'static str {
    if zh(language) {
        "暂无截图历史"
    } else {
        "No screenshots in history"
    }
}

/// 【截图历史】【空历史说明】按 enabled 与 language 返回空状态引导说明，区分历史记录开关状态
pub(super) fn preview_empty_hint(enabled: bool, language: Language) -> &'static str {
    match (zh(language), enabled) {
        (true, true) => "完成截图后会自动保存在这里",
        (true, false) => "开启底部的历史记录开关后会自动保存",
        (false, true) => "New screenshots will appear here automatically",
        (false, false) => "Turn on history below to keep new screenshots",
    }
}

/// 【截图历史】【不可用标题】按 language 返回预览不可用提示标题，无其他参数
pub(super) fn preview_unavailable_title(language: Language) -> &'static str {
    if zh(language) {
        "截图已不可用"
    } else {
        "Screenshot is no longer available"
    }
}

/// 【截图历史】【不可用说明】按 language 返回预览不可用补充说明，无其他参数
pub(super) fn preview_unavailable_hint(language: Language) -> &'static str {
    if zh(language) {
        "文件可能已被移动或删除"
    } else {
        "The file may have been moved or deleted"
    }
}

/// 【截图历史】【加载提示】按 language 返回预览读取中的提示文字，无其他参数
pub(super) fn preview_loading(language: Language) -> &'static str {
    if zh(language) {
        "正在加载预览…"
    } else {
        "Loading preview..."
    }
}

/// 【截图历史】【记录开关状态】按 enabled 与 language 返回开关切换后的状态文字
pub(super) fn recording_status(enabled: bool, language: Language) -> &'static str {
    match (zh(language), enabled) {
        (true, true) => "已开启历史记录",
        (true, false) => "已关闭历史记录",
        (false, true) => "Recording enabled",
        (false, false) => "Recording disabled",
    }
}

/// 【截图历史】【完成状态】按后台任务 label 与 language 返回本地化完成提示，未知任务保留通用后缀
pub(super) fn completed_status(label: &str, language: Language) -> String {
    let chinese = zh(language);
    let mapped = match (label, chinese) {
        ("Copy", true) => Some("已复制到剪贴板"),
        ("Copy", false) => Some("Copied to clipboard"),
        ("Pin", true) => Some("已贴图"),
        ("Pin", false) => Some("Pinned"),
        ("Edit", true) => Some("已在编辑器中打开"),
        ("Edit", false) => Some("Opened in editor"),
        ("Reselect", true) => Some("已打开原图重选"),
        ("Reselect", false) => Some("Original opened"),
        ("Delete", true) => Some("已删除截图"),
        ("Delete", false) => Some("Screenshot deleted"),
        ("Clear", true) => Some("已清空历史"),
        ("Clear", false) => Some("History cleared"),
        ("Prune", true) => Some("已清理旧记录"),
        ("Prune", false) => Some("Old entries pruned"),
        ("Save", true) => Some("已保存截图"),
        ("Save", false) => Some("Screenshot saved"),
        ("Refresh", true) => Some("已刷新历史记录"),
        ("Refresh", false) => Some("History refreshed"),
        ("Preview", true) => Some("预览已加载"),
        ("Preview", false) => Some("Preview loaded"),
        ("Settings", true) => Some("历史设置已更新"),
        ("Settings", false) => Some("History settings updated"),
        _ => None,
    };
    mapped.map_or_else(
        || {
            if chinese {
                format!("{label} 已完成")
            } else {
                format!("{label} completed")
            }
        },
        str::to_owned,
    )
}

/// 【截图历史】【失败前缀】按后台任务 label 与 language 返回本地化失败提示前缀
pub(super) fn failed_message(label: &str, language: Language) -> String {
    let chinese = zh(language);
    let mapped = match (label, chinese) {
        ("Copy", true) => Some("复制失败"),
        ("Copy", false) => Some("Copy failed"),
        ("Pin", true) => Some("贴图失败"),
        ("Pin", false) => Some("Pin failed"),
        ("Edit", true) => Some("打开编辑器失败"),
        ("Edit", false) => Some("Edit failed"),
        ("Reselect", true) => Some("重选失败"),
        ("Reselect", false) => Some("Reselect failed"),
        ("Delete", true) => Some("删除失败"),
        ("Delete", false) => Some("Delete failed"),
        ("Clear", true) => Some("清空历史失败"),
        ("Clear", false) => Some("Clear failed"),
        ("Prune", true) => Some("清理旧记录失败"),
        ("Prune", false) => Some("Prune failed"),
        ("Save", true) => Some("保存失败"),
        ("Save", false) => Some("Save failed"),
        ("Refresh", true) => Some("刷新失败"),
        ("Refresh", false) => Some("Refresh failed"),
        ("Preview", true) => Some("预览失败"),
        ("Preview", false) => Some("Preview failed"),
        ("Settings", true) => Some("更新历史设置失败"),
        ("Settings", false) => Some("Settings update failed"),
        _ => None,
    };
    mapped.map_or_else(
        || {
            if chinese {
                format!("{label} 失败")
            } else {
                format!("{label} failed")
            }
        },
        str::to_owned,
    )
}

/// 【截图历史】【读取错误】按 language 返回历史列表读取失败前缀，无其他参数
pub(super) fn error_read(language: Language) -> &'static str {
    if zh(language) {
        "无法读取历史记录"
    } else {
        "Cannot read history"
    }
}

/// 【截图历史】【预览错误】按 language 返回截图预览读取失败前缀，无其他参数
pub(super) fn error_preview(language: Language) -> &'static str {
    if zh(language) {
        "无法预览截图"
    } else {
        "Cannot preview screenshot"
    }
}

/// 【截图历史】【设置错误】按 language 返回历史设置更新失败前缀，无其他参数
pub(super) fn error_settings(language: Language) -> &'static str {
    if zh(language) {
        "无法更新历史设置"
    } else {
        "Cannot update history settings"
    }
}

/// 【截图历史】【确认错误】按 language 返回首帧确认失败前缀，无其他参数
pub(super) fn error_acknowledge(language: Language) -> &'static str {
    if zh(language) {
        "无法确认历史窗口"
    } else {
        "Cannot acknowledge history window"
    }
}

/// 【截图历史】【时间格式】按 created 与 language 返回本地时区时间标签，中文使用月日格式
pub(super) fn timestamp(created: chrono::DateTime<chrono::Utc>, language: Language) -> String {
    let local = created.with_timezone(&chrono::Local);
    if zh(language) {
        local.format("%m月%d日 %H:%M:%S").to_string()
    } else {
        local.format("%m-%d %H:%M:%S").to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【截图历史测试】【双语映射】验证按钮、弹窗、预览与状态提示在中英文下均返回预期文本
    #[test]
    fn labels_cover_chinese_and_english() {
        assert_eq!(window_title(Language::Chinese), "截图历史");
        assert_eq!(window_title(Language::English), "Screenshot History");
        assert_eq!(control_label(Control::Copy, Language::Chinese), "复制");
        assert_eq!(control_label(Control::Save, Language::English), "Save As");
        assert_eq!(
            control_label(Control::Enabled, Language::Chinese),
            "保留截图历史"
        );
        assert_eq!(
            dialog_message(Language::Chinese),
            "确定清空全部截图历史吗？已保存的截图文件不会被删除。"
        );
        assert_eq!(
            dialog_message(Language::English),
            "Delete all screenshot history? Saved files will be kept."
        );
        assert_eq!(
            dialog_button(DialogButton::Cancel, Language::Chinese),
            "取消"
        );
        assert_eq!(preview_empty_title(Language::Chinese), "暂无截图历史");
        assert!(preview_empty_hint(false, Language::Chinese).contains("开关"));
        assert_eq!(recording_status(true, Language::Chinese), "已开启历史记录");
        assert_eq!(completed_status("Clear", Language::Chinese), "已清空历史");
        assert_eq!(failed_message("Delete", Language::Chinese), "删除失败");
        assert_eq!(error_read(Language::English), "Cannot read history");
    }

    /// 【截图历史测试】【时间本地化】验证中文时间带月日单位而英文保持紧凑数字格式
    #[test]
    fn timestamp_uses_language_specific_layout() {
        let created = chrono::DateTime::from_timestamp(1_700_000_000, 0).unwrap();
        assert!(timestamp(created, Language::Chinese).contains('月'));
        assert!(timestamp(created, Language::English).contains('-'));
    }
}
