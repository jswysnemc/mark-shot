//! 【版本更新】【安装探测】识别当前运行实例的安装来源、系统架构与发行版，避免与系统包管理器冲突

use std::path::{Path, PathBuf};

/// 【版本更新】【安装方式】区分安装包、便携包与外部包管理器托管方式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallKind {
    MacOS,
    WindowsInstaller,
    WindowsPortable,
    LinuxDeb,
    LinuxRpm,
    LinuxAppImage,
    LinuxPortable,
    LinuxAur,
    LinuxFlatpak,
    LinuxNix,
}

impl InstallKind {
    /// 【版本更新】【显示名称】按 chinese 返回面向用户的安装方式说明文本
    pub fn label(self, chinese: bool) -> &'static str {
        match (self, chinese) {
            (Self::MacOS, _) => "macOS",
            (Self::WindowsInstaller, true) => "Windows 安装版",
            (Self::WindowsInstaller, false) => "Windows Installer",
            (Self::WindowsPortable, true) => "Windows 便携版",
            (Self::WindowsPortable, false) => "Windows Portable",
            (Self::LinuxDeb, true) => "Linux DEB 包",
            (Self::LinuxDeb, false) => "Linux DEB package",
            (Self::LinuxRpm, true) => "Linux RPM 包",
            (Self::LinuxRpm, false) => "Linux RPM package",
            (Self::LinuxAppImage, true) => "Linux AppImage",
            (Self::LinuxAppImage, false) => "Linux AppImage",
            (Self::LinuxPortable, true) => "Linux 便携版",
            (Self::LinuxPortable, false) => "Linux Portable",
            (Self::LinuxAur, true) => "Arch / AUR 托管",
            (Self::LinuxAur, false) => "Arch / AUR managed",
            (Self::LinuxFlatpak, true) => "Flatpak 托管",
            (Self::LinuxFlatpak, false) => "Flatpak managed",
            (Self::LinuxNix, true) => "Nix 托管",
            (Self::LinuxNix, false) => "Nix managed",
        }
    }

    /// 【版本更新】【外部托管】无参数，返回是否由 AUR/Flatpak/Nix 等外部包管理器维护
    pub fn is_externally_managed(self) -> bool {
        matches!(
            self,
            Self::MacOS | Self::LinuxAur | Self::LinuxFlatpak | Self::LinuxNix
        )
    }

    /// 【版本更新】【免提权静默更新】无参数，返回当前安装方式是否支持后台静默升级
    pub fn supports_unattended_update(self) -> bool {
        matches!(
            self,
            Self::WindowsInstaller
                | Self::WindowsPortable
                | Self::LinuxAppImage
                | Self::LinuxPortable
        )
    }

    /// 【版本更新】【升级提示】按 chinese 返回外部托管方式对应的推荐升级命令
    pub fn external_upgrade_hint(self, chinese: bool) -> Option<&'static str> {
        match (self, chinese) {
            (Self::LinuxAur, true) => {
                Some("当前通过 AUR/pacman 安装，请使用 yay -Syu 或 paru -Syu 升级")
            }
            (Self::LinuxAur, false) => {
                Some("Installed via AUR/pacman; upgrade with yay -Syu or paru -Syu")
            }
            (Self::LinuxFlatpak, true) => Some("当前通过 Flatpak 安装，请使用 flatpak update 升级"),
            (Self::LinuxFlatpak, false) => {
                Some("Installed via Flatpak; upgrade with flatpak update")
            }
            (Self::LinuxNix, true) => Some("当前通过 Nix 安装，请更新 flake 或 nix profile 升级"),
            (Self::LinuxNix, false) => {
                Some("Installed via Nix; upgrade through your flake or nix profile")
            }
            _ => None,
        }
    }
}

/// 【版本更新】【发行版信息】保存解析自 /etc/os-release 的发行版标识与版本号
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Distro {
    pub id: String,
    pub id_like: Vec<String>,
    pub version_id: String,
}

impl Distro {
    /// 【版本更新】【解析发行版】按 os-release 文本解析 ID、ID_LIKE 与 VERSION_ID，返回结构化描述
    pub fn parse(content: &str) -> Self {
        let mut distro = Self::default();
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let Some((key, raw)) = trimmed.split_once('=') else {
                continue;
            };
            let value = raw
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_lowercase();
            match key.trim() {
                "ID" => distro.id = value,
                "ID_LIKE" => {
                    distro.id_like = value.split_whitespace().map(str::to_owned).collect();
                }
                "VERSION_ID" => distro.version_id = value,
                _ => {}
            }
        }
        distro
    }

    /// 【版本更新】【家族匹配】按 family 判断当前发行版或其派生链是否属于指定家族，返回布尔结果
    pub fn is_family(&self, family: &str) -> bool {
        self.id == family || self.id_like.iter().any(|item| item == family)
    }

    /// 【版本更新】【DEB 标签】无参数，返回与 Release 文件名一致的发行版后缀（如 ubuntu26.04、debian13）
    pub fn deb_qualifier(&self) -> Option<&'static str> {
        if self.id == "ubuntu" {
            if self.version_id.starts_with("26.04") {
                return Some("ubuntu26.04");
            }
            if self.version_id.starts_with("24.04") {
                return Some("ubuntu24.04");
            }
        }
        if self.id == "debian" && self.version_id.starts_with("13") {
            return Some("debian13");
        }
        None
    }
}

/// 【版本更新】【运行环境】汇总操作系统、架构、安装方式、发行版与当前可执行文件路径
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Environment {
    pub os: String,
    pub arch: String,
    pub kind: InstallKind,
    pub distro: Option<Distro>,
    pub exe_path: Option<PathBuf>,
}

impl Environment {
    pub fn missing_macos_package(&self, chinese: bool) -> String {
        if chinese {
            format!("未提供适用于 macOS {} 的安装包", self.arch)
        } else {
            format!("No compatible package for macOS {}", self.arch)
        }
    }

    /// 【版本更新】【环境探测】无参数，探测当前运行进程的安装来源与平台特征，返回环境快照
    pub fn detect() -> Self {
        let exe_path = std::env::current_exe().ok();
        let os = std::env::consts::OS.to_owned();
        let arch = std::env::consts::ARCH.to_owned();
        #[cfg(target_os = "windows")]
        {
            let kind = detect_windows_kind(exe_path.as_deref());
            Self {
                os,
                arch,
                kind,
                distro: None,
                exe_path,
            }
        }
        #[cfg(target_os = "macos")]
        {
            Self {
                os,
                arch,
                kind: InstallKind::MacOS,
                distro: None,
                exe_path,
            }
        }
        #[cfg(target_os = "linux")]
        {
            let distro = std::fs::read_to_string("/etc/os-release")
                .ok()
                .map(|text| Distro::parse(&text));
            let appimage = std::env::var_os("APPIMAGE").filter(|value| !value.is_empty());
            let flatpak =
                std::env::var_os("FLATPAK_ID").is_some() || Path::new("/.flatpak-info").exists();
            let kind = detect_linux_kind(
                exe_path.as_deref(),
                distro.as_ref(),
                appimage.is_some(),
                flatpak,
            );
            Self {
                os,
                arch,
                kind,
                distro,
                exe_path,
            }
        }
    }
}

/// 【版本更新】【Windows 判定】按 exe_path 所在目录是否包含 Inno Setup 卸载器区分安装版与便携版，返回安装方式
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn detect_windows_kind(exe_path: Option<&Path>) -> InstallKind {
    let Some(dir) = exe_path.and_then(Path::parent) else {
        return InstallKind::WindowsPortable;
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return InstallKind::WindowsPortable;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if name.starts_with("unins") && name.ends_with(".exe") {
            return InstallKind::WindowsInstaller;
        }
    }
    InstallKind::WindowsPortable
}

/// 【版本更新】【Linux 判定】按可执行路径、发行版、AppImage 与 Flatpak 标记识别安装方式，返回安装类型
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn detect_linux_kind(
    exe_path: Option<&Path>,
    distro: Option<&Distro>,
    is_appimage: bool,
    is_flatpak: bool,
) -> InstallKind {
    // 1. 【版本更新】【沙箱与容器优先】优先识别 Flatpak、AppImage 与 Nix 路径
    if is_flatpak {
        return InstallKind::LinuxFlatpak;
    }
    if is_appimage {
        return InstallKind::LinuxAppImage;
    }
    if let Some(path) = exe_path {
        let text = path.to_string_lossy();
        if text.starts_with("/nix/store/") {
            return InstallKind::LinuxNix;
        }
        // 2. 【版本更新】【系统包路径】位于系统标准目录时按发行版家族判断 DEB、RPM 或 AUR
        let system_managed = text.starts_with("/usr/bin/") || text.starts_with("/bin/");
        if system_managed && let Some(distro) = distro {
            if distro.is_family("arch") {
                return InstallKind::LinuxAur;
            }
            if distro.is_family("debian") || distro.is_family("ubuntu") {
                return InstallKind::LinuxDeb;
            }
            if distro.is_family("fedora") || distro.is_family("rhel") || distro.is_family("suse") {
                return InstallKind::LinuxRpm;
            }
        }
    }
    InstallKind::LinuxPortable
}
