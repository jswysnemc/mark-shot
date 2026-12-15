pub(super) use crate::theme::window::Palette;

#[cfg(test)]
mod tests {
    use super::*;

    /// 【结果主题测试】【暗色层次】暗色调色板保持中性炭灰底色、卡片分层与白字强调对比，无参数、无返回值
    #[test]
    fn dark_palette_uses_elevated_neutral_surfaces() {
        let palette = Palette::new(false);
        assert_ne!(palette.window, palette.base);
        assert!(palette.base.0 > palette.window.0);
        assert!(palette.alternate.0 > palette.base.0);
        assert_eq!(palette.on_accent, crate::theme::Rgba(255, 255, 255, 255));
    }
}
