mod char_alignment;
use char_alignment::char_boundaries;

// 使用自建 `shot-ocr`（MNN 运行时）执行 PP-OCRv5 本地文本检测与逐行识别。
// 保留 Mark Shot 针对桌面界面调优的补边、去噪、行合并、表格竖线切分与逐字符边界对齐逻辑。

use log::info;
use std::time::Instant;

use shot_ocr::{DetectConfig, Device, Engine, EngineConfig, crop_rotated_quad};
use tiny_skia::Rect;

use crate::config::OcrFilter;

use super::layout;
use super::lookalikes;
use super::models::ModelFiles;
use super::{OcrBackend, OcrError, OcrImage, OcrLine, OcrText};

/// 【文字识别】【本地后端】封装基于 MNN 的 PP-OCRv5 检测与识别引擎
pub struct PaddleBackend {
    engine: Engine,
}

impl PaddleBackend {
    /// 【文字识别】【CPU后端】校验模型文件 files 并构建 CPU 推理后端
    pub fn new(files: &ModelFiles) -> Result<Self, OcrError> {
        Self::build(files, false)
    }

    /// 【文字识别】【GPU后端】校验模型文件 files 并构建 GPU（Vulkan/OpenCL）推理后端
    pub fn on_gpu(files: &ModelFiles) -> Result<Self, OcrError> {
        Self::build(files, true)
    }

    /// 【文字识别】【后端名称】无参数，返回底层 MNN 引擎当前生效的计算设备名称
    pub fn backend_name(&self) -> &'static str {
        self.engine.backend_name()
    }

    /// 【文字识别】【引擎构建】按 files 与 gpu 标志校验完整性、初始化 MNN 会话并加载检测与识别模型
    fn build(files: &ModelFiles, gpu: bool) -> Result<Self, OcrError> {
        let total = Instant::now();
        // 1. 【文字识别】【引擎构建】确认运行时就绪并校验磁盘模型与字典 SHA-256
        super::runtime_library::load()?;
        super::model_integrity::verify(files)?;

        // 2. 【文字识别】【引擎构建】读取线程数、检测阈值与可选 GPU 核缓存目录配置
        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .min(crate::config::get().ocr.threads.clamp(1, 16));
        super::parallelism::initialize(threads);

        let detect = &crate::config::get().ocr.detect;
        let gpu_cache_dir = gpu
            .then(|| dirs::cache_dir().map(|dir| dir.join("mark-shot").join("mnn-cache")))
            .flatten();

        let config = EngineConfig {
            device: if gpu { Device::Gpu } else { Device::Cpu },
            threads,
            detect: DetectConfig {
                score_threshold: detect.score_threshold,
                box_threshold: detect.box_threshold,
                unclip_ratio: detect.unclip_ratio,
                max_candidates: detect.max_candidates,
                max_side_len: detect.max_side,
            },
            gpu_cache_dir,
        };

        // 3. 【文字识别】【引擎构建】加载 MNN 检测模型、识别模型与字符集
        let engine = Engine::load(&files.detector, &files.recognizer, &files.dict, config)?;
        info!(
            "【文字识别】【引擎构建】MNN {} 就绪，耗时 {:.0}ms（MNN {}）",
            engine.backend_name(),
            ms(total),
            Engine::runtime_version(),
        );
        Ok(Self { engine })
    }
}

impl OcrBackend for PaddleBackend {
    /// 【文字识别】【整图识别】对输入 RGB 图像执行补边检测、行分组裁切、逐行识别与坐标映射，返回按阅读顺序排列的识别结果
    fn recognize(
        &self,
        image: OcrImage,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<OcrText, OcrError> {
        let total = Instant::now();

        // 1. 【文字识别】【整图识别】零拷贝组装 RGB 缓冲并对小选区做背景中值补边
        let stage = Instant::now();
        let (width, height, (ox, oy)) = (image.width, image.height, image.origin);
        let img = image::RgbImage::from_raw(width, height, image.rgb)
            .ok_or("ocr: RGB buffer does not match its dimensions")?;
        let area = Rect::from_xywh(ox, oy, width as f32, height as f32);
        let (img, (left, top)) = pad_for_detection(img);
        let (ox, oy) = (ox - left as f32, oy - top as f32);
        let decode_ms = ms(stage);

        // 2. 【文字识别】【整图识别】执行 MNN DBNet 文本检测
        let stage = Instant::now();
        let regions = self.engine.detect(&img)?;
        let detect_ms = ms(stage);
        if cancelled() {
            return Err(super::CANCELLED.into());
        }
        if regions.is_empty() {
            return Ok(OcrText::default());
        }

        // 3. 【文字识别】【整图识别】转换四点框并过滤界面噪点，再按视觉行合并与竖线分割裁切
        let stage = Instant::now();
        let mut quads: Vec<[(f32, f32); 4]> = Vec::with_capacity(regions.len());
        let mut boxes: Vec<Rect> = Vec::with_capacity(regions.len());
        for region in regions {
            let pts = region.points;
            let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for (x, y) in pts {
                l = l.min(x);
                t = t.min(y);
                r = r.max(x);
                b = b.max(y);
            }
            let Some(rect) = Rect::from_ltrb(l, t, r, b) else {
                continue;
            };
            quads.push(pts);
            boxes.push(rect);
        }
        if boxes.is_empty() {
            return Ok(OcrText::default());
        }

        let body_height = median_height(&boxes);
        let keep: Vec<usize> = (0..boxes.len())
            .filter(|&i| !is_speck(&boxes[i], body_height))
            .collect();

        let rows = layout::row_groups(
            &keep.iter().map(|&i| boxes[i]).collect::<Vec<_>>(),
            |a, b| has_rule(&img, a, b),
        );
        let mut rects: Vec<Rect> = Vec::with_capacity(rows.len());
        let mut crops: Vec<image::RgbImage> = Vec::with_capacity(rows.len());
        for row in &rows {
            let members: Vec<usize> = row.iter().map(|&r| keep[r]).collect();
            let crop = if let [only] = members[..] {
                match crop_rotated_quad(&img, &quads[only]) {
                    Ok(crop) => crop,
                    Err(_) => continue,
                }
            } else {
                match axis_aligned_crop(&img, &union_of(&members, &boxes)) {
                    Some(crop) => crop,
                    None => continue,
                }
            };
            let merged = union_of(&members, &boxes);
            let Some(global) = Rect::from_ltrb(
                merged.left() + ox,
                merged.top() + oy,
                merged.right() + ox,
                merged.bottom() + oy,
            ) else {
                continue;
            };
            rects.push(global);
            crops.push(crop);
        }
        let crop_ms = ms(stage);
        if crops.is_empty() {
            return Ok(OcrText::default());
        }

        // 4. 【文字识别】【整图识别】逐行执行 MNN CTC 识别，随时响应取消请求
        let stage = Instant::now();
        let mut reads: Vec<Read> = Vec::with_capacity(crops.len());
        for crop in &crops {
            if cancelled() {
                return Err(super::CANCELLED.into());
            }
            reads.push(recognize_one(&self.engine, crop));
        }
        let recognize_ms = ms(stage);

        // 5. 【文字识别】【整图识别】过滤噪声行、修正形近字、计算逐字符边界并裁回原始选区
        let stage = Instant::now();
        let mut lines: Vec<OcrLine> = rects
            .into_iter()
            .zip(reads)
            .filter(|(bounds, read)| !is_noise(bounds, read, body_height))
            .map(|(bounds, read)| {
                let text = if crate::config::get().ocr.lookalikes {
                    lookalikes::fix(&read.text)
                } else {
                    read.text
                };
                let char_x = char_boundaries(&bounds, &text, &read.positions);
                OcrLine {
                    text,
                    bounds,
                    char_x,
                }
            })
            .filter_map(|line| match area {
                Some(area) => clip_line(line, area),
                None => Some(line),
            })
            .collect();
        lines.sort_by(|a, b| {
            a.bounds
                .top()
                .partial_cmp(&b.bounds.top())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(
                    a.bounds
                        .left()
                        .partial_cmp(&b.bounds.left())
                        .unwrap_or(std::cmp::Ordering::Equal),
                )
        });
        let sort_ms = ms(stage);

        info!(
            "ocr: timing {}x{}px -> {} lines in {:.0}ms  (decode {:.0} | detect {:.0} | \
             crop {:.0} [{} boxes -> {} crops] | recognize {:.0} | sort {:.1})",
            width,
            height,
            lines.len(),
            ms(total),
            decode_ms,
            detect_ms,
            crop_ms,
            boxes.len(),
            crops.len(),
            recognize_ms,
            sort_ms,
        );

        Ok(OcrText { lines })
    }
}

/// 【文字识别】【检测补边】为小尺寸选区四周补充 32 倍数对齐的边缘中值背景，返回新图像与左上角偏移
fn pad_for_detection(img: image::RgbImage) -> (image::RgbImage, (u32, u32)) {
    let detect = &crate::config::get().ocr.detect;
    let (w, h) = img.dimensions();
    let grow = |n: u32| (u64::from(n) + 2 * u64::from(detect.pad)).div_ceil(32) * 32;
    let (pw, ph) = (grow(w), grow(h));
    if detect.pad == 0 || w == 0 || h == 0 || pw.max(ph) > u64::from(detect.max_side) {
        return (img, (0, 0));
    }
    let (pw, ph) = (pw as u32, ph as u32);
    let (left, top) = ((pw - w) / 2, (ph - h) / 2);
    let mut out = image::RgbImage::from_pixel(pw, ph, border_median(&img));
    image::imageops::replace(&mut out, &img, left.into(), top.into());
    (out, (left, top))
}

/// 【文字识别】【边缘中值】采样图像四条外边框像素并计算各通道中值颜色，用于无干扰补边
fn border_median(img: &image::RgbImage) -> image::Rgb<u8> {
    let (w, h) = img.dimensions();
    let ring = (0..w)
        .flat_map(|x| [(x, 0), (x, h - 1)])
        .chain((1..h.saturating_sub(1)).flat_map(|y| [(0, y), (w - 1, y)]));
    let mut channels: [Vec<u8>; 3] = Default::default();
    for (x, y) in ring {
        for (values, &c) in channels.iter_mut().zip(&img.get_pixel(x, y).0) {
            values.push(c);
        }
    }
    image::Rgb(channels.map(|mut values| {
        let mid = values.len() / 2;
        *values.select_nth_unstable(mid).1
    }))
}

/// 【文字识别】【选区裁剪】将识别行 bounds 与 char_x 限制在原始扫描区域 area 内，完全移出时丢弃
fn clip_line(mut line: OcrLine, area: Rect) -> Option<OcrLine> {
    line.bounds = line
        .bounds
        .intersect(&area)
        .filter(|b| b.width() > 0.0 && b.height() > 0.0)?;
    for x in &mut line.char_x {
        *x = x.clamp(line.bounds.left(), line.bounds.right());
    }
    Some(line)
}

/// 【文字识别】【单行结果】保存单条裁切图识别出的文本、归一化字符位置与平均置信度
#[derive(Default)]
struct Read {
    text: String,
    positions: Vec<f32>,
    confidence: f32,
}

/// 【文字识别】【耗时计算】返回自 start 起的毫秒数，用于阶段耗时日志
fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

/// 【文字识别】【单行识别】调用 MNN 引擎识别单条裁切图 crop，失败时返回空结果
fn recognize_one(engine: &Engine, crop: &image::RgbImage) -> Read {
    let Ok(out) = engine.recognize(crop) else {
        return Read::default();
    };
    Read {
        text: out.text,
        positions: out.char_positions,
        confidence: out.confidence,
    }
}

/// 【文字识别】【过滤配置】无参数，返回当前生效的文本过滤阈值配置引用
fn filter() -> &'static OcrFilter {
    &crate::config::get().ocr.filter
}

/// 【文字识别】【噪点判定】依据框尺寸 bounds 与正文高度 body_height 判断是否为过小噪点或孤立图标
fn is_speck(bounds: &Rect, body_height: f32) -> bool {
    let f = filter();
    if bounds.height() < f.speck_size * body_height && bounds.width() < f.speck_size * body_height {
        return true;
    }
    bounds.height() > f.glyph_height * body_height
        && bounds.width() < f.glyph_aspect * bounds.height()
}

/// 【文字识别】【低置信过滤】结合识别文本 read、框高 bounds 与正文高度 body_height 判断是否丢弃噪声行
fn is_noise(bounds: &Rect, read: &Read, body_height: f32) -> bool {
    let f = filter();
    if read.text.trim().is_empty() || read.confidence < f.min_confidence {
        return true;
    }
    read.text.chars().count() <= 1
        && (bounds.height() < f.single_char_height * body_height
            || read.confidence < f.single_char_confidence)
}

/// 【文字识别】【竖线检测】检测同行相邻框 a 与 b 之间是否存在贯穿表格分隔线，避免误合并相邻列
fn has_rule(img: &image::RgbImage, a: &Rect, b: &Rect) -> bool {
    let f = filter();
    let (top, bottom) = (a.top().min(b.top()), a.bottom().max(b.bottom()));
    let reach = (bottom - top) * f.rule_reach;
    let clamp_y = |y: f32| (y.max(0.0) as u32).min(img.height());
    let x0 = a.right().ceil().max(0.0) as u32;
    let x1 = (b.left().floor().max(0.0) as u32).min(img.width());
    let (above, y0, y1, below) = (
        clamp_y(top - reach),
        clamp_y(top),
        clamp_y(bottom),
        clamp_y(bottom + reach),
    );
    if x1 <= x0 || y1 <= y0 {
        return false;
    }

    let luma = |x: u32, y: u32| {
        let [r, g, b] = img.get_pixel(x, y).0;
        (i32::from(r) * 299 + i32::from(g) * 587 + i32::from(b) * 114) / 1000
    };
    let mut values: Vec<i32> = (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
        .map(|(x, y)| luma(x, y))
        .collect();
    let mid = values.len() / 2;
    let background = *values.select_nth_unstable(mid).1;

    let covered = |x: u32, from: u32, to: u32| {
        let needed = ((to - from) as f32 * f.rule_coverage).ceil() as usize;
        to > from
            && (from..to)
                .filter(|&y| (luma(x, y) - background).abs() > f.rule_contrast)
                .count()
                >= needed
    };
    (x0..x1).any(|x| covered(x, y0, y1) && (covered(x, above, y0) || covered(x, y1, below)))
}

/// 【文字识别】【外接合并】计算 members 索引集合在 boxes 中的最小外接矩形
fn union_of(members: &[usize], boxes: &[Rect]) -> Rect {
    let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &i in members {
        l = l.min(boxes[i].left());
        t = t.min(boxes[i].top());
        r = r.max(boxes[i].right());
        b = b.max(boxes[i].bottom());
    }
    Rect::from_ltrb(l, t, r, b).unwrap_or(boxes[members[0]])
}

/// 【文字识别】【轴对齐裁切】将 rect 钳位到 img 边界后切出对应 RGB 子图，无效区域返回空
fn axis_aligned_crop(img: &image::RgbImage, rect: &Rect) -> Option<image::RgbImage> {
    let x = rect.left().floor().max(0.0) as u32;
    let y = rect.top().floor().max(0.0) as u32;
    let right = (rect.right().ceil() as u32).min(img.width());
    let bottom = (rect.bottom().ceil() as u32).min(img.height());
    if right <= x || bottom <= y {
        return None;
    }
    Some(image::imageops::crop_imm(img, x, y, right - x, bottom - y).to_image())
}

/// 【文字识别】【正文高度】计算所有检测框 rects 的高度中位数，作为噪点与单字过滤基准
fn median_height(rects: &[Rect]) -> f32 {
    if rects.is_empty() {
        return 1.0;
    }
    let mut heights: Vec<f32> = rects.iter().map(|r| r.height()).collect();
    heights.sort_by(f32::total_cmp);
    heights[heights.len() / 2].max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outer_boundaries_sit_on_the_box_edges() {
        let bounds = Rect::from_ltrb(100.0, 0.0, 610.0, 115.0).unwrap();
        let xs = char_boundaries(&bounds, "MONDAY", &[0.2, 0.35, 0.45, 0.6, 0.75, 0.9]);
        assert_eq!(xs.len(), 7);
        assert_eq!((xs[0], xs[6]), (100.0, 610.0));
        assert!(xs.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn small_images_are_padded_to_multiples_of_32() {
        let mut img = image::RgbImage::from_pixel(100, 20, image::Rgb([200, 210, 220]));
        img.put_pixel(50, 10, image::Rgb([0, 0, 0]));
        let (out, (left, top)) = pad_for_detection(img);
        assert_eq!((out.width() % 32, out.height() % 32), (0, 0));
        assert!(left >= 16 && top >= 16);
        assert_eq!(out.get_pixel(left + 50, top + 10).0, [0, 0, 0]);
        assert_eq!(out.get_pixel(0, 0).0, [200, 210, 220]);
    }

    #[test]
    fn images_near_max_side_are_not_padded() {
        let (out, offset) = pad_for_detection(image::RgbImage::new(1900, 100));
        assert_eq!((out.dimensions(), offset), ((1900, 100), (0, 0)));
    }

    #[test]
    fn lines_are_cut_to_the_scanned_area() {
        let line = OcrLine {
            text: "ab".into(),
            bounds: Rect::from_ltrb(-3.0, 5.0, 40.0, 30.0).unwrap(),
            char_x: vec![-3.0, 20.0, 40.0],
        };
        let area = Rect::from_ltrb(0.0, 0.0, 30.0, 25.0).unwrap();
        let cut = clip_line(line.clone(), area).unwrap();
        assert_eq!(cut.bounds, Rect::from_ltrb(0.0, 5.0, 30.0, 25.0).unwrap());
        assert_eq!(cut.char_x, vec![0.0, 20.0, 30.0]);
        let beside = Rect::from_ltrb(50.0, 0.0, 60.0, 10.0).unwrap();
        let touching = Rect::from_ltrb(0.0, 0.0, 30.0, 5.0).unwrap();
        assert!(clip_line(line.clone(), beside).is_none());
        assert!(clip_line(line, touching).is_none());
    }

    #[test]
    #[ignore = "requires local MNN models via MARK_SHOT_TEST_MNN_DIR"]
    fn real_mnn_engine_recognizes_rendered_english_and_chinese_text() {
        let dir = std::path::PathBuf::from(
            std::env::var_os("MARK_SHOT_TEST_MNN_DIR").expect("MARK_SHOT_TEST_MNN_DIR"),
        );
        let files = ModelFiles {
            detector: dir.join(crate::ocr::models::DETECTOR.file),
            recognizer: dir.join("PP-OCRv5_mobile_rec.mnn"),
            dict: dir.join("ppocr_keys_v5.txt"),
        };
        crate::ocr::model_integrity::verify(&files).expect("model SHA-256 verification");

        let mut pixmap = tiny_skia::Pixmap::new(640, 180).unwrap();
        pixmap.fill(tiny_skia::Color::WHITE);
        let mut fonts = cosmic_text::FontSystem::new();
        crate::fonts::ui_fallback::ensure_text(&mut fonts, "Hello Mark Shot 2026自建MNN本地识别");
        let mut swash = cosmic_text::SwashCache::new();
        {
            let mut painter =
                crate::renderer::Painter::new(&mut pixmap).with_text(&mut fonts, &mut swash);
            let style = crate::renderer::text::TextStyle::new(
                28.0,
                tiny_skia::Color::from_rgba8(20, 20, 20, 255),
            );
            painter.text(
                Rect::from_xywh(30.0, 24.0, 580.0, 50.0).unwrap(),
                "Hello Mark Shot 2026",
                style,
            );
            painter.text(
                Rect::from_xywh(30.0, 96.0, 580.0, 50.0).unwrap(),
                "自建 MNN 本地识别",
                style,
            );
        }
        let mut rgb = Vec::with_capacity((pixmap.width() * pixmap.height() * 3) as usize);
        for px in pixmap.data().as_chunks::<4>().0 {
            rgb.extend_from_slice(&px[..3]);
        }
        let image = OcrImage {
            rgb,
            width: pixmap.width(),
            height: pixmap.height(),
            origin: (10.0, 20.0),
        };

        let start = Instant::now();
        let backend = PaddleBackend::new(&files).expect("build MNN PaddleBackend");
        let build_ms = start.elapsed().as_millis();
        let scan_start = Instant::now();
        let result = backend.recognize(image, &|| false).expect("run MNN OCR");
        let scan_ms = scan_start.elapsed().as_millis();

        let joined: String = result
            .lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join(" | ");
        println!("MNN E2E build={build_ms}ms scan={scan_ms}ms lines={joined}");

        assert!(
            result.lines.len() >= 2,
            "expected at least 2 recognized lines, got: {joined}"
        );
        for line in &result.lines {
            assert_eq!(line.char_x.len(), line.text.chars().count() + 1);
            assert!(line.char_x.windows(2).all(|w| w[0] <= w[1]));
        }
        assert!(
            joined.contains("Mark") && joined.contains("2026"),
            "missing English text in: {joined}"
        );
        assert!(
            joined.contains("MNN") && joined.contains("本地识别"),
            "missing Chinese text in: {joined}"
        );
    }
}
