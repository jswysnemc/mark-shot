//! 【录制边框】【坐标转换】按实际视频帧和输出尺寸计算外侧线条，始终留出采样间距

use tiny_skia::IntRect;

/// 【录制边框】【外侧定位】将物理裁剪框 crop 从视频尺寸 frame 换算至桌面尺寸 screen，返回屏幕内且不进入录制范围的边线
pub(super) fn edges(crop: [u32; 4], frame: (u32, u32), screen: (i32, i32)) -> Vec<IntRect> {
    let [x, y, w, h] = crop;
    if w == 0
        || h == 0
        || x.saturating_add(w) > frame.0
        || y.saturating_add(h) > frame.1
        || screen.0 <= 0
        || screen.1 <= 0
    {
        return Vec::new();
    }
    // 1. 【录制边框】【向外取整】分数缩放时先包住全部录制像素，四周再留下两个单位的空隙
    let sx = f64::from(screen.0) / f64::from(frame.0);
    let sy = f64::from(screen.1) / f64::from(frame.1);
    let left = (f64::from(x) * sx).floor() as i32 - 2;
    let top = (f64::from(y) * sy).floor() as i32 - 2;
    let right = (f64::from(x + w) * sx).ceil() as i32 + 2;
    let bottom = (f64::from(y + h) * sy).ceil() as i32 + 2;
    // 2. 【录制边框】【屏幕裁切】贴近显示器边缘时裁掉不可见部分，避免越界显示到相邻屏幕
    let screen = IntRect::from_ltrb(0, 0, screen.0, screen.1).unwrap();
    [
        IntRect::from_ltrb(left - 2, top - 2, right + 2, top),
        IntRect::from_ltrb(left - 2, bottom, right + 2, bottom + 2),
        IntRect::from_ltrb(left - 2, top, left, bottom),
        IntRect::from_ltrb(right, top, right + 2, bottom),
    ]
    .into_iter()
    .flatten()
    .filter_map(|edge| edge.intersect(&screen))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【录制边框测试】【分数缩放】四条线均位于向外取整后的录制范围以外，转屏时按两个轴分别换算
    #[test]
    fn fractional_edges_stay_outside_capture() {
        let edges = edges([101, 87, 800, 620], (1920, 1080), (1536, 864));
        let crop = IntRect::from_ltrb(80, 69, 721, 566).unwrap();
        assert_eq!(edges.len(), 4);
        assert!(edges.iter().all(|edge| edge.intersect(&crop).is_none()));
        assert_eq!(edges[0].bottom(), 67);
        assert_eq!(edges[3].left(), 723);
    }

    /// 【录制边框测试】【边界裁切】贴边时只显示有空隙的边，全屏与无效目标不创建窗口
    #[test]
    fn omit_edges_at_monitor_limits() {
        let visible = |crop| edges(crop, (800, 600), (800, 600));
        assert_eq!(visible([0, 0, 200, 100]).len(), 2);
        assert!(visible([0, 0, 800, 600]).is_empty());
        assert!(visible([900, 0, 2, 2]).is_empty());
    }
}
