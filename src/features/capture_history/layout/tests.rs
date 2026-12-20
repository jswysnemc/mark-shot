//! 【截图历史测试】【响应式布局】窗口缩放不挤压操作栏，卡片分区与页脚始终可达

use super::*;

/// 【截图历史测试】【布局边界】多种宽高与左栏宽度下验证按钮、卡片和页脚均在窗口内且互不重叠
#[test]
fn responsive_history_keeps_controls_and_cards_accessible() {
    for width in [440, 620, 720, 1280] {
        for height in [320, 480, 720] {
            for left in [120.0, 264.0, 1000.0] {
                let layout = Layout::with_options((width, height), left);
                assert_eq!(layout.buttons.len(), 9);
                assert!(layout.list.width() >= 184.0 - 0.01);
                assert!(layout.preview.width() >= 170.0 - 0.01);
                assert_eq!(layout.list.y(), layout.preview.y());
                assert_eq!(layout.list.height(), layout.preview.height());
                assert!((layout.preview.x() - layout.list.right() - PANE_GAP).abs() < 0.01);
                assert!(layout.splitter.intersect(&layout.list).is_none());
                assert!(layout.splitter.intersect(&layout.preview).is_none());
                assert!(layout.rows() >= 1);
                for (index, (control, bounds)) in layout.buttons.iter().enumerate() {
                    assert!(
                        bounds.x() >= 0.0 && bounds.right() <= width as f32,
                        "{control:?} horizontally outside at width={width}: {bounds:?}"
                    );
                    assert!(
                        bounds.y() >= 0.0 && bounds.bottom() <= height as f32,
                        "{control:?} vertically outside at height={height}: {bounds:?}"
                    );
                    assert!(
                        bounds.bottom() <= layout.list.y() || bounds.y() >= layout.list.bottom(),
                        "{control:?} overlaps body cards: {bounds:?}"
                    );
                    for (other, rect) in layout.buttons.iter().skip(index + 1) {
                        assert!(
                            bounds.intersect(rect).is_none(),
                            "{control:?} overlaps {other:?}: {bounds:?} vs {rect:?}"
                        );
                    }
                    assert_eq!(
                        layout.control((f64::from(bounds.x() + 1.0), f64::from(bounds.y() + 1.0))),
                        Some(*control)
                    );
                }
                for control in [
                    Control::Copy,
                    Control::Edit,
                    Control::Reselect,
                    Control::Pin,
                    Control::Save,
                    Control::Delete,
                ] {
                    let bounds = layout
                        .buttons
                        .iter()
                        .find(|(kind, _)| *kind == control)
                        .unwrap()
                        .1;
                    assert_eq!(bounds.height(), 30.0);
                    assert!(bounds.bottom() < layout.list.y());
                }
                let enabled = layout
                    .buttons
                    .iter()
                    .find(|(kind, _)| *kind == Control::Enabled)
                    .unwrap()
                    .1;
                let clear = layout
                    .buttons
                    .iter()
                    .find(|(kind, _)| *kind == Control::Clear)
                    .unwrap()
                    .1;
                assert!(enabled.y() >= layout.list.bottom() && clear.y() >= layout.list.bottom());
                if let Some(status) = layout.status {
                    assert!(status.x() >= enabled.right());
                    assert!(status.right() <= clear.x());
                }
            }
        }
    }
}

/// 【截图历史测试】【响应式头部】验证宽窗口合并标题与操作栏节省纵向空间，窄窗口自动换到双行
#[test]
fn wide_layout_merges_header_while_narrow_layout_wraps() {
    let wide = Layout::with_options((1280, 480), DEFAULT_LEFT_WIDTH);
    let narrow = Layout::with_options((440, 480), DEFAULT_LEFT_WIDTH);
    assert!(wide.single_row);
    assert!(!narrow.single_row);
    assert!(wide.list.y() < narrow.list.y());
    assert!(wide.preview.width() > 900.0);
    assert!(narrow.preview.width() >= 170.0 - 0.01);
    assert!(Layout::with_options((720, 480), DEFAULT_LEFT_WIDTH).single_row);
}
