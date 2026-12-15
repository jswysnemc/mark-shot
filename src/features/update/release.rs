//! 【版本更新】【发布匹配】请求 GitHub Releases 接口并按当前平台、架构与安装方式挑选对应安装包

use std::time::Duration;

use serde::Deserialize;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use super::{
    install::{Environment, InstallKind},
    version::Version,
};

const TIMEOUT: Duration = Duration::from_secs(20);

/// 【版本更新】【资产描述】保存单个 Release 产物的名称、下载地址、体积与官方 SHA-256 摘要
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub download_url: String,
    pub size: u64,
    pub sha256: Option<String>,
}

/// 【版本更新】【发布信息】保存最新稳定版本的标签、版本号、发布页、更新日志与全部资产
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub tag: String,
    pub version: Version,
    pub html_url: String,
    pub notes: String,
    pub assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

/// 【版本更新】【接口查询】按 endpoint 拉取最新稳定版 Release 信息，失败或非稳定版返回明确错误
pub fn fetch_latest(endpoint: &str) -> Result<Release, String> {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .tls_config(tls)
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_recv_response(Some(TIMEOUT))
            .timeout_recv_body(Some(TIMEOUT))
            .build(),
    );
    let mut response = agent
        .get(endpoint)
        .header("Accept", "application/vnd.github+json")
        .header(
            "User-Agent",
            &format!("mark-shot/{}", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|error| format!("检查更新请求失败: {error}"))?;
    let status = response.status();
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|error| format!("读取更新响应失败: {error}"))?;
    if !status.is_success() {
        return Err(format!("更新接口返回 HTTP {status}"));
    }
    parse_release(&text)
}

/// 【版本更新】【响应解析】按 json 文本解析 GitHub Releases 对象并校验稳定版约束，返回结构化发布信息
pub fn parse_release(json: &str) -> Result<Release, String> {
    let parsed: ApiRelease =
        serde_json::from_str(json).map_err(|error| format!("解析发布信息失败: {error}"))?;
    if parsed.draft || parsed.prerelease {
        return Err("最新条目不是稳定版本".into());
    }
    let version = Version::parse(&parsed.tag_name)
        .filter(Version::is_stable)
        .ok_or_else(|| format!("无法识别发布版本号: {}", parsed.tag_name))?;
    let assets = parsed
        .assets
        .into_iter()
        .map(|asset| Asset {
            name: asset.name,
            download_url: asset.browser_download_url,
            size: asset.size,
            sha256: asset
                .digest
                .as_deref()
                .and_then(|digest| digest.strip_prefix("sha256:"))
                .map(|hex| hex.trim().to_ascii_lowercase())
                .filter(|hex| hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())),
        })
        .collect();
    Ok(Release {
        tag: parsed.tag_name,
        version,
        html_url: if parsed.html_url.is_empty() {
            "https://github.com/jswysnemc/mark-shot/releases/latest".into()
        } else {
            parsed.html_url
        },
        notes: parsed.body.unwrap_or_default(),
        assets,
    })
}

/// 【版本更新】【资产匹配】按 release 与 env 挑选最适配当前平台、架构与安装方式的官方资产，外部托管返回空值
pub fn select_asset<'a>(release: &'a Release, env: &Environment) -> Option<&'a Asset> {
    let arch = env.arch.as_str();
    match env.kind {
        InstallKind::MacOS => release.assets.iter().find(|asset| {
            let name = asset.name.to_ascii_lowercase();
            let target = name.split(['-', '.']).any(|part| {
                part == arch
                    || part == "universal"
                    || part == "universal2"
                    || (arch == "aarch64" && part == "arm64")
            });
            target
                && (name.contains("macos") || name.contains("darwin"))
                && [".dmg", ".pkg", ".zip", ".tar.gz"]
                    .iter()
                    .any(|suffix| name.ends_with(suffix))
        }),
        InstallKind::WindowsInstaller => release.assets.iter().find(|asset| {
            asset.name.contains("windows")
                && asset.name.contains(arch)
                && asset.name.ends_with("-setup.exe")
        }),
        InstallKind::WindowsPortable => release.assets.iter().find(|asset| {
            asset.name.contains("windows")
                && asset.name.contains(arch)
                && asset.name.ends_with(".zip")
        }),
        InstallKind::LinuxDeb => select_deb_asset(release, env),
        InstallKind::LinuxRpm => release.assets.iter().find(|asset| {
            asset.name.ends_with(".rpm")
                && !asset.name.ends_with(".src.rpm")
                && asset.name.contains(arch)
        }),
        InstallKind::LinuxAppImage => release
            .assets
            .iter()
            .find(|asset| asset.name.ends_with(".AppImage") && asset.name.contains(arch)),
        InstallKind::LinuxPortable => release.assets.iter().find(|asset| {
            asset.name.contains("linux")
                && asset.name.contains(arch)
                && asset.name.ends_with(".tar.gz")
        }),
        InstallKind::LinuxAur | InstallKind::LinuxFlatpak | InstallKind::LinuxNix => None,
    }
}

/// 【版本更新】【DEB 匹配】按发行版标签优先匹配精确 DEB 包，缺失时回退通用架构 DEB 包
fn select_deb_asset<'a>(release: &'a Release, env: &Environment) -> Option<&'a Asset> {
    let deb_arch = match env.arch.as_str() {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        other => other,
    };
    let qualifier = env
        .distro
        .as_ref()
        .and_then(|distro| distro.deb_qualifier());
    if let Some(tag) = qualifier
        && let Some(exact) = release.assets.iter().find(|asset| {
            asset.name.ends_with(".deb")
                && asset.name.contains(deb_arch)
                && asset.name.contains(tag)
        })
    {
        return Some(exact);
    }
    let generic_suffix = format!("_{deb_arch}.deb");
    release
        .assets
        .iter()
        .find(|asset| asset.name.ends_with(&generic_suffix))
}

/// 【版本更新】【日志摘要】按 notes 抽取前几行非空更新说明供通知与关于页展示，返回精简文本
pub fn summarize_notes(notes: &str, max_lines: usize, max_chars: usize) -> String {
    let mut collected = Vec::new();
    for line in notes.lines() {
        let cleaned = line.trim().trim_start_matches('#').trim();
        if cleaned.is_empty() {
            continue;
        }
        collected.push(cleaned);
        if collected.len() >= max_lines {
            break;
        }
    }
    let joined = collected.join("\n");
    match joined.char_indices().nth(max_chars) {
        Some((end, _)) => format!("{}…", &joined[..end]),
        None => joined,
    }
}
