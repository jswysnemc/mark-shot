//! 【版本更新】【下载校验】流式下载官方发布产物并校验 SHA-256 摘要，防止损坏或篡改文件进入安装阶段

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use super::release::Asset;

const MAX_ASSET_BYTES: u64 = 512 * 1024 * 1024;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);

/// 【版本更新】【摘要编码】将 bytes 编码为小写十六进制字符串，返回 64 位 SHA-256 文本
pub(crate) fn hex_lower(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write;
        let _ = write!(&mut output, "{byte:02x}");
    }
    output
}

/// 【版本更新】【文件摘要】计算 path 对应文件的 SHA-256 摘要，返回小写十六进制文本或读取错误
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|error| format!("读取下载文件失败: {error}"))?;
    let mut hasher = hmac_sha256::Hash::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("读取下载文件失败: {error}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex_lower(&hasher.finalize()))
}

/// 【版本更新】【下载并校验】将 asset 下载到 directory 中并核对官方 SHA-256 摘要，返回已校验文件路径
pub fn download_verified(asset: &Asset, directory: &Path) -> Result<PathBuf, String> {
    // 1. 【版本更新】【文件名清理】仅保留文件名部分，禁止路径穿越写入目标目录之外
    let file_name = Path::new(&asset.name)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty() && *name != "." && *name != "..")
        .ok_or_else(|| format!("非法资产文件名: {}", asset.name))?;
    fs::create_dir_all(directory).map_err(|error| format!("创建临时下载目录失败: {error}"))?;
    let destination = directory.join(file_name);

    // 2. 【版本更新】【流式下载】通过系统 TLS 根证书下载并边写边算 SHA-256
    let tls = TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .tls_config(tls)
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_recv_body(Some(DOWNLOAD_TIMEOUT))
            .build(),
    );
    let mut response = agent
        .get(&asset.download_url)
        .header(
            "User-Agent",
            &format!("mark-shot/{}", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|error| format!("下载更新包失败: {error}"))?;
    if !response.status().is_success() {
        return Err(format!("下载更新包返回 HTTP {}", response.status()));
    }
    let mut reader = response.body_mut().as_reader();
    let mut file =
        File::create(&destination).map_err(|error| format!("创建临时文件失败: {error}"))?;
    let mut hasher = hmac_sha256::Hash::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut written: u64 = 0;
    loop {
        let count = reader
            .read(&mut buffer)
            .map_err(|error| format!("读取下载流失败: {error}"))?;
        if count == 0 {
            break;
        }
        written = written.saturating_add(count as u64);
        if written > MAX_ASSET_BYTES {
            let _ = fs::remove_file(&destination);
            return Err("下载文件超过体积安全上限".into());
        }
        file.write_all(&buffer[..count])
            .map_err(|error| format!("写入下载文件失败: {error}"))?;
        hasher.update(&buffer[..count]);
    }
    file.flush()
        .map_err(|error| format!("刷新下载文件失败: {error}"))?;
    drop(file);

    // 3. 【版本更新】【摘要校验】存在官方 digest 时严格比对 SHA-256，不匹配立即删除文件
    let actual = hex_lower(&hasher.finalize());
    if let Some(expected) = &asset.sha256
        && &actual != expected
    {
        let _ = fs::remove_file(&destination);
        return Err(format!("SHA-256 校验失败: 期望 {expected}，实际 {actual}"));
    }
    log::info!(
        "【版本更新】【下载完成】file={} bytes={} sha256={actual}",
        destination.display(),
        written
    );
    Ok(destination)
}
