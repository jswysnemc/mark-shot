//! 【滚动截图】【捕获范围】暖黄色圆角框独立表达最近捕获帧，不随细节浏览位置移动

use crate::{
    renderer::{Painter, paths::rounded_rect_path},
    theme::Rgba,
};
use tiny_skia::{Rect, Stroke};

const CAPTURE_BORDER: Rgba = Rgba(245, 196, 48, 235);
const CAPTURE_FILL: Rgba = Rgba(245, 196, 48, 34);
const MARKER_RADIUS: f32 = 3.0;

/// 【滚动截图】【范围映射】按overview、length、horizontal与range返回裁切后的捕获框，未匹配或范围外返回空值
pub(super) fn rect(
    overview: Rect,
    length: f32,
    horizontal: bool,
    range: (i32, i32),
) -> Option<Rect> {
    if !length.is_finite() || length <= 0.0 || range.1 <= 0 {
        return None;
    }
    let start = (range.0 as f32).clamp(0.0, length);
    let end = ((i64::from(range.0) + i64::from(range.1)) as f32).clamp(0.0, length);
    if end <= start {
        return None;
    }
    let (x, y, width, height) = if horizontal {
        (
            overview.left() + (overview.width() * start / length).round(),
            overview.top(),
            (overview.width() * (end - start) / length).round().max(3.0),
            overview.height(),
        )
    } else {
        (
            overview.left(),
            overview.top() + (overview.height() * start / length).round(),
            overview.width(),
            (overview.height() * (end - start) / length)
                .round()
                .max(3.0),
        )
    };
    Rect::from_xywh(x, y, width, height)?.intersect(&overview)
}

/// 【滚动截图】【黄色标记】按捕获原图区间绘制圆角暖黄色边框及低透明度填充，不分配长图缓冲
pub(super) fn draw(
    p: &mut Painter<'_>,
    overview: Rect,
    length: f32,
    horizontal: bool,
    range: (i32, i32),
) {
    if let Some(marker) = rect(overview, length, horizontal, range) {
        let radius = MARKER_RADIUS
            .min(marker.width() * 0.5)
            .min(marker.height() * 0.5);
        p.fill_rounded(marker, radius, CAPTURE_FILL);
        if let Some(path) = rounded_rect_path(&marker, radius, true, true, true, true) {
            p.stroke_path(
                &path,
                CAPTURE_BORDER,
                &Stroke {
                    width: 2.0,
                    ..Default::default()
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// 【滚动截图测试】【双向范围】无参数，纵横映射、负起点和越界区间保持有效概览范围，无返回值
    #[test]
    fn ranges_follow_source_coordinates_and_clip_to_overview() {
        let area = Rect::from_xywh(10.0, 20.0, 100.0, 200.0).unwrap();
        assert_eq!(
            rect(area, 1000.0, false, (400, 200)).unwrap(),
            Rect::from_xywh(10.0, 100.0, 100.0, 40.0).unwrap()
        );
        assert_eq!(
            rect(area, 1000.0, true, (400, 200)).unwrap(),
            Rect::from_xywh(50.0, 20.0, 20.0, 200.0).unwrap()
        );
        assert_eq!(
            rect(area, 1000.0, false, (-50, 100)).unwrap().height(),
            10.0
        );
        assert!(rect(area, 1000.0, false, (1100, 100)).is_none());
        assert!(rect(area, 0.0, false, (0, 100)).is_none());
    }

    /// 【滚动截图测试】【暖黄标记色域】锁定最近捕获框边线颜色，确保外部连续边线检测仍可识别
    #[test]
    fn capture_marker_color_stays_in_detection_range() {
        let Rgba(red, green, blue, alpha) = CAPTURE_BORDER;
        assert!(alpha >= 220);
        assert!(red > 180 && green > 150 && green < 235 && blue < 110);
    }
}
