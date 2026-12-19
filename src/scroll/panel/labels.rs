//! 【滚动截图】【状态读数】统一状态文案与长度、拼接增量读数，避免绘制层重复判断

use crate::scroll::session::ScrollSession;

/// 【滚动截图】【状态文字】按 status 返回当前界面语言文案，无其他参数
pub(super) fn status_text(status: &str) -> &str {
    if crate::ui::language::Language::current() != crate::ui::language::Language::Chinese {
        return status;
    }
    match status {
        "Waiting for scroll" => "等待滚动",
        "Capturing" => "正在捕获",
        "Paused" => "已暂停",
        "Capture paused" => "捕获已暂停",
        "Capture error" => "捕获错误",
        "No overlap; scroll back slowly" => "重叠不足，请缓慢回退",
        "Dragging region" => "正在移动区域",
        "Region adjusted" => "区域已调整",
        _ => status,
    }
}

/// 【滚动截图】【拼接数值】按 session 当前总长度与最近新增像素生成读数文本，返回格式化字符串
pub fn metric_text(session: &ScrollSession) -> String {
    let (base, delta) = metric_parts(session);
    match delta {
        Some(delta) => format!("{base} {delta}"),
        None => base,
    }
}

/// 【滚动截图】【读数分段】按 session 返回总长度与可选新增增量，供状态头分别排版
pub(super) fn metric_parts(session: &ScrollSession) -> (String, Option<String>) {
    let base = session.length_label();
    if base.is_empty() {
        return (base, None);
    }
    let delta = (session.frame_count > 1 && session.last_append > 0)
        .then(|| format!("+{}", session.last_append));
    (base, delta)
}
