//! 【文字识别引擎】【MNN封装】管理 mnn-runtime 后端初始化、模型加载与动态输入推理

use std::path::Path;

use mnn_runtime::{
    Backend, ExecutionMode, GpuMemoryMode, GpuTuning, MemoryMode, Model, PowerMode, PrecisionMode,
    Runtime, RuntimeConfig, Tensor,
};

use crate::EngineError;

/// 【文字识别引擎】【计算设备】选择 CPU 或 GPU 推理后端
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    Cpu,
    Gpu,
}

/// 【文字识别引擎】【原生版本】无参数，返回静态链接的 MNN 原生库版本字符串
pub(crate) fn native_version() -> String {
    Runtime::native_version()
}

/// 【文字识别引擎】【运行时创建】按 device、threads 与可选 cache_dir 构建 MNN Runtime，返回运行时实例与实际后端名称
pub(crate) fn create_runtime(
    device: Device,
    threads: usize,
    cache_dir: Option<&Path>,
) -> Result<(Runtime, &'static str), EngineError> {
    let threads = threads.clamp(1, 32);
    match device {
        Device::Cpu => {
            let mut config = RuntimeConfig::new()
                .with_backend(Backend::Cpu)
                .with_threads(threads)
                .with_precision(PrecisionMode::Normal)
                .with_execution(ExecutionMode::Serialized);
            config.power = PowerMode::Normal;
            config.memory = MemoryMode::Low;
            let runtime = Runtime::new(config).map_err(|error| {
                EngineError::new(format!("MNN CPU runtime init failed: {error}"))
            })?;
            Ok((runtime, "cpu"))
        }
        Device::Gpu => create_gpu_runtime(threads, cache_dir),
    }
}

/// 【文字识别引擎】【GPU运行时】优先尝试已编译的 Vulkan 后端，其次 OpenCL；返回可用 GPU 运行时与后端名称
fn create_gpu_runtime(
    threads: usize,
    cache_dir: Option<&Path>,
) -> Result<(Runtime, &'static str), EngineError> {
    let mut errors = Vec::new();
    for backend in gpu_candidates() {
        let mut config = RuntimeConfig::new()
            .with_backend(backend)
            .with_threads(threads)
            .with_precision(PrecisionMode::High)
            .with_gpu_tuning(GpuTuning::Auto)
            .with_gpu_memory(GpuMemoryMode::Buffer)
            .with_execution(ExecutionMode::Serialized);
        if let Some(dir) = cache_dir {
            config = config.with_gpu_cache_dir(dir.to_path_buf());
        }
        match Runtime::new(config) {
            Ok(runtime) => return Ok((runtime, backend.as_str())),
            Err(error) => errors.push(format!("{}: {error}", backend.as_str())),
        }
    }
    if errors.is_empty() {
        return Err(EngineError::new(
            "MNN GPU backend is not compiled into this binary",
        ));
    }
    Err(EngineError::new(format!(
        "MNN GPU runtime unavailable ({})",
        errors.join("; ")
    )))
}

/// 【文字识别引擎】【GPU候选】无参数，返回当前编译特性启用的 GPU 后端优先级列表
fn gpu_candidates() -> Vec<Backend> {
    vec![
        #[cfg(feature = "vulkan")]
        Backend::Vulkan,
        #[cfg(feature = "opencl")]
        Backend::OpenCl,
    ]
}

/// 【文字识别引擎】【模型会话】封装单个 MNN 模型及其主输入张量名称
pub(crate) struct Session {
    model: Model,
    input_name: String,
}

impl Session {
    /// 【文字识别引擎】【加载模型】使用 runtime 从 path 读取 MNN 模型文件并解析输入张量名称，返回会话对象
    pub(crate) fn load(runtime: &Runtime, path: &Path) -> Result<Self, EngineError> {
        let model = runtime.load_file(path).map_err(|error| {
            EngineError::new(format!(
                "MNN failed to load model {}: {error}",
                path.display()
            ))
        })?;
        let input_name = model
            .info()
            .inputs()
            .first()
            .ok_or_else(|| {
                EngineError::new(format!("MNN model {} has no input tensor", path.display()))
            })?
            .name()
            .to_owned();
        Ok(Self { model, input_name })
    }

    /// 【文字识别引擎】【动态推理】以四维 NCHW 形状 shape 与数据 data 执行推理，返回首个输出张量的形状与连续浮点数据
    pub(crate) fn run_nchw(
        &self,
        shape: [usize; 4],
        data: Vec<f32>,
    ) -> Result<(Vec<usize>, Vec<f32>), EngineError> {
        let input = Tensor::new(self.input_name.as_str(), shape.to_vec(), data)
            .map_err(|error| EngineError::new(format!("MNN input tensor error: {error}")))?;
        let mut outputs = self
            .model
            .run_dynamic_owned(vec![input])
            .map_err(|error| EngineError::new(format!("MNN inference error: {error}")))?;
        let output = outputs
            .drain(..)
            .next()
            .ok_or_else(|| EngineError::new("MNN inference returned no output tensor"))?;
        let out_shape = output.shape().to_vec();
        Ok((out_shape, output.into_data()))
    }
}
