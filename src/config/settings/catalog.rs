//! 【设置窗口】【分类目录】按使用任务组织设置，字段名与运行时配置保持一致

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Appearance,
    Capture,
    Recording,
    Keys,
    Ocr,
    Translation,
    Advanced,
    Toolbar,
    About,
    Storage,
    Pinned,
    Integrations,
}

impl Page {
    pub const ALL: [Self; 12] = [
        Self::Appearance,
        Self::Capture,
        Self::Recording,
        Self::Toolbar,
        Self::Keys,
        Self::Ocr,
        Self::Translation,
        Self::Storage,
        Self::Pinned,
        Self::Integrations,
        Self::Advanced,
        Self::About,
    ];
    /// 【设置窗口】【分类标题】按 chinese 返回当前分类名称，无副作用
    pub fn title(self, chinese: bool) -> &'static str {
        let labels = match self {
            Self::Appearance => ("外观与语言", "Appearance"),
            Self::Capture => ("截图与标注", "Capture"),
            Self::Recording => ("屏幕录制", "Recording"),
            Self::Keys => ("快捷键", "Shortcuts"),
            Self::Ocr => ("文字识别", "OCR"),
            Self::Translation => ("翻译服务", "Translation"),
            Self::Advanced => ("高级", "Advanced"),
            Self::Toolbar => ("工具栏", "Toolbar"),
            Self::Storage => ("存储与历史", "Storage"),
            Self::Pinned => ("贴图与外框", "Pins & frames"),
            Self::Integrations => ("上传与集成", "Integrations"),
            Self::About => ("关于", "About"),
        };
        if chinese { labels.0 } else { labels.1 }
    }
}

#[derive(Clone, Copy)]
pub enum Kind {
    Link(Page),
    Toggle,
    Choice(&'static [&'static str]),
    Segments(&'static [&'static str]),
    Text,
    Color,
    Shortcut,
}

#[derive(Clone)]
pub struct Entry {
    pub page: Page,
    pub section: &'static str,
    pub key: &'static str,
    pub labels: (&'static str, &'static str),
    pub kind: Kind,
}

impl Entry {
    /// 【设置窗口】【业务说明】按 chinese 返回设置作用和生效阶段，说明不显示内部配置键
    pub fn help(&self, chinese: bool) -> &'static str {
        if let Some(help) = super::capture::help(self.key, chinese) {
            return help;
        }
        let labels = match (self.section, self.key) {
            ("pinned", "auto_text_selection") => (
                "新贴图自动识别文字，识别完成后可直接拖动选字；需要已安装的识别资源",
                "Recognize new pins automatically, then drag to select text; requires installed OCR resources",
            ),
            #[cfg(target_os = "linux")]
            ("pinned", "mark_shot_pin") => (
                "在 GNOME Wayland 安装或启用 Mark Shot Pin 扩展，可保留选区位置并切换置顶",
                "Install or enable Mark Shot Pin on GNOME Wayland to position pins and toggle Always on Top",
            ),
            ("recording", "directory") => (
                "留空保存到视频目录中的 Mark Shot 文件夹；也可指定完整路径",
                "Empty uses Videos/Mark Shot; otherwise enter a full path",
            ),
            ("recording", "encoder") => (
                "自动优先硬件编码；失败会显示原因，软件模式可能增加占用",
                "Automatic prefers hardware; errors show details. Software may use more CPU",
            ),
            ("recording", "video_codec") => (
                "AV1 在停止后用系统 FFmpeg 的 libaom-av1 转换 MP4 或 MKV，失败保留原视频",
                "AV1 converts MP4 or MKV after stopping with system FFmpeg (libaom-av1). Failures retain the original",
            ),
            ("recording", "ffmpeg_args") => (
                "仅用于 AV1，例如 -crf 28 -cpu-used 6。支持 -b:v、-threads、-g 和 -row-mt",
                "AV1 only, e.g. -crf 28 -cpu-used 6. Also supports -b:v, -threads, -g and -row-mt",
            ),
            ("recording", "format") => (
                "GIF 在停止后转换，不含音频；转换失败保留原始视频",
                "GIF is converted after stopping, without audio; failed exports keep the video",
            ),
            ("recording", "keep_controls_visible") => (
                "下次录制生效；隐藏后录制继续，可再次进入截图界面或通过托盘暂停、继续和停止",
                "Applies next recording; hidden controls leave recording active. Open capture or use the tray to pause, resume or stop",
            ),
            ("recording", "show_hidden_notice") => (
                "关闭后隐藏控制面板时不再显示操作提示；录制仍在后台继续",
                "Suppresses the hint after hiding the controls; recording keeps running in the background",
            ),
            ("recording", _) => (
                "下次录制生效；从托盘的屏幕录制入口开始",
                "Applies to the next session; start from the tray Recording action",
            ),
            ("desktop", "autostart") => (
                "登录系统后自动在后台启动；关闭后移除当前用户的启动项",
                "Starts in the background after signing in; disabling removes the current user's startup entry",
            ),
            #[cfg(target_os = "macos")]
            ("desktop", "tray_enabled") => (
                "在菜单栏访问截图、贴图、录制、历史和设置",
                "Access capture, pinning, recording, history and settings from the menu bar",
            ),
            #[cfg(not(target_os = "macos"))]
            ("desktop", "tray_enabled") => (
                "后台保留截图、贴图、设置和退出菜单；需要桌面提供托盘区域",
                "Keeps capture, pin, settings and quit actions available in the desktop tray",
            ),
            #[cfg(target_os = "macos")]
            ("desktop", "shortcuts_enabled") => (
                "在其他应用中截图或控制录制，录制使用编辑器的首个按键组合",
                "Capture or control recording from other apps using the first recording shortcut",
            ),
            #[cfg(not(target_os = "macos"))]
            ("desktop", "shortcuts_enabled") => (
                "在其他应用中也能截图；Wayland 由系统授权并确认绑定",
                "Capture from other apps; Wayland requires system shortcut approval",
            ),
            ("desktop", "screenshot_shortcut") => (
                "按下组合键重新绑定；系统占用或授权失败会显示原因",
                "Press a key combination to rebind; conflicts and permission errors are reported",
            ),
            #[cfg(target_os = "macos")]
            ("desktop", "active_window_shortcut") => (
                "直接截取前台窗口，留空禁用",
                "Capture the frontmost window. Leave blank to disable",
            ),
            #[cfg(not(target_os = "macos"))]
            ("desktop", "active_window_shortcut") => (
                "KDE Wayland 与 Windows 上截图当前活动窗口；留空禁用，KDE 的实际按键由系统确认",
                "Captures the active window on KDE Wayland and Windows; leave empty to disable. KDE confirms the binding",
            ),
            ("desktop", "pin_clipboard_shortcut") => (
                "在其他应用中将剪贴板内容贴到桌面，留空禁用。也可绑定 mark-shot --pin-clipboard",
                "Pin clipboard content from any app. Leave blank to disable or bind mark-shot --pin-clipboard",
            ),
            ("desktop", "take_over_win_shift_s") => (
                "Windows 专属：在 Mark Shot 运行时用 Win+Shift+S 打开 Mark Shot，而不是系统截图工具",
                "Windows only: while Mark Shot runs, Win+Shift+S opens Mark Shot instead of the system Snipping Tool",
            ),
            ("desktop", "take_over_print_screen") => (
                "Windows 专属：在 Mark Shot 运行时用单独的 PrintScreen 打开 Mark Shot；Alt+PrintScreen 不受影响",
                "Windows only: while Mark Shot runs, bare Print Screen opens Mark Shot; Alt+Print Screen is left alone",
            ),
            ("ui", "language") => (
                "界面语言；环境变量覆盖时以环境为准",
                "Interface language; environment override takes priority",
            ),
            #[cfg(target_os = "linux")]
            ("ui", "theme") => (
                "选择手动界面主题，同时关闭 Matugen 配色",
                "Choose an interface theme and turn off Matugen colors",
            ),
            #[cfg(not(target_os = "linux"))]
            ("ui", "theme") => (
                "立即切换截图与原生窗口配色",
                "Immediately changes editor and window colors",
            ),
            ("ui", "apply_matugen") => (
                "使用 Matugen 为 Mark Shot 生成的配色。尚未生成时沿用当前主题",
                "Use the Matugen palette generated for Mark Shot. Keeps the current theme until a palette is available",
            ),
            ("notifications", "enabled") => (
                "复制或保存完成时发送桌面通知",
                "Desktop notification after copying or saving",
            ),
            ("notifications", "preview") => (
                "完成通知附带截图预览，不改变导出图片",
                "Screenshot thumbnail in completion notifications",
            ),
            ("general", "to") => (
                "按 Enter 时执行此操作；双击动作单独配置",
                "Action on Enter; double-click has its own setting",
            ),
            ("save", "format") => (
                "选择无损截图文件格式，剪贴板和历史记录保持 PNG",
                "Lossless screenshot format. Clipboard and history keep PNG",
            ),
            ("save", "directory") => (
                "绝对路径，或图片目录下的相对路径",
                "Absolute path, or relative to your Pictures folder",
            ),
            ("save", "filename_format") => (
                "使用日期格式，如 %Y-%m-%d_%H-%M-%S",
                "Date pattern, e.g. %Y-%m-%d_%H-%M-%S",
            ),
            ("save", "month_format") => (
                "月份子目录；留空直接存入保存目录",
                "Month subfolder; leave empty to save directly",
            ),
            ("save", "remember_last_dir") => (
                "未指定 --output 时，「另存为」优先打开上次保存成功的目录；目录不存在时回退默认目录",
                "Opens Save As in the last saved folder unless --output is set; falls back to the default folder if missing",
            ),
            ("startup", "include_cursor") => (
                "下次捕获时把系统指针写入截图",
                "Embeds the system pointer in the next capture",
            ),
            ("startup", "selection_loupe") => (
                "开始框选时显示像素、颜色值和坐标，完成后隐藏",
                "Pixels, color and coordinates while creating a region; hidden after selection",
            ),
            ("startup", "normal_tool") => (
                "完成框选后自动进入所选标注工具",
                "Annotation tool selected after drawing a region",
            ),
            ("startup", "file_default_tool") => (
                "下次打开图片或贴图编辑时使用",
                "Initial tool when opening an image or editing a pin",
            ),
            ("region_detection", _) => (
                "下次截图悬停时识别图像内容边界",
                "Detects image regions when hovering in the next capture",
            ),
            ("window_detection", _) => (
                "下次截图悬停时识别窗口边界",
                "Detects window bounds when hovering in the next capture",
            ),
            ("history", _) => (
                "将完成的截图加入历史，可从历史重新打开",
                "Keeps completed captures available in history",
            ),
            ("keys", _) => (
                "截图编辑器内生效，不是桌面全局快捷键",
                "Editor shortcut, not a desktop-global hotkey",
            ),
            ("ocr", "mode") => (
                "下次截图生效；按需模式在识别后释放引擎",
                "Next capture; on-demand releases the engine after OCR",
            ),
            ("ocr", "engine") => (
                "下次截图生效；本地模型需要手动下载，云端接口会上传裁剪区域并按页计费",
                "Next capture; local models need a manual download, the cloud API uploads the region and bills per page",
            ),
            ("ocr", "deepseek.api_key") => (
                "保存在配置文件中；也可用 MARK_SHOT_DEEPSEEK_API_KEY 覆盖",
                "Stored in the config file; MARK_SHOT_DEEPSEEK_API_KEY overrides it",
            ),
            ("ocr", "deepseek.endpoint") => (
                "留空使用 https://api.deepseek.com/v1/tools/ocr",
                "Empty uses https://api.deepseek.com/v1/tools/ocr",
            ),
            ("ocr", "deepseek.purpose") => (
                "排版识别返回文字坐标；找不到文字时自动再按纯文本识别一次",
                "Layout returns text boxes; falls back to plain text when it finds none",
            ),
            ("ocr", "resources") => (
                "查看安装状态、下载推理库与其他语言",
                "Inspect installation, download runtime and language models",
            ),
            ("ocr", "download_mirror") => (
                "加速推理库与语言包下载，镜像异常时自动回退 GitHub 直连并校验 SHA-256",
                "Accelerates runtime and model downloads with SHA-256 verification and direct fallback",
            ),
            ("startup", "default_color") => (
                "#RRGGBB 或 #RRGGBBAA；恢复后使用当前工具颜色",
                "#RRGGBB or #RRGGBBAA; reset uses the current tool color",
            ),
            ("startup", "default_tool" | "fullscreen_default_tool") => (
                "显示此截图入口实际使用的工具",
                "Shows the tool used by this capture entry point",
            ),
            ("upload", "command") => (
                "主动上传时执行；环境变量可覆盖",
                "Runs on upload; environment may override",
            ),
            ("update", "check_enabled") => (
                "后台运行时按周期检查 GitHub Releases 最新稳定版本并通知提醒",
                "Periodically checks GitHub Releases for new stable versions in the background",
            ),
            ("update", "auto_install") => (
                "发现新版本后自动校验并安装（Windows 安装/便携版与 Linux AppImage/便携版生效，不干扰 AUR/Flatpak）",
                "Automatically verifies and installs updates on Windows and portable/AppImage Linux without conflicting with AUR or Flatpak",
            ),
            ("update", "check_interval_hours") => (
                "两次自动检查更新之间的最小间隔小时数（1–720）",
                "Minimum hours between automatic update checks (1–720)",
            ),
            ("update", "skipped_version") => (
                "忽略该版本的更新提醒，留空恢复全部新版本提示",
                "Skip update notifications for this version; leave empty to notify for all newer releases",
            ),
            ("upload", "env") => (
                "键值均为字符串，如 {\"TOKEN\":\"value\"}",
                "String values, e.g. {\"TOKEN\":\"value\"}",
            ),
            ("ocr", "device") => (
                "下一次引擎初始化时使用；GPU 需要对应构建",
                "Used at engine initialization; GPU requires a GPU build",
            ),
            ("general", "overlay") => (
                "下次截图生效；自动按合成器能力选择",
                "Next capture; auto chooses based on compositor support",
            ),
            ("log", _) => (
                "下次启动生效，用于定位捕获或绘制问题",
                "Next launch; diagnostic output for capture and rendering",
            ),
            _ => ("", ""),
        };
        if chinese { labels.0 } else { labels.1 }
    }
    /// 【设置窗口】【字段名称】按 chinese 返回字段名称，配置键不作为主要界面文案
    pub fn label(&self, chinese: bool) -> &'static str {
        if chinese {
            self.labels.0
        } else {
            self.labels.1
        }
    }
}

macro_rules! entry {
    ($page:ident, $section:literal, $key:literal, $cn:literal, $en:literal, $kind:expr) => {
        Entry {
            page: Page::$page,
            section: $section,
            key: $key,
            labels: ($cn, $en),
            kind: $kind,
        }
    };
}

pub(super) const BASE: &[Entry] = &[
    entry!(
        Appearance,
        "ui",
        "language",
        "界面语言",
        "Language",
        Kind::Choice(&["system", "chinese", "english"])
    ),
    entry!(
        Appearance,
        "ui",
        "theme",
        "界面主题",
        "Theme",
        Kind::Segments(&["light", "dark", "system"])
    ),
    #[cfg(target_os = "linux")]
    entry!(
        Appearance,
        "ui",
        "apply_matugen",
        "应用 Matugen 配色",
        "Apply Matugen colors",
        Kind::Toggle
    ),
    entry!(
        Appearance,
        "notifications",
        "enabled",
        "完成后显示通知",
        "Completion notifications",
        Kind::Toggle
    ),
    entry!(
        Appearance,
        "notifications",
        "preview",
        "通知中显示缩略图",
        "Notification thumbnails",
        Kind::Toggle
    ),
    entry!(
        Capture,
        "general",
        "to",
        "默认完成操作",
        "Default output",
        Kind::Choice(&["c", "s", "cs", "p", "cp", "sp", "csp", ""])
    ),
    entry!(
        Storage,
        "save",
        "directory",
        "截图保存目录",
        "Screenshot directory",
        Kind::Text
    ),
    entry!(
        Storage,
        "save",
        "format",
        "截图格式",
        "Screenshot format",
        Kind::Segments(&["png", "jxl"])
    ),
    entry!(
        Storage,
        "save",
        "filename_format",
        "文件名格式",
        "Filename format",
        Kind::Text
    ),
    entry!(
        Capture,
        "startup",
        "include_cursor",
        "截图包含鼠标指针",
        "Include pointer",
        Kind::Toggle
    ),
    entry!(
        Capture,
        "startup",
        "selection_loupe",
        "选区放大预览",
        "Selection magnifier",
        Kind::Toggle
    ),
    entry!(
        Capture,
        "startup",
        "normal_tool",
        "选区完成后的工具",
        "Tool after selection",
        Kind::Choice(super::extra::TOOLS)
    ),
    entry!(
        Capture,
        "startup",
        "file_default_tool",
        "图片编辑默认工具",
        "Image editor tool",
        Kind::Choice(super::extra::TOOLS)
    ),
    entry!(
        Capture,
        "region_detection",
        "enabled",
        "自动识别内容区域",
        "Detect content regions",
        Kind::Toggle
    ),
    entry!(
        Capture,
        "window_detection",
        "enabled",
        "自动识别窗口",
        "Detect windows",
        Kind::Toggle
    ),
    entry!(
        Storage,
        "history",
        "enabled",
        "记录截图历史",
        "Capture history",
        Kind::Toggle
    ),
    entry!(
        Storage,
        "save",
        "month_format",
        "月份子目录格式",
        "Month subfolder pattern",
        Kind::Text
    ),
    entry!(
        Storage,
        "save",
        "remember_last_dir",
        "记住上次另存为目录",
        "Remember last Save As folder",
        Kind::Toggle
    ),
    entry!(
        Keys,
        "keys",
        "copy",
        "复制截图",
        "Copy screenshot",
        Kind::Shortcut
    ),
    entry!(
        Keys,
        "keys",
        "save",
        "保存截图",
        "Save screenshot",
        Kind::Shortcut
    ),
    entry!(
        Keys,
        "keys",
        "pin",
        "贴图",
        "Pin screenshot",
        Kind::Shortcut
    ),
    entry!(
        Keys,
        "keys",
        "scroll_capture",
        "滚动截图",
        "Scrolling capture",
        Kind::Shortcut
    ),
    entry!(
        Keys,
        "keys",
        "tool_eyedropper",
        "取色标注",
        "Color annotation",
        Kind::Shortcut
    ),
    entry!(
        Keys,
        "keys",
        "tool_text",
        "文字工具",
        "Text tool",
        Kind::Shortcut
    ),
    entry!(Keys, "keys", "undo", "撤销", "Undo", Kind::Shortcut),
    entry!(Keys, "keys", "redo", "重做", "Redo", Kind::Shortcut),
    entry!(
        Ocr,
        "ocr",
        "engine",
        "识别引擎",
        "OCR engine",
        Kind::Choice(if cfg!(target_os = "windows") {
            &["ask", "system", "paddle", "deepseek"]
        } else {
            &["paddle", "deepseek"]
        })
    ),
    entry!(
        Ocr,
        "ocr",
        "mode",
        "识别引擎运行方式",
        "Engine lifetime",
        Kind::Choice(&["on-demand", "at-launch", "daemon"])
    ),
    entry!(
        Ocr,
        "ocr",
        "download_mirror",
        "识别资源下载源",
        "Resource download source",
        Kind::Choice(&["", "https://ghfast.top/", "https://gh-proxy.com/"])
    ),
    entry!(
        Ocr,
        "ocr",
        "device",
        "计算设备",
        "Compute device",
        Kind::Choice(if cfg!(feature = "ocr-gpu") {
            &["cpu", "auto", "gpu"]
        } else {
            &["cpu", "auto"]
        })
    ),
    entry!(
        Advanced,
        "general",
        "overlay",
        "截图窗口方式",
        "Capture surface",
        Kind::Choice(&["auto", "layer", "window"])
    ),
    entry!(
        Advanced,
        "log",
        "level",
        "日志级别",
        "Log level",
        Kind::Choice(&["off", "error", "info"])
    ),
];

/// 【设置窗口】【选项文案】将稳定配置 value 转为易读文案，chinese 控制界面语言，未知值原样显示
pub fn value_label(value: &str, chinese: bool) -> &str {
    if !chinese {
        return if value.is_empty() {
            "Not configured"
        } else {
            value
        };
    }
    match value {
        "system" => "跟随系统",
        "chinese" => "简体中文",
        "english" => "English",
        "light" => "浅色",
        "dark" => "深色",
        "c" => "复制",
        "s" => "保存",
        "cs" => "复制并保存",
        "p" => "贴图",
        "cp" => "复制并贴图",
        "sp" => "保存并贴图",
        "csp" => "复制、保存并贴图",
        "at-launch" => "截图时启动",
        "" => "未配置",
        "highlighter" => "荧光笔",
        "laser" => "激光笔",
        "marker" => "标记",
        "ruler" => "标尺",
        "magnifier" => "放大镜",
        "number" => "编号",
        "line" => "直线",
        "circle" => "椭圆",
        "numerated-arrow" => "编号箭头",
        "redact" => "马赛克",
        "ocr" => "文字识别",
        "gpu" => "图形处理器",
        "true" => "已开启",
        "false" => "已关闭",
        "auto" => "自动",
        "cpu" => "处理器",
        "cuda" => "CUDA",
        "on-demand" => "按需启动",
        "ask" => "首次使用时选择",
        "paddle" => "本地模型 OCR",
        "deepseek" => "DeepSeek 云端 OCR",
        "daemon" => "常驻后台",
        "selection" => "选区",
        "pick" => "选择标注",
        "text" => "文字",
        "pen" => "画笔",
        "rectangle" => "矩形",
        "arrow" => "箭头",
        "eyedropper" => "取色标注",
        "layer" => "桌面覆盖层",
        "window" => "普通窗口",
        "off" => "关闭",
        "error" => "错误",
        "info" => "运行信息",
        _ => value,
    }
}
