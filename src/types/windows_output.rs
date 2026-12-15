//! 【Windows输出】【捕获几何】全桌面统一使用物理坐标，原生显示器DPI保留在设备描述中

use crate::backend::windows::native::Monitor;

#[derive(Clone, Debug)]
pub struct Mode {
    pub current: bool,
    pub dimensions: (i32, i32),
}

#[derive(Clone, Debug)]
pub struct Info {
    pub id: isize,
    pub name: Option<String>,
    pub description: Option<String>,
    pub location: (i32, i32),
    pub logical_position: Option<(i32, i32)>,
    pub logical_size: Option<(i32, i32)>,
    pub modes: Vec<Mode>,
}

#[derive(Clone, Debug)]
pub struct Output {
    pub native: Monitor,
    pub info: Info,
}

impl Output {
    /// 【Windows输出】【设备投影】按native构造共享捕获描述，返回按DPI换算的逻辑布局和独立物理像素网格
    pub fn new(native: Monitor) -> Self {
        let bounds = native.bounds;
        let physical = (bounds.width as i32, bounds.height as i32);
        let scale = f64::from(scale_of(native.dpi));
        let logical_position = (
            (f64::from(bounds.left) / scale).round() as i32,
            (f64::from(bounds.top) / scale).round() as i32,
        );
        let logical_size = (
            (f64::from(bounds.width) / scale).round().max(1.0) as i32,
            (f64::from(bounds.height) / scale).round().max(1.0) as i32,
        );
        Self {
            info: Info {
                id: native.handle,
                name: Some(native.name.clone()),
                description: Some(native.name.clone()),
                location: (bounds.left, bounds.top),
                logical_position: Some(logical_position),
                logical_size: Some(logical_size),
                modes: vec![Mode {
                    current: true,
                    dimensions: physical,
                }],
            },
            native,
        }
    }

    /// 【Windows输出】【逻辑尺寸】优先读取逻辑尺寸描述，缺失时采用当前物理模式尺寸
    pub fn logical_size(&self) -> Option<(i32, i32)> {
        self.info.logical_size.or_else(|| {
            self.info
                .modes
                .iter()
                .find(|mode| mode.current)
                .map(|mode| mode.dimensions)
        })
    }

    /// 【Windows输出】【像素比例】无参数，返回该显示器DPI对应的界面比例，原图捕获与导出仍使用物理像素
    pub fn scale(&self) -> f32 {
        scale_of(self.native.dpi)
    }
}

/// 【Windows输出】【比例换算】按dpi返回受限的界面比例，避免异常DPI放大或缩小到不可用尺寸
fn scale_of(dpi: u32) -> f32 {
    (dpi as f32 / 96.0).clamp(0.25, 8.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::windows::native::Bounds;

    /// 【Windows输出测试】【逻辑布局】无参数，验证150%显示器使用逻辑尺寸、物理模式与换算位置
    #[test]
    fn logical_geometry_follows_monitor_dpi() {
        let output = Output::new(Monitor {
            handle: 1,
            name: "DISPLAY1".into(),
            bounds: Bounds {
                left: 1920,
                top: 0,
                width: 2880,
                height: 1620,
            },
            dpi: 144,
            primary: true,
        });
        assert_eq!(output.scale(), 1.5);
        assert_eq!(output.info.logical_position, Some((1280, 0)));
        assert_eq!(output.logical_size(), Some((1920, 1080)));
        assert_eq!(output.info.modes[0].dimensions, (2880, 1620));
    }
}
