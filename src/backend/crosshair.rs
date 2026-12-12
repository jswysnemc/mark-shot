//! 【截图光标】【像素样式】四段红色短线与单像素定位点，间隙和背景均透明

pub(super) const RED: [u8; 3] = [239, 48, 48];
pub(super) const SIZE: u32 = 23;
pub(super) const HOT: u32 = SIZE / 2;
pub(super) const STROKES: [(u32, u32, u32, u32); 5] = [
    (HOT - 1, 0, 3, 7),
    (HOT - 1, SIZE - 7, 3, 7),
    (0, HOT - 1, 7, 3),
    (SIZE - 7, HOT - 1, 7, 3),
    (HOT, HOT, 1, 1),
];

/// 【截图光标】【指针像素】无参数，返回与原生掩码使用相同笔画的透明底 RGBA 图像
pub(super) fn pixels() -> Vec<u8> {
    let mut pixels = vec![0; (SIZE * SIZE * 4) as usize];
    for (x, y, width, height) in STROKES {
        for row in y..y + height {
            for col in x..x + width {
                let offset = ((row * SIZE + col) * 4) as usize;
                pixels[offset..offset + 4].copy_from_slice(&[RED[0], RED[1], RED[2], 255]);
            }
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【截图光标测试】【中心定位】四条短线和一个定位点均为纯红色，白边和中心周围保持透明
    #[test]
    fn crosshair_matches_the_four_strokes_and_single_dot() {
        let data = pixels();
        let pixel = |x, y| &data[((y * SIZE + x) * 4) as usize..][..4];
        assert_eq!(pixel(HOT, HOT), [239, 48, 48, 255]);
        assert_eq!(
            data.as_chunks::<4>().0.iter().filter(|p| p[3] != 0).count(),
            85
        );
        for y in 0..SIZE {
            for x in 0..SIZE {
                let (dx, dy) = (x.abs_diff(HOT), y.abs_diff(HOT));
                let visible = (dx == 0 && dy == 0) || (dx.min(dy) <= 1 && dx.max(dy) >= 5);
                assert_eq!(
                    pixel(x, y),
                    if visible { [239, 48, 48, 255] } else { [0; 4] }
                );
            }
        }
    }
}
