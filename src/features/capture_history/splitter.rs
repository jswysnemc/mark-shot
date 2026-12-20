//! 【截图历史】【水平分隔】管理固定左栏、最小预览及按下位置，不改变原图比例

use super::layout::PANE_GAP;

const MIN_LIST: f32 = 184.0;
const MIN_PREVIEW: f32 = 170.0;

#[derive(Clone, Copy)]
pub(super) struct Drag {
    origin: f64,
    width: f32,
}

/// 【截图历史】【分隔夹紧】把 width 限制在 body_width 内，返回预留卡片间隔与两侧最小宽度后的左栏宽度
pub(super) fn clamp(width: f32, body_width: f32) -> f32 {
    let available = (body_width - PANE_GAP).max(MIN_LIST + MIN_PREVIEW);
    width.clamp(MIN_LIST, (available - MIN_PREVIEW).max(MIN_LIST))
}

impl Drag {
    /// 【截图历史】【分隔开始】记录 position 的横坐标与当前 width，返回本次拖动状态
    pub fn new(position: (f64, f64), width: f32) -> Self {
        Self {
            origin: position.0,
            width,
        }
    }

    /// 【截图历史】【分隔移动】按 position 及 body_width 返回夹紧后的左栏宽度，不累积四舍五入误差
    pub fn width(self, position: (f64, f64), body_width: f32) -> f32 {
        clamp(self.width + (position.0 - self.origin) as f32, body_width)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【截图历史测试】【分隔边界】极端拖动保留两侧最小尺寸与卡片间隔，反向移动从原按下点计算，无参数、无返回值
    #[test]
    fn split_drag_retains_both_panes_and_does_not_drift() {
        let drag = Drag::new((200.0, 100.0), 200.0);
        assert_eq!(drag.width((-100.0, 100.0), 408.0), 184.0);
        assert_eq!(drag.width((900.0, 100.0), 408.0), 228.0);
        assert_eq!(drag.width((210.0, 100.0), 408.0), 210.0);
        assert_eq!(drag.width((200.0, 100.0), 408.0), 200.0);
        assert_eq!(clamp(264.0, 704.0), 264.0);
        assert_eq!(clamp(264.0, 408.0), 228.0);
    }
}
