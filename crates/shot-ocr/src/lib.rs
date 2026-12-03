//! 【文字识别引擎】【核心封装】基于 MNN 运行时实现 PP-OCRv5 文本检测、透视裁切与 CTC 识别

mod crop;
mod ctc;
mod dbnet;
mod mnn;
mod preprocess;
#[cfg(test)]
mod tests;

use std::fmt;
use std::path::{Path, PathBuf};

use image::RgbImage;

pub use crop::crop_rotated_quad;
pub use ctc::{Charset, Recognition};
pub use dbnet::{DetectConfig, DetectionBox};
pub use mnn::Device;

/// 【文字识别引擎】【错误类型】统一封装运行时、模型加载、字典解析与推理阶段错误
#[derive(Debug)]
pub struct EngineError(String);

impl EngineError {
    /// 【文字识别引擎】【错误构造】接收可读文本 message 并封装为引擎错误
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for EngineError {
    /// 【文字识别引擎】【错误格式化】将内部错误信息写入 formatter
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for EngineError {}

/// 【文字识别引擎】【构建配置】控制 MNN 推理设备、线程数、检测参数与 GPU 缓存目录
#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub device: Device,
    pub threads: usize,
    pub detect: DetectConfig,
    pub gpu_cache_dir: Option<PathBuf>,
}

impl Default for EngineConfig {
    /// 【文字识别引擎】【默认配置】返回 CPU 4 线程与标准 PP-OCRv5 检测参数
    fn default() -> Self {
        Self {
            device: Device::Cpu,
            threads: 4,
            detect: DetectConfig::default(),
            gpu_cache_dir: None,
        }
    }
}

/// 【文字识别引擎】【引擎实例】持有已加载的 DBNet 检测模型、CTC 识别模型与字符集
pub struct Engine {
    detector: mnn::Session,
    recognizer: mnn::Session,
    charset: Charset,
    detect_config: DetectConfig,
    backend_name: &'static str,
}

impl Engine {
    /// 【文字识别引擎】【创建引擎】加载 detector_path、recognizer_path 与 dict_path，按 config 初始化 MNN 会话并返回引擎实例
    pub fn load(
        detector_path: &Path,
        recognizer_path: &Path,
        dict_path: &Path,
        config: EngineConfig,
    ) -> Result<Self, EngineError> {
        // 1. 【文字识别引擎】【创建引擎】初始化 MNN 运行时与后端策略
        let (runtime, backend_name) = mnn::create_runtime(
            config.device,
            config.threads,
            config.gpu_cache_dir.as_deref(),
        )?;
        // 2. 【文字识别引擎】【创建引擎】分别加载检测与识别 MNN 模型文件
        let detector = mnn::Session::load(&runtime, detector_path)?;
        let recognizer = mnn::Session::load(&runtime, recognizer_path)?;
        // 3. 【文字识别引擎】【创建引擎】解析字典文件构建 CTC 字符集
        let charset = Charset::from_file(dict_path)?;
        Ok(Self {
            detector,
            recognizer,
            charset,
            detect_config: config.detect,
            backend_name,
        })
    }

    /// 【文字识别引擎】【运行时版本】无参数，返回当前静态链接的原生 MNN 库版本号
    pub fn runtime_version() -> String {
        mnn::native_version()
    }

    /// 【文字识别引擎】【后端标识】无参数，返回当前会话实际使用的设备后端名称
    pub fn backend_name(&self) -> &'static str {
        self.backend_name
    }

    /// 【文字识别引擎】【文本检测】对输入 RGB 图像 img 执行 DBNet 推理与后处理，返回原图坐标系下的文本框列表
    pub fn detect(&self, img: &RgbImage) -> Result<Vec<DetectionBox>, EngineError> {
        if img.width() == 0 || img.height() == 0 {
            return Ok(Vec::new());
        }
        // 1. 【文字识别引擎】【文本检测】按最大边长缩放、32 倍数补边并转换为 NCHW 归一化张量
        let prepared = preprocess::prepare_detection(img, self.detect_config.max_side_len);
        // 2. 【文字识别引擎】【文本检测】执行检测模型动态形状推理
        let (shape, prob_map) = self.detector.run_nchw(
            [
                1,
                3,
                prepared.padded_height as usize,
                prepared.padded_width as usize,
            ],
            prepared.tensor,
        )?;
        let (out_h, out_w) = dbnet::output_dimensions(&shape)?;
        // 3. 【文字识别引擎】【文本检测】提取连通域外轮廓、计算框置信度并做 unclip 扩展映射回原图
        Ok(dbnet::extract_boxes(
            &prob_map,
            dbnet::MapGeometry {
                map_w: out_w,
                map_h: out_h,
                valid_w: prepared.valid_width,
                valid_h: prepared.valid_height,
                orig_w: img.width(),
                orig_h: img.height(),
            },
            &self.detect_config,
        ))
    }

    /// 【文字识别引擎】【单行识别】对单行 RGB 图像 crop 执行 CTC 识别，返回文本、平均置信度与逐字符归一化横坐标
    pub fn recognize(&self, crop: &RgbImage) -> Result<Recognition, EngineError> {
        if crop.width() == 0 || crop.height() == 0 {
            return Ok(Recognition::default());
        }
        // 1. 【文字识别引擎】【单行识别】按 48px 高度等比缩放并归一化为 NCHW 张量
        let prepared = preprocess::prepare_recognition(crop);
        // 2. 【文字识别引擎】【单行识别】执行识别模型动态形状推理
        let (shape, logits) = self.recognizer.run_nchw(
            [1, 3, prepared.height as usize, prepared.width as usize],
            prepared.tensor,
        )?;
        // 3. 【文字识别引擎】【单行识别】贪心 CTC 解码并计算逐字符在原裁切图内的归一化位置
        ctc::decode(&logits, &shape, &self.charset, prepared.valid_width_ratio)
    }
}
