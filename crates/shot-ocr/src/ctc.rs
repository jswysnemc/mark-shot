//! 【文字识别引擎】【CTC解码】按行解析 PaddleOCR 字典，贪心解码 CTC 序列并输出逐字符归一化位置

use std::path::Path;

use crate::EngineError;

/// 【文字识别引擎】【字符集】按索引映射 CTC 类别编号，索引 0 为 blank，末尾附带空格 token
#[derive(Debug, Clone)]
pub struct Charset {
    tokens: Vec<String>,
}

impl Charset {
    /// 【文字识别引擎】【字典文件读取】从 UTF-8 字典文件 path 加载并构建 CTC 字符集
    pub fn from_file(path: &Path) -> Result<Self, EngineError> {
        let content = std::fs::read_to_string(path).map_err(|error| {
            EngineError::new(format!(
                "failed to read OCR dictionary {}: {error}",
                path.display()
            ))
        })?;
        Self::parse(&content)
    }

    /// 【文字识别引擎】【字典解析】按行解析字典文本 content，保留多码点符号与空白字符，返回字符集
    pub fn parse(content: &str) -> Result<Self, EngineError> {
        // 1. 【文字识别引擎】【字典解析】索引 0 固定为 CTC blank 占位
        let mut tokens = Vec::with_capacity(content.lines().count() + 2);
        tokens.push(String::new());
        // 2. 【文字识别引擎】【字典解析】逐行保留原始字符，避免按标量拆散国旗等多码点符号
        for line in content.lines() {
            tokens.push(line.to_owned());
        }
        // 3. 【文字识别引擎】【字典解析】末尾追加 PaddleOCR 的空格类别 token
        tokens.push(" ".to_owned());
        if tokens.len() < 3 {
            return Err(EngineError::new("OCR dictionary is empty"));
        }
        Ok(Self { tokens })
    }

    /// 【文字识别引擎】【类别查询】根据类别索引 index 返回对应字符串，越界或 blank 返回空
    #[inline]
    pub fn get(&self, index: usize) -> Option<&str> {
        if index == 0 {
            return None;
        }
        self.tokens.get(index).map(String::as_str)
    }

    /// 【文字识别引擎】【字符集大小】无参数，返回包含 blank 与尾部空格的总类别数
    pub fn len(&self) -> usize {
        self.tokens.len()
    }

    /// 【文字识别引擎】【判空检查】无参数，返回字符集是否无有效符号
    pub fn is_empty(&self) -> bool {
        self.tokens.len() <= 2
    }
}

/// 【文字识别引擎】【识别结果】保存单行文本、平均置信度与每个字符在裁切宽度内的归一化中心位置 (0..=1)
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Recognition {
    pub text: String,
    pub confidence: f32,
    pub char_positions: Vec<f32>,
}

/// 【文字识别引擎】【CTC解码】根据输出 logits、形状 shape、字符集 charset 与有效宽度占比 valid_width_ratio 返回识别结果
pub(crate) fn decode(
    logits: &[f32],
    shape: &[usize],
    charset: &Charset,
    valid_width_ratio: f32,
) -> Result<Recognition, EngineError> {
    let (seq_len, num_classes) = match shape {
        [1, seq_len, num_classes] => (*seq_len, *num_classes),
        [seq_len, num_classes] => (*seq_len, *num_classes),
        _ => {
            return Err(EngineError::new(format!(
                "unexpected CTC output shape: {shape:?}"
            )));
        }
    };
    if seq_len == 0 || num_classes == 0 || logits.len() < seq_len * num_classes {
        return Ok(Recognition::default());
    }

    let valid_steps = ((seq_len as f32 * valid_width_ratio.clamp(0.0, 1.0)).ceil() as usize)
        .clamp(1, seq_len) as f32;

    let mut text = String::new();
    let mut char_positions = Vec::new();
    let mut score_sum = 0.0f32;
    let mut token_count = 0usize;
    let mut prev_idx = 0usize;

    // 1. 【文字识别引擎】【CTC解码】遍历每个时间步执行 argmax 并应用去重与去 blank 规则
    for t in 0..seq_len {
        let row = &logits[t * num_classes..(t + 1) * num_classes];
        let mut best_idx = 0usize;
        let mut best_prob = f32::NEG_INFINITY;
        for (idx, &val) in row.iter().enumerate() {
            if !val.is_finite() {
                return Err(EngineError::new(format!(
                    "non-finite recognition output at timestep {t}, class {idx}"
                )));
            }
            if val > best_prob {
                best_prob = val;
                best_idx = idx;
            }
        }

        if best_idx != 0
            && best_idx != prev_idx
            && let Some(token) = charset.get(best_idx)
            && !token.is_empty()
        {
            let pos = ((t as f32 + 0.5) / valid_steps).clamp(0.0, 1.0);
            for ch in token.chars() {
                text.push(ch);
                char_positions.push(pos);
            }
            score_sum += best_prob;
            token_count += 1;
        }
        prev_idx = best_idx;
    }

    // 2. 【文字识别引擎】【CTC解码】汇总整行平均置信度
    let confidence = if token_count == 0 {
        0.0
    } else {
        score_sum / token_count as f32
    };

    Ok(Recognition {
        text,
        confidence,
        char_positions,
    })
}
