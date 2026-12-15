//! 【录制配置】【AV1 参数】只允许视频编码选项，容器、音轨和文件路径由录制会话管理

use super::Recording;

impl Recording {
    /// 【录制配置】【成品编码】无参数，返回本次视频是否需要转码为 AV1
    pub(crate) fn export_av1(&self) -> bool {
        self.video_codec == "av1" && self.format != "gif"
    }

    /// 【录制配置】【质量参数】无参数，按录制质量和用户选项返回 libaom 的参数列表或校验错误
    pub(crate) fn av1_options(&self) -> Result<Vec<String>, String> {
        let crf = match self.quality.as_str() {
            "high" => "24",
            "efficient" => "38",
            _ => "31",
        };
        let mut options = std::collections::BTreeMap::from([
            ("-cpu-used", "6"),
            ("-crf", crf),
            ("-b:v", "0"),
            ("-row-mt", "1"),
        ]);
        let mut fields = self.ffmpeg_args.split_whitespace();
        while let Some(key) = fields.next() {
            let value = fields
                .next()
                .ok_or_else(|| format!("{key} 缺少参数 / Missing value"))?;
            let range = match key {
                "-crf" => 0..=63,
                "-cpu-used" => 0..=8,
                "-threads" => 1..=64,
                "-row-mt" => 0..=1,
                "-g" => 1..=10000,
                "-b:v" => 0..=1_000_000_000,
                _ => return Err(format!("不支持的 AV1 参数 / Unsupported AV1 option: {key}")),
            };
            let number = if key == "-b:v" {
                let (digits, scale) = match value.as_bytes().last() {
                    Some(b'k' | b'K') => (&value[..value.len() - 1], 1000),
                    Some(b'M') => (&value[..value.len() - 1], 1_000_000),
                    _ => (value, 1),
                };
                digits
                    .parse::<u32>()
                    .ok()
                    .and_then(|n| n.checked_mul(scale))
            } else {
                value.parse::<u32>().ok()
            };
            if !number.is_some_and(|n| range.contains(&n)) {
                return Err(format!(
                    "无效的 AV1 参数 / Invalid AV1 option: {key} {value}"
                ));
            }
            options.insert(key, value);
        }
        Ok(options
            .into_iter()
            .flat_map(|(key, value)| [key.to_owned(), value.to_owned()])
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【录制配置测试】【选项边界】无参数，验证用户质量覆盖、非法选项拒绝以及 GIF 独立导出
    #[test]
    fn av1_only_accepts_bounded_encoder_options() {
        let mut config = Recording {
            video_codec: "av1".into(),
            ffmpeg_args: "-crf 19 -cpu-used 4 -b:v 3M".into(),
            ..Default::default()
        };
        config.validate().unwrap();
        let args = config.av1_options().unwrap();
        assert!(args.windows(2).any(|pair| pair == ["-crf", "19"]));
        assert!(!args.iter().any(|value| value == "31"));
        for invalid in [
            "-crf",
            "-crf 64",
            "-cpu-used -1",
            "-i other",
            "-b:v 10000M",
            "-threads 0",
            "-crf 20 file.mkv",
        ] {
            config.ffmpeg_args = invalid.into();
            assert!(config.validate().is_err(), "{invalid}");
        }
        config.format = "gif".into();
        assert!(!config.export_av1());
        config.validate().unwrap();
    }
}
