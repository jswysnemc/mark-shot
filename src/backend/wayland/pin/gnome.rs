//! 【GNOME贴图】【扩展连接】探测 Shell 扩展，定位当前进程的贴图并同步原生置顶状态

use std::{sync::mpsc, time::Duration};
use zbus::blocking::connection::{Builder, Connection};

const SHELL: &str = "org.gnome.Shell";
const PATH: &str = "/org/gnome/Shell/Extensions/MarkShotPin";
const INTERFACE: &str = "org.gnome.Shell.Extensions.MarkShotPin";
const TIMEOUT: Duration = Duration::from_millis(250);
pub(super) const TITLE: &str = "Pinned Mark Shot";

#[derive(Default)]
pub(super) enum Extension {
    #[default]
    Unavailable,
    Legacy,
    Current(Connection),
}

impl Extension {
    /// 【GNOME贴图】【扩展探测】无参数，限时确认当前 Shell 实际导出的扩展接口并返回能力版本
    pub(super) fn detect() -> Self {
        let (sender, receiver) = mpsc::sync_channel(1);
        if std::thread::Builder::new()
            .name("gnome-pin-probe".into())
            .spawn(move || {
                let _ = sender.send(Self::connect());
            })
            .is_err()
        {
            return Self::Unavailable;
        }
        receiver.recv_timeout(TIMEOUT).unwrap_or_default()
    }

    /// 【GNOME贴图】【版本查询】无参数，优先读取能力版本，旧版依据指针接口回退
    fn connect() -> Self {
        let Ok(connection) =
            Builder::session().and_then(|builder| builder.method_timeout(TIMEOUT).build())
        else {
            return Self::Unavailable;
        };
        let result = connection.call_method(Some(SHELL), PATH, Some(INTERFACE), "ApiVersion", &());
        if result.is_ok_and(|message| {
            message
                .body()
                .deserialize::<u32>()
                .is_ok_and(|version| version >= 1)
        }) {
            return Self::Current(connection);
        }
        connection
            .call_method(Some(SHELL), PATH, Some(INTERFACE), "PointerPosition", &())
            .ok()
            .and_then(|message| message.body().deserialize::<(i32, i32)>().ok())
            .map_or(Self::Unavailable, |_| Self::Legacy)
    }

    /// 【GNOME贴图】【窗口参数】按 position 与 top 设置本进程贴图，返回扩展是否已接受请求
    pub(super) fn configure(&self, position: Option<(i32, i32)>, top: bool) -> bool {
        let Some(connection) = self.connection() else {
            return false;
        };
        let (x, y) = position.unwrap_or_default();
        Self::call(connection, "ConfigurePin", &(position.is_some(), x, y, top))
    }

    /// 【GNOME贴图】【窗口显隐】按 hidden 收起或恢复本进程贴图，返回扩展是否保留了原窗口
    pub(super) fn hidden(&self, hidden: bool) -> bool {
        self.connection()
            .is_some_and(|connection| Self::call(connection, "SetPinHidden", &(hidden,)))
    }

    /// 【GNOME贴图】【接口连接】无参数，仅新版扩展返回控制连接
    fn connection(&self) -> Option<&Connection> {
        match self {
            Self::Current(connection) => Some(connection),
            _ => None,
        }
    }

    /// 【GNOME贴图】【操作调用】按 method 与 body 请求本进程窗口操作，返回扩展确认状态
    fn call(
        connection: &Connection,
        method: &str,
        body: &(impl serde::Serialize + zbus::zvariant::DynamicType),
    ) -> bool {
        match connection.call_method(Some(SHELL), PATH, Some(INTERFACE), method, body) {
            Ok(message) => message.body().deserialize::<bool>().unwrap_or_default(),
            Err(error) => {
                log::info!("【GNOME贴图】【扩展调用】{method} 失败: {error}");
                false
            }
        }
    }

    /// 【GNOME贴图】【置顶菜单】无参数，返回是否能从应用中切换置顶
    pub(super) fn can_configure(&self) -> bool {
        self.connection().is_some()
    }
}

/// 【GNOME贴图】【提示频率】无参数，每个用户运行会话仅首次返回真；目录错误时仍保留指引
pub(super) fn should_notify() -> bool {
    let Some(runtime) = dirs::runtime_dir() else {
        return true;
    };
    let root = runtime.join("mark-shot");
    if std::fs::create_dir_all(&root).is_err() {
        return true;
    }
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(root.join("gnome-pin-notice"))
    {
        Ok(_) => true,
        Err(error) => error.kind() != std::io::ErrorKind::AlreadyExists,
    }
}
