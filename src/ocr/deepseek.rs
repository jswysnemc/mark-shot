//! 【识别引擎】【DeepSeek】把截图交给云端 OCR 接口，并把归一化坐标还原为画布坐标

use std::time::Duration;

use tiny_skia::Rect;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use super::{CANCELLED, OcrBackend, OcrError, OcrImage, OcrLine, OcrText};

/// 【识别引擎】【默认地址】无参数，返回 DeepSeek OCR 接口地址
const ENDPOINT: &str = "https://api.deepseek.com/v1/tools/ocr";
/// 【识别引擎】【默认用途】无参数，返回逐页输出坐标标记的识别方式
const PURPOSE: &str = "rich_layout_recognition";
/// 【识别引擎】【密钥覆盖】无参数，返回优先于配置文件的 API Key 环境变量名
pub const API_KEY_ENV: &str = "MARK_SHOT_DEEPSEEK_API_KEY";
const BOUNDARY: &str = "mark-shot-ocr-boundary";
const TIMEOUT: Duration = Duration::from_secs(120);

pub struct Backend {
    endpoint: String,
    api_key: String,
    purpose: String,
}

impl Backend {
    /// 【识别引擎】【配置读取】无参数，按配置与 API Key 环境变量创建后端，缺少密钥时返回错误
    pub fn new() -> Result<Self, OcrError> {
        let config = crate::config::preferences::current();
        let deepseek = &config.ocr.deepseek;
        let api_key = std::env::var(API_KEY_ENV)
            .ok()
            .filter(|key| !key.trim().is_empty())
            .unwrap_or_else(|| deepseek.api_key.clone());
        if api_key.trim().is_empty() {
            return Err("DeepSeek OCR 需要 API Key；填写 [ocr.deepseek].api_key 或设置 MARK_SHOT_DEEPSEEK_API_KEY".into());
        }
        Ok(Self {
            endpoint: if deepseek.endpoint.trim().is_empty() {
                ENDPOINT.into()
            } else {
                deepseek.endpoint.clone()
            },
            api_key,
            purpose: if deepseek.purpose.trim().is_empty() {
                PURPOSE.into()
            } else {
                deepseek.purpose.clone()
            },
        })
    }
}

impl OcrBackend for Backend {
    /// 【识别引擎】【云端识别】按 image 调用 OCR 接口，返回画布坐标的文本行，取消时提前结束
    fn recognize(
        &self,
        image: OcrImage,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<OcrText, OcrError> {
        if cancelled() {
            return Err(CANCELLED.into());
        }
        let file = encode(&image)?;
        let pages = self.post(&self.purpose, &file, cancelled)?;
        let mut lines: Vec<OcrLine> = pages
            .iter()
            .flat_map(|page| parse_page(page, image.width, image.height, image.origin))
            .collect();
        // 1. 【识别引擎】【纯文本回退】画面不是文档排版时接口可能只返回 image 标记，或把界面元素拆成大量重复短块
        if lines.is_empty() || degenerate(&lines) {
            let pages = if self.purpose == "text_recognition" {
                pages
            } else {
                self.post("text_recognition", &file, cancelled)?
            };
            lines = plain_lines(&pages, image.width, image.height, image.origin);
        }
        Ok(OcrText { lines })
    }
}

impl Backend {
    /// 【识别引擎】【接口请求】按 purpose 与图片上传，返回每页原始文本，取消或失败返回错误
    fn post(
        &self,
        purpose: &str,
        file: &[u8],
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Vec<String>, OcrError> {
        let body = multipart(purpose, file);
        let tls = TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build();
        let agent = ureq::Agent::new_with_config(
            ureq::Agent::config_builder()
                .tls_config(tls)
                .http_status_as_error(false)
                .timeout_connect(Some(Duration::from_secs(15)))
                .timeout_recv_response(Some(TIMEOUT))
                .timeout_recv_body(Some(TIMEOUT))
                .build(),
        );
        let request = agent.post(&self.endpoint).header(
            "Content-Type",
            &format!("multipart/form-data; boundary={BOUNDARY}"),
        );
        let request = request.header("Authorization", &format!("Bearer {}", self.api_key));
        let mut response = request
            .send(&body[..])
            .map_err(|error| format!("DeepSeek OCR 请求失败: {error}"))?;
        let status = response.status();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|error| format!("DeepSeek OCR 响应读取失败: {error}"))?;
        if cancelled() {
            return Err(CANCELLED.into());
        }
        let result: serde_json::Value = serde_json::from_str(&text)
            .map_err(|error| format!("DeepSeek OCR 响应不是 JSON: {error}"))?;
        if let Some(message) = result
            .pointer("/error/message")
            .and_then(|value| value.as_str())
        {
            return Err(format!("DeepSeek OCR 失败: {message}").into());
        }
        if !status.is_success() {
            return Err(format!("DeepSeek OCR 返回 HTTP {status}").into());
        }
        let pages = result
            .get("pages")
            .and_then(|value| value.as_array())
            .ok_or("DeepSeek OCR 响应缺少 pages")?;
        Ok(pages
            .iter()
            .filter_map(|page| page.get("text").and_then(|value| value.as_str()))
            .map(str::to_owned)
            .collect())
    }
}

/// 【识别引擎】【图像编码】按 image 编码 PNG，返回上传字节，保留原始像素不缩放
fn encode(image: &OcrImage) -> Result<Vec<u8>, OcrError> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, image.width, image.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&image.rgb)?;
    }
    Ok(bytes)
}

/// 【识别引擎】【表单编码】按 purpose 与图片字节生成 multipart 请求体，返回完整字节
fn multipart(purpose: &str, file: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(file.len() + 512);
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"purpose\"\r\n\r\n{purpose}\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"capture.png\"\r\nContent-Type: image/png\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(file);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    body
}

/// 【识别引擎】【结果解析】按单页文本、图像尺寸与原点解析 ref/box 区块，返回画布坐标的文本行
fn parse_page(raw: &str, width: u32, height: u32, origin: (f32, f32)) -> Vec<OcrLine> {
    let text = raw.replace('｜', "|");
    let mut lines = Vec::new();
    let mut blocks = Vec::new();
    let mut rest = text.as_str();
    // 1. 【识别引擎】【区块切分】ref 标记是区域类型，真正文字跟在 box 之后，直到下一个 ref
    while let Some(start) = rest.find("<|ref|>") {
        let after = &rest[start + "<|ref|>".len()..];
        let Some(label_end) = after.find("<|/ref|>") else {
            break;
        };
        let label = after[..label_end].trim().to_ascii_lowercase();
        let mut tail = &after[label_end + "<|/ref|>".len()..];
        let mut boxes = Vec::new();
        if let Some(box_start) = tail.find("<|box|>") {
            let box_body = &tail[box_start + "<|box|>".len()..];
            if let Some(box_end) = box_body.find("<|/box|>") {
                boxes = parse_boxes(&box_body[..box_end], width, height, origin);
                tail = &box_body[box_end + "<|/box|>".len()..];
            }
        }
        let next = tail.find("<|ref|>").unwrap_or(tail.len());
        blocks.push((label, tail[..next].trim(), union(&boxes)));
        rest = &tail[next..];
    }
    // 2. 【识别引擎】【行切分】保留公式边界与结构化表格行，其余普通区块按文字行数等分
    for (label, content, bounds) in blocks {
        let Some(bounds) = bounds else {
            continue;
        };
        if content.is_empty() {
            continue;
        }
        let normalized = normalize_block(&label, content);
        let rows: Vec<&str> = normalized
            .lines()
            .map(str::trim)
            .filter(|row| !row.is_empty())
            .collect();
        if rows.is_empty() {
            continue;
        }
        let step = bounds.height() / rows.len() as f32;
        for (index, row) in rows.iter().enumerate() {
            let top = bounds.top() + step * index as f32;
            let Some(bounds) = Rect::from_ltrb(bounds.left(), top, bounds.right(), top + step)
            else {
                continue;
            };
            lines.push(line(row, bounds));
        }
    }
    lines
}

/// 【识别引擎】【区块规范】为无分隔符公式补齐 `$$...$$`，并将 HTML 表格转换为可读 Markdown 表格行
fn normalize_block(label: &str, content: &str) -> String {
    if matches!(label, "equation" | "formula" | "math") {
        let trimmed = content.trim();
        let has_delimiter = trimmed.contains('$')
            || trimmed.contains("\\[")
            || trimmed.contains("\\(")
            || trimmed.contains("\\begin{");
        return if has_delimiter {
            trimmed.to_owned()
        } else {
            format!("$${trimmed}$$")
        };
    }
    if label == "table"
        && let Some(table) = crate::features::ocr_result::table_markup::parse_html(content)
    {
        return crate::features::ocr_result::export::text(
            &table,
            crate::features::ocr_result::export::Format::Markdown,
        );
    }
    content.to_owned()
}

/// 【识别引擎】【坐标还原】按归一化 box 列表、图像尺寸与原点返回画布矩形，越界项忽略
fn parse_boxes(body: &str, width: u32, height: u32, origin: (f32, f32)) -> Vec<Rect> {
    let Ok(values) = serde_json::from_str::<Vec<Vec<f64>>>(body.trim()) else {
        return Vec::new();
    };
    values
        .iter()
        .filter_map(|value| {
            let &[x0, y0, x1, y1] = value.as_slice() else {
                return None;
            };
            Rect::from_ltrb(
                origin.0 + (x0 / 1000.0) as f32 * width as f32,
                origin.1 + (y0 / 1000.0) as f32 * height as f32,
                origin.0 + (x1 / 1000.0) as f32 * width as f32,
                origin.1 + (y1 / 1000.0) as f32 * height as f32,
            )
        })
        .collect()
}

/// 【识别引擎】【矩形合并】按 boxes 返回覆盖全部区域的外接矩形，空列表返回空值
fn union(boxes: &[Rect]) -> Option<Rect> {
    let first = boxes.first()?;
    let (mut left, mut top) = (first.left(), first.top());
    let (mut right, mut bottom) = (first.right(), first.bottom());
    for bounds in &boxes[1..] {
        left = left.min(bounds.left());
        top = top.min(bounds.top());
        right = right.max(bounds.right());
        bottom = bottom.max(bounds.bottom());
    }
    Rect::from_ltrb(left, top, right, bottom)
}

/// 【识别引擎】【排版异常】按识别结果判断是否被拆成大量重复短块，返回是否需要改用纯文本识别
fn degenerate(lines: &[OcrLine]) -> bool {
    if lines.len() > 200 {
        return true;
    }
    if lines.len() < 8 {
        return false;
    }
    let mut counts = std::collections::HashMap::new();
    for line in lines {
        let text = line.text.trim();
        if text.chars().count() <= 3 {
            *counts.entry(text).or_insert(0usize) += 1;
        }
    }
    counts
        .values()
        .any(|count| *count >= 20 && *count * 8 >= lines.len())
}

/// 【识别引擎】【纯文本成行】按每页文字与图像尺寸返回等高的可选行，缺少坐标时保证文字仍可选择
fn plain_lines(pages: &[String], width: u32, height: u32, origin: (f32, f32)) -> Vec<OcrLine> {
    let rows: Vec<&str> = pages
        .iter()
        .flat_map(|page| page.lines())
        .map(str::trim)
        .filter(|row| !row.is_empty())
        .collect();
    if rows.is_empty() {
        return Vec::new();
    }
    let step = height as f32 / rows.len() as f32;
    rows.iter()
        .enumerate()
        .filter_map(|(index, row)| {
            Rect::from_ltrb(
                origin.0,
                origin.1 + step * index as f32,
                origin.0 + width as f32,
                origin.1 + step * (index + 1) as f32,
            )
            .map(|bounds| line(row, bounds))
        })
        .collect()
}

/// 【识别引擎】【文本行构造】按文本与外接矩形返回逐字符均分的行，空文本按单字符处理
fn line(text: &str, bounds: Rect) -> OcrLine {
    let count = text.chars().count().max(1);
    let char_x = (0..=count)
        .map(|index| bounds.left() + bounds.width() * index as f32 / count as f32)
        .collect();
    OcrLine {
        text: text.to_owned(),
        bounds,
        char_x,
    }
}

#[cfg(test)]
#[path = "deepseek_tests.rs"]
mod tests;
