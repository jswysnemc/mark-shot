//! 【Windows通知】【系统气泡】用 WinRT Toast 交付标题与正文，注册当前用户 AppUserModelId 与图标

use super::Notification;
use async_trait::async_trait;
use std::{error::Error, path::PathBuf, sync::OnceLock};
use windows::{
    Data::Xml::Dom::XmlDocument,
    UI::Notifications::{ToastNotification, ToastNotificationManager},
    core::HSTRING,
};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegSetValueExW,
};

/// 【Windows通知】【应用标识】与安装器、Linux app id 保持一致的稳定 AUMID，供通知中心和设置页分组
pub(super) const APP_USER_MODEL_ID: &str = "io.github.jswysnemc.MarkShot";

/// 【Windows通知】【应用名称】无参数，返回系统通知与设置页显示的产品名称
const DISPLAY_NAME: &str = "Mark Shot";

/// 【Windows通知】【点击协议】用于把通知点击转交给截图编辑器的私有 URI 协议名
const TOAST_PROTOCOL: &str = "mark-shot-toast";

/// 【Windows通知】【图标缓存】返回通知图标路径；首次渲染 SVG 并写入用户缓存目录，失败时仍可发送纯文本通知
fn icon_path() -> Option<PathBuf> {
    static PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
    PATH.get_or_init(|| {
        let directory = dirs::cache_dir()?.join("mark-shot");
        std::fs::create_dir_all(&directory).ok()?;
        let path = directory.join("notification-icon.png");
        if !path.is_file() {
            write_icon(&path).ok()?;
        }
        Some(path)
    })
    .clone()
}

/// 【Windows通知】【图标写入】把内置 SVG 渲染为 64 像素 RGBA 并编码为 PNG，返回文件错误
fn write_icon(path: &std::path::Path) -> std::io::Result<()> {
    let tree = usvg::Tree::from_str(
        include_str!("../../../assets/hicolor/scalable/apps/mark-shot.svg"),
        &usvg::Options::default(),
    )
    .map_err(std::io::Error::other)?;
    let mut image = tiny_skia::Pixmap::new(64, 64)
        .ok_or_else(|| std::io::Error::other("cannot allocate notification icon"))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(64.0 / tree.size().width(), 64.0 / tree.size().height()),
        &mut image.as_mut(),
    );
    let file = std::fs::File::create(path)?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), 64, 64);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .map_err(std::io::Error::other)?
        .write_image_data(image.data())
        .map_err(std::io::Error::other)
}

/// 【Windows通知】【宽字符】按 text 返回带终止符的 UTF-16 文本，供注册表同步写入
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// 【Windows通知】【键句柄】按 path 在 HKCU 下创建或打开可写键，返回句柄或系统错误
fn open_key(path: &str) -> std::io::Result<*mut std::ffi::c_void> {
    let key = wide(path);
    let mut handle = std::ptr::null_mut();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            std::ptr::null(),
            &mut handle,
            std::ptr::null_mut(),
        )
    };
    if status == 0 {
        Ok(handle)
    } else {
        Err(std::io::Error::from_raw_os_error(status as i32))
    }
}

/// 【Windows通知】【标识注册】在 HKCU 下写入 AppUserModelId 的名称与图标，返回系统错误；重复调用保持幂等
fn register_identity(icon: Option<&std::path::Path>) -> std::io::Result<()> {
    let handle = open_key(&format!(
        "Software\\Classes\\AppUserModelId\\{APP_USER_MODEL_ID}"
    ))?;
    let result = (|| {
        set_string(handle, "DisplayName", &wide(DISPLAY_NAME))?;
        if let Some(icon) = icon {
            set_string(handle, "IconUri", &wide(&icon.to_string_lossy()))?;
        }
        Ok(())
    })();
    unsafe { RegCloseKey(handle) };
    result
}

/// 【Windows通知】【协议注册】在 HKCU 注册 toast 协议处理器，点击通知时用当前程序打开图片，返回系统错误
fn register_protocol() -> std::io::Result<()> {
    let executable = std::env::current_exe()?;
    let command = format!("\"{}\" \"%1\"", executable.display());
    for (path, values) in [
        (
            format!("Software\\Classes\\{TOAST_PROTOCOL}"),
            vec![
                ("", "URL:Mark Shot".to_string()),
                ("URL Protocol", String::new()),
            ],
        ),
        (
            format!("Software\\Classes\\{TOAST_PROTOCOL}\\shell\\open\\command"),
            vec![("", command)],
        ),
    ] {
        let handle = open_key(&path)?;
        let result = values
            .iter()
            .try_for_each(|(name, value)| set_string(handle, name, &wide(value)));
        unsafe { RegCloseKey(handle) };
        result?;
    }
    Ok(())
}

/// 【Windows通知】【字符串值】按 handle、name 与 value 写入 REG_SZ，返回系统错误
fn set_string(handle: *mut std::ffi::c_void, name: &str, value: &[u16]) -> std::io::Result<()> {
    let status = unsafe {
        RegSetValueExW(
            handle,
            wide(name).as_ptr(),
            0,
            REG_SZ,
            value.as_ptr().cast(),
            size_of_val(value) as u32,
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(status as i32))
    }
}

/// 【Windows通知】【XML转义】按 text 转义标记字符，避免标题或路径改变通知结构
fn escape(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => result.push_str("&amp;"),
            '<' => result.push_str("&lt;"),
            '>' => result.push_str("&gt;"),
            '"' => result.push_str("&quot;"),
            '\'' => result.push_str("&apos;"),
            // 【Windows通知】【非法字符】XML 1.0 不接受多数控制字符，用空格代替避免整条通知失败
            '\t' | '\n' | '\r' => result.push(character),
            _ if character.is_control() => result.push(' '),
            _ => result.push(character),
        }
    }
    result
}

/// 【Windows通知】【内容元素】按 title、body、可选预览、错误状态与点击目标生成 Toast XML，空正文只保留标题
fn toast_xml(
    title: &str,
    body: &str,
    image: Option<&std::path::Path>,
    error: bool,
    launch: Option<&str>,
) -> String {
    let mut text = format!("<text>{}</text>", escape(title));
    if !body.trim().is_empty() {
        text.push_str(&format!("<text>{}</text>", escape(body)));
    }
    if let Some(image) = image
        && let Ok(url) = url::Url::from_file_path(image)
    {
        // 1. 【Windows通知】【预览图片】本地缩略图转成规范化 file URI，并转义路径中的标记字符
        text.push_str(&format!(
            "<image placement=\"hero\" src=\"{}\" alt=\"screenshot\"/>",
            escape(url.as_str())
        ));
    }
    // 1. 【Windows通知】【点击目标】有协议 URI 时点击通知交给系统启动编辑器
    let attributes = launch.map_or_else(String::new, |launch| {
        format!(" activationType=\"protocol\" launch=\"{}\"", escape(launch))
    });
    // 2. 【Windows通知】【错误状态】失败通知使用提醒音色，与成功保存的默认提示音区分
    let audio = if error {
        "<audio src=\"ms-winsoundevent:Notification.Reminder\"/>"
    } else {
        ""
    };
    format!(
        "<toast{attributes}><visual><binding template=\"ToastGeneric\">{text}</binding></visual>{audio}</toast>"
    )
}

/// 【Windows通知】【点击目标】按图片文件返回打开编辑器的协议 URI，录像等非图片文件返回空值
fn launch_uri(file: Option<&std::path::Path>) -> Option<String> {
    let file = file.filter(|file| image::ImageFormat::from_path(file).is_ok())?;
    let mut url = url::Url::parse(&format!("{TOAST_PROTOCOL}://open")).ok()?;
    url.query_pairs_mut()
        .append_pair("path", &file.to_string_lossy());
    Some(url.to_string())
}

/// 【Windows通知】【预览缓存】按通知生成有界 PNG 缩略图，关闭预览或图像不可用时返回空值
fn preview_image(notification: &Notification<'_>) -> Option<PathBuf> {
    if !crate::config::preferences::current().notifications.preview {
        return None;
    }
    let data = match (&notification.file, notification.png) {
        (Some(file), _) => {
            // 1. 【Windows通知】【图片判定】先按扩展名确认图片，录像等大文件不读入内存
            if image::ImageFormat::from_path(file).is_err() {
                return None;
            }
            std::fs::read(file).ok()?
        }
        (None, Some(png)) => png.to_vec(),
        (None, None) => return None,
    };
    let thumbnail = image::load_from_memory(&data).ok()?.thumbnail(256, 256);
    let directory = dirs::cache_dir()?.join("mark-shot");
    std::fs::create_dir_all(&directory).ok()?;
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    data.hash(&mut hasher);
    let path = directory.join(format!("notification-{:x}.png", hasher.finish()));
    if !path.is_file() {
        thumbnail
            .save_with_format(&path, image::ImageFormat::Png)
            .ok()?;
    }
    Some(path)
}

/// 【Windows通知】【会话初始化】无参数，确保线程进入多线程单元；其他线程已初始化 STA 时沿用现有单元
fn initialize() {
    let _ = unsafe {
        windows::Win32::System::WinRT::RoInitialize(
            windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
        )
    };
}

/// 【Windows通知】【发送】按通知标题与正文注册一次身份并显示系统气泡，返回首个系统错误
pub(super) fn send(notification: &Notification<'_>) -> Result<(), String> {
    initialize();
    let icon = icon_path();
    // 1. 【Windows通知】【身份注册】注册表只决定通知显示名称与图标，失败不阻止纯文本通知
    if let Err(error) = register_identity(icon.as_deref()) {
        log::info!("【Windows通知】【标识注册】{error}");
    }
    let launch = launch_uri(notification.file.as_deref());
    // 2. 【Windows通知】【协议注册】点击通知要打开编辑器时才注册协议，注册失败仍显示通知
    if launch.is_some()
        && let Err(error) = register_protocol()
    {
        log::info!("【Windows通知】【协议注册】{error}");
    }
    let preview = preview_image(notification);
    let document = XmlDocument::new().map_err(|error| error.message())?;
    document
        .LoadXml(&HSTRING::from(toast_xml(
            notification.summary,
            &notification.body,
            preview.as_deref(),
            notification.error,
            launch.as_deref(),
        )))
        .map_err(|error| error.message())?;
    let toast =
        ToastNotification::CreateToastNotification(&document).map_err(|error| error.message())?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_USER_MODEL_ID))
        .and_then(|notifier| notifier.Show(&toast))
        .map_err(|error| error.message())
}

pub struct WindowsNotifier;

#[async_trait]
impl crate::backend::Notifier for WindowsNotifier {
    /// 【Windows通知】【统一交付】按 notification 显示系统气泡，失败时返回可记录的原因
    async fn notify(
        &self,
        notification: &Notification<'_>,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        send(notification).map_err(|error| -> Box<dyn Error + Send + Sync> {
            Box::new(std::io::Error::other(error))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【Windows通知测试】【内容结构】无参数，验证空正文省略第二行且标记字符不会破坏 XML
    #[test]
    fn toast_xml_escapes_and_omits_empty_body() {
        let xml = toast_xml("Saved <shot>", "", None, false, None);
        assert!(xml.contains("<text>Saved &lt;shot&gt;</text>"));
        assert_eq!(xml.matches("<text>").count(), 1);
        let xml = toast_xml("A & B", "C:\\x\\'y'", None, false, None);
        assert!(xml.contains("A &amp; B"));
        assert!(xml.contains("C:\\x\\&apos;y&apos;"));
        assert_eq!(xml.matches("<text>").count(), 2);
        assert!(!xml.contains("<image "));
    }

    /// 【Windows通知测试】【预览图片】无参数，路径转换为可用的 file URI 并保留在通用模板中
    #[test]
    fn toast_xml_includes_a_local_preview_image() {
        let xml = toast_xml(
            "Screenshot copied",
            "",
            Some(std::path::Path::new("C:\\Users\\me\\shot.png")),
            false,
            None,
        );
        assert!(xml.contains("placement=\"hero\""));
        assert!(xml.contains("file:///C:/Users/me/shot.png"));
    }

    /// 【Windows通知测试】【点击打开】无参数，图片通知携带协议启动 URI，录像或缺失文件不携带
    #[test]
    fn image_notifications_launch_the_editor_on_click() {
        assert_eq!(
            launch_uri(Some(std::path::Path::new("C:\\Users\\me\\shot.png"))),
            Some("mark-shot-toast://open?path=C%3A%5CUsers%5Cme%5Cshot.png".into())
        );
        assert_eq!(
            launch_uri(Some(std::path::Path::new("C:\\Users\\me\\clip.mp4"))),
            None
        );
        assert_eq!(launch_uri(None), None);
        let xml = toast_xml(
            "Screenshot saved",
            "",
            None,
            false,
            Some("mark-shot-toast://open?path=shot.png"),
        );
        assert!(xml.starts_with("<toast activationType=\"protocol\" launch="));
    }

    /// 【Windows通知测试】【错误状态】无参数，失败通知携带提醒音色，成功通知保持默认提示音
    #[test]
    fn error_notifications_use_a_reminder_sound() {
        let failed = toast_xml("Recording failed", "disk full", None, true, None);
        assert!(failed.contains("ms-winsoundevent:Notification.Reminder"));
        let saved = toast_xml("Screenshot saved", "", None, false, None);
        assert!(!saved.contains("<audio "));
    }
}
