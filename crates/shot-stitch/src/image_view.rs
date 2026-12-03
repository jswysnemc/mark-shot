//! 【长图拼接】【只读视图】按显示坐标借用长图或已交付图像像素，横轴零拷贝交换坐标

use crate::Axis;
use crate::long_image::LongImage;
use shot_image::Image;

#[derive(Clone, Copy)]
enum Source<'a> {
    Long(&'a LongImage),
    Image(&'a Image),
}

#[derive(Clone, Copy)]
pub struct StitchedView<'a> {
    source: Source<'a>,
    axis: Axis,
}

impl<'a> StitchedView<'a> {
    /// 【长图拼接】【长图视图构造】按借用的长图 long 与方向 axis 构造只读显示视图并返回
    pub(crate) fn from_long(long: &'a LongImage, axis: Axis) -> Self {
        Self {
            source: Source::Long(long),
            axis,
        }
    }

    /// 【长图拼接】【图像视图构造】按借用的图像 image 与方向 axis 构造只读显示视图并返回
    pub(crate) fn from_image(image: &'a Image, axis: Axis) -> Self {
        Self {
            source: Source::Image(image),
            axis,
        }
    }

    /// 【长图拼接】【显示宽度】返回输出坐标系下的图像宽度，横轴对应内部高度
    pub fn width(self) -> i32 {
        let (width, height) = match self.source {
            Source::Long(long) => (long.width(), long.height()),
            Source::Image(image) => (image.width(), image.height()),
        };
        match self.axis {
            Axis::Vertical => width,
            Axis::Horizontal => height,
        }
    }

    /// 【长图拼接】【显示高度】返回输出坐标系下的图像高度，横轴对应内部宽度
    pub fn height(self) -> i32 {
        let (width, height) = match self.source {
            Source::Long(long) => (long.width(), long.height()),
            Source::Image(image) => (image.width(), image.height()),
        };
        match self.axis {
            Axis::Vertical => height,
            Axis::Horizontal => width,
        }
    }

    /// 【长图拼接】【像素读取】按显示坐标 x、y 返回端帧还原后的原始 ARGB 像素，越界触发断言
    pub fn pixel(self, x: i32, y: i32) -> u32 {
        assert!(x >= 0 && x < self.width() && y >= 0 && y < self.height());
        match (self.source, self.axis) {
            (Source::Long(long), Axis::Vertical) => long.resolved_pixel(x, y),
            (Source::Long(long), Axis::Horizontal) => long.resolved_pixel(y, x),
            (Source::Image(image), Axis::Vertical) => image.row(y)[x as usize],
            (Source::Image(image), Axis::Horizontal) => image.row(x)[y as usize],
        }
    }
}
