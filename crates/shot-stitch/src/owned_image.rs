//! 【长图拼接】【所有权交接】封装已还原的完整长图，提供逐行编码回调与 RGBA 缓冲写入能力

use crate::Axis;
use shot_image::{Image, ImageError};

pub struct StitchedImage {
    image: Image,
    axis: Axis,
}

impl StitchedImage {
    /// 【长图拼接】【交接对象构造】按内部垂直像素图 image 与方向 axis 构造拥有所有权的交付对象并返回
    pub(crate) fn new(image: Image, axis: Axis) -> Self {
        Self { image, axis }
    }

    /// 【长图拼接】【显示宽度】返回最终图像显示宽度，横轴使用内部行数
    pub fn width(&self) -> i32 {
        match self.axis {
            Axis::Vertical => self.image.width(),
            Axis::Horizontal => self.image.height(),
        }
    }

    /// 【长图拼接】【显示高度】返回最终图像显示高度，横轴使用内部行宽
    pub fn height(&self) -> i32 {
        match self.axis {
            Axis::Vertical => self.image.height(),
            Axis::Horizontal => self.image.width(),
        }
    }

    /// 【长图拼接】【只读视图】返回当前已拥有图像的显示坐标只读视图
    pub fn view(&self) -> crate::StitchedView<'_> {
        crate::StitchedView::from_image(&self.image, self.axis)
    }

    /// 【长图拼接】【逐行交付】按显示顺序向回调 write 传递每行 ARGB 像素切片，返回回调错误或 Ok
    pub fn for_each_row<Error>(
        self,
        mut write: impl FnMut(&[u32]) -> Result<(), Error>,
    ) -> Result<(), Error> {
        match self.axis {
            Axis::Vertical => {
                for y in 0..self.image.height() {
                    write(self.image.row(y))?;
                }
            }
            Axis::Horizontal => {
                let height = self.image.height() as usize;
                let mut row = vec![0; height];
                for column in 0..self.image.width() as usize {
                    for (index, pixel) in row.iter_mut().enumerate() {
                        *pixel = self.image.row(index as i32)[column];
                    }
                    write(&row)?;
                }
            }
        }
        Ok(())
    }

    /// 【长图拼接】【转换 RGBA】消费当前图像并将全部像素按显示顺序写入不透明 RGBA 切片 target，返回尺寸校验结果
    pub fn write_rgba(self, target: &mut [u8]) -> Result<(), ImageError> {
        let width = self.width() as usize;
        let height = self.height() as usize;
        if width
            .checked_mul(height)
            .and_then(|pixels| pixels.checked_mul(4))
            != Some(target.len())
        {
            return Err(ImageError::BufferTooSmall);
        }
        let internal_height = self.image.height() as usize;
        for row in 0..internal_height {
            for (x, &value) in self.image.row(row as i32).iter().enumerate() {
                let output = match self.axis {
                    Axis::Vertical => row * width + x,
                    Axis::Horizontal => x * width + row,
                } * 4;
                target[output..output + 4].copy_from_slice(&[
                    (value >> 16) as u8,
                    (value >> 8) as u8,
                    value as u8,
                    255,
                ]);
            }
        }
        Ok(())
    }
}
