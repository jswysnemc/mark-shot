//! 【截图光标】【像素样式】使用白色轮廓与红色十字，在深浅背景上保留清晰定位点

pub(super) const RED: [u8; 3] = [239, 48, 48];
pub(super) const SIZE: u32 = 25;
pub(super) const HOT: u32 = SIZE / 2;

/// 【截图光标】【指针像素】无参数，返回透明底 RGBA 十字，四臂与中心之间留出采样空隙
pub(super) fn pixels() -> Vec<u8> {
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x.abs_diff(HOT);
            let dy = y.abs_diff(HOT);
            let (along, across) = (dx.max(dy), dx.min(dy));
            let color = if along == 0 || (across <= 1 && (5..HOT).contains(&along)) {
                [RED[0], RED[1], RED[2], 255]
            } else if along == 1 || (along >= 4 && across <= 2) {
                [255; 4]
            } else {
                [0; 4]
            };
            pixels.extend_from_slice(&color);
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【截图光标测试】【中心定位】中心与四臂为红色，轮廓不透明，取色位置周围留空
    #[test]
    fn crosshair_keeps_the_hotspot_centered() {
        let data = pixels();
        let pixel = |x, y| &data[((y * SIZE + x) * 4) as usize..][..4];
        assert_eq!(pixel(HOT, HOT), [239, 48, 48, 255]);
        assert_eq!(pixel(2, HOT), pixel(HOT, HOT));
        assert_eq!(pixel(2, HOT + 2), [255; 4]);
        assert_eq!(pixel(HOT, HOT + 3), [0; 4]);
        assert_eq!(pixel(0, 0), [0; 4]);
    }
}
