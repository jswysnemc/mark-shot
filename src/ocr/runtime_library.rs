//! 【识别运行库】【内置状态】MNN 运行时已静态内置到主程序，无需独立下载或外部动态库加载

use super::models::ModelStatus;

/// 【识别运行库】【可用检查】无参数，返回内置 MNN 运行时可用状态，始终为真
pub fn installed() -> bool {
    true
}

/// 【识别运行库】【加载入口】无参数，内置 MNN 运行时随进程链接就绪，直接返回成功
pub fn load() -> Result<(), String> {
    Ok(())
}

/// 【识别运行库】【版本信息】无参数，返回当前内置原生 MNN 库版本号
pub fn version() -> String {
    shot_ocr::Engine::runtime_version()
}

/// 【识别运行库】【安装器状态】保持界面层统一接口，内置运行时初始即处于已安装状态
pub struct Installer {
    pub status: ModelStatus,
    pub error: Option<String>,
}

impl Default for Installer {
    /// 【识别运行库】【初始状态】无参数，返回内置运行库已安装状态
    fn default() -> Self {
        Self {
            status: ModelStatus::Installed,
            error: None,
        }
    }
}

impl Installer {
    /// 【识别运行库】【下载启动】无参数，内置运行库无需下载，直接标记为已安装
    pub fn start(&mut self) {
        self.status = ModelStatus::Installed;
        self.error = None;
    }

    /// 【识别运行库】【进度接收】无参数，内置运行库无后台任务，始终返回未变更
    pub fn poll(&mut self) -> bool {
        false
    }

    /// 【识别运行库】【取消下载】无参数，内置运行库无后台下载任务，为空操作
    pub fn cancel(&mut self) {}

    /// 【识别运行库】【轮询状态】无参数，内置运行库无后台任务，始终返回否
    pub fn needs_poll(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_mnn_runtime_is_always_ready() {
        assert!(installed());
        assert!(load().is_ok());
        assert!(!version().is_empty());
        let mut installer = Installer::default();
        assert_eq!(installer.status, ModelStatus::Installed);
        assert!(!installer.needs_poll());
        installer.start();
        assert!(!installer.poll());
        assert_eq!(installer.status, ModelStatus::Installed);
    }
}
