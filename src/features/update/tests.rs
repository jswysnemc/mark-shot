//! 【版本更新回归】【单元测试】覆盖语义版本比较、平台安装方式识别、资产匹配、校验与端到端桩服务查询

use super::{
    apply::{extract_zip_safely, windows_installer_script, windows_portable_script},
    download::{download_verified, hex_lower, sha256_file},
    install::{Distro, Environment, InstallKind, detect_linux_kind, detect_windows_kind},
    release::{Asset, Release, parse_release, select_asset, summarize_notes},
    state::UpdateState,
    version::Version,
};
use std::{
    io::{Read, Write},
    net::TcpListener,
    path::Path,
};

/// 【版本更新测试】【版本比较】无参数，验证 v 前缀解析、稳定版优先于预发布版与非法格式拒绝
#[test]
fn semver_parsing_and_ordering() {
    let v026 = Version::parse("v0.2.6").unwrap();
    let v027_rc = Version::parse("0.2.7-rc.1").unwrap();
    let v027 = Version::parse("v0.2.7").unwrap();
    let v100 = Version::parse("1.0.0+build12").unwrap();
    assert!(v026.is_stable());
    assert!(!v027_rc.is_stable());
    assert!(v026 < v027_rc);
    assert!(v027_rc < v027);
    assert!(v027 < v100);
    assert!(v027.matches_text("0.2.7"));
    assert!(v027.matches_text("v0.2.7"));
    assert!(Version::parse("invalid").is_none());
    assert!(Version::parse("0.2").is_none());
}

/// 【版本更新测试】【安装探测】无参数，验证 Windows 安装版/便携版及 Linux DEB/RPM/AUR/Flatpak/AppImage/Nix 识别
#[test]
fn detects_windows_and_linux_installation_kinds() {
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("mark-shot.exe");
    std::fs::write(&exe, b"exe").unwrap();
    assert_eq!(
        detect_windows_kind(Some(&exe)),
        InstallKind::WindowsPortable
    );
    std::fs::write(dir.path().join("unins000.exe"), b"unins").unwrap();
    assert_eq!(
        detect_windows_kind(Some(&exe)),
        InstallKind::WindowsInstaller
    );

    let fedora = Distro::parse("ID=fedora\nVERSION_ID=45\n");
    let ubuntu = Distro::parse("ID=ubuntu\nID_LIKE=debian\nVERSION_ID=\"26.04\"\n");
    let arch = Distro::parse("ID=cachyos\nID_LIKE=arch\n");
    assert_eq!(
        detect_linux_kind(
            Some(Path::new("/usr/bin/mark-shot")),
            Some(&fedora),
            false,
            false
        ),
        InstallKind::LinuxRpm
    );
    assert_eq!(
        detect_linux_kind(
            Some(Path::new("/usr/bin/mark-shot")),
            Some(&ubuntu),
            false,
            false
        ),
        InstallKind::LinuxDeb
    );
    assert_eq!(
        detect_linux_kind(
            Some(Path::new("/usr/bin/mark-shot")),
            Some(&arch),
            false,
            false
        ),
        InstallKind::LinuxAur
    );
    assert_eq!(
        detect_linux_kind(
            Some(Path::new("/home/user/.local/bin/mark-shot")),
            Some(&fedora),
            false,
            false
        ),
        InstallKind::LinuxPortable
    );
    assert_eq!(
        detect_linux_kind(
            Some(Path::new("/tmp/mount/mark-shot")),
            Some(&ubuntu),
            true,
            false
        ),
        InstallKind::LinuxAppImage
    );
    assert_eq!(
        detect_linux_kind(
            Some(Path::new("/app/bin/mark-shot")),
            Some(&ubuntu),
            false,
            true
        ),
        InstallKind::LinuxFlatpak
    );
    assert_eq!(
        detect_linux_kind(
            Some(Path::new("/nix/store/abc-mark-shot/bin/mark-shot")),
            Some(&ubuntu),
            false,
            false
        ),
        InstallKind::LinuxNix
    );
}

/// 【版本更新测试】【资产匹配】无参数，验证 Windows 与多 Linux 发行版精确匹配各自 Release 产物且跳过外部托管
#[test]
fn selects_exact_release_asset_for_each_platform() {
    let release = Release {
        tag: "v0.2.7".into(),
        version: Version::parse("0.2.7").unwrap(),
        html_url: "https://github.com/jswysnemc/mark-shot/releases/tag/v0.2.7".into(),
        notes: "## Highlights\n- Feature A\n- Feature B".into(),
        assets: [
            "mark-shot-0.2.7-1.fc43.x86_64.rpm",
            "mark-shot-0.2.7_fedora_x86_64.src.rpm",
            "mark-shot_0.2.7-1_amd64.deb",
            "mark-shot_0.2.7-1_amd64.ubuntu24.04.deb",
            "mark-shot_0.2.7-1_amd64.ubuntu26.04.deb",
            "mark-shot_0.2.7-1_arm64.debian13.deb",
            "mark-shot-native-0.2.7-linux-x86_64.AppImage",
            "mark-shot-native-0.2.7-linux-aarch64.tar.gz",
            "mark-shot-native-0.2.7-windows-x86_64-msvc-setup.exe",
            "mark-shot-native-0.2.7-windows-x86_64-msvc.zip",
        ]
        .into_iter()
        .map(|name| Asset {
            name: name.into(),
            download_url: format!("https://example.invalid/{name}"),
            size: 1024,
            sha256: None,
        })
        .collect(),
    };
    let env = |os: &str, arch: &str, kind: InstallKind, distro: Option<Distro>| Environment {
        os: os.into(),
        arch: arch.into(),
        kind,
        distro,
        exe_path: None,
    };

    let mac = env("macos", "aarch64", InstallKind::MacOS, None);
    assert!(select_asset(&release, &mac).is_none());
    assert!(!mac.kind.supports_unattended_update());
    let reason = super::apply::apply(&release, &mac, false).unwrap_err();
    assert!(reason.contains("macOS") && reason.contains("aarch64"));

    assert_eq!(
        select_asset(
            &release,
            &env("windows", "x86_64", InstallKind::WindowsInstaller, None)
        )
        .unwrap()
        .name,
        "mark-shot-native-0.2.7-windows-x86_64-msvc-setup.exe"
    );
    assert_eq!(
        select_asset(
            &release,
            &env("windows", "x86_64", InstallKind::WindowsPortable, None)
        )
        .unwrap()
        .name,
        "mark-shot-native-0.2.7-windows-x86_64-msvc.zip"
    );
    assert_eq!(
        select_asset(
            &release,
            &env(
                "linux",
                "x86_64",
                InstallKind::LinuxDeb,
                Some(Distro::parse("ID=ubuntu\nVERSION_ID=\"26.04\"\n"))
            )
        )
        .unwrap()
        .name,
        "mark-shot_0.2.7-1_amd64.ubuntu26.04.deb"
    );
    assert_eq!(
        select_asset(
            &release,
            &env(
                "linux",
                "x86_64",
                InstallKind::LinuxDeb,
                Some(Distro::parse(
                    "ID=linuxmint\nID_LIKE=ubuntu\nVERSION_ID=22\n"
                ))
            )
        )
        .unwrap()
        .name,
        "mark-shot_0.2.7-1_amd64.deb"
    );
    assert_eq!(
        select_asset(
            &release,
            &env("linux", "x86_64", InstallKind::LinuxRpm, None)
        )
        .unwrap()
        .name,
        "mark-shot-0.2.7-1.fc43.x86_64.rpm"
    );
    assert_eq!(
        select_asset(
            &release,
            &env("linux", "aarch64", InstallKind::LinuxPortable, None)
        )
        .unwrap()
        .name,
        "mark-shot-native-0.2.7-linux-aarch64.tar.gz"
    );
    assert!(
        select_asset(
            &release,
            &env("linux", "x86_64", InstallKind::LinuxAur, None)
        )
        .is_none()
    );
    assert!(
        select_asset(
            &release,
            &env("linux", "x86_64", InstallKind::LinuxFlatpak, None)
        )
        .is_none()
    );
}

/// 【版本更新测试】【下载与校验】无参数，通过本地 HTTP 桩验证 SHA-256 校验通过与篡改拒绝
#[test]
fn download_verifies_sha256_and_rejects_mismatch() {
    let payload = b"mark-shot-release-binary-payload".to_vec();
    let expected = hex_lower(&hmac_sha256::Hash::hash(&payload));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/setup.exe", listener.local_addr().unwrap());
    let server_payload = payload.clone();
    let server = std::thread::spawn(move || {
        for _ in 0..2 {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                server_payload.len()
            );
            stream.write_all(header.as_bytes()).unwrap();
            stream.write_all(&server_payload).unwrap();
        }
    });

    let dir = tempfile::tempdir().unwrap();
    let valid_asset = Asset {
        name: "mark-shot-setup.exe".into(),
        download_url: url.clone(),
        size: payload.len() as u64,
        sha256: Some(expected.clone()),
    };
    let saved = download_verified(&valid_asset, dir.path()).unwrap();
    assert_eq!(sha256_file(&saved).unwrap(), expected);

    let bad_asset = Asset {
        name: "bad-setup.exe".into(),
        download_url: url,
        size: payload.len() as u64,
        sha256: Some("0".repeat(64)),
    };
    assert!(download_verified(&bad_asset, dir.path()).is_err());
    assert!(!dir.path().join("bad-setup.exe").exists());
    server.join().unwrap();
}

/// 【版本更新测试】【压缩包安全解压与脚本】无参数，验证 ZIP 安全解压与 Windows 升级脚本单引号转义
#[test]
fn zip_extraction_and_windows_scripts_are_safe() {
    let dir = tempfile::tempdir().unwrap();
    let zip_path = dir.path().join("portable.zip");
    {
        let file = std::fs::File::create(&zip_path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        writer
            .start_file(
                "mark-shot-portable/mark-shot.exe",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        writer.write_all(b"MZ-test").unwrap();
        writer.finish().unwrap();
    }
    let extracted = extract_zip_safely(&zip_path, &dir.path().join("out")).unwrap();
    assert!(extracted.join("mark-shot.exe").is_file());

    let installer_ps1 = windows_installer_script(
        Path::new(r"C:\Temp\setup.exe"),
        Path::new(r"C:\Users\O'Brien\AppData\Local\Programs\Mark Shot\mark-shot.exe"),
        Path::new(r"C:\Temp\stage"),
    );
    assert!(installer_ps1.contains("O''Brien"));
    assert!(installer_ps1.contains("/SILENT"));

    let portable_ps1 = windows_portable_script(
        Path::new(r"C:\Temp\stage\extracted"),
        Path::new(r"C:\Tools\Mark Shot"),
        Path::new(r"C:\Temp\stage"),
        4242,
    );
    assert!(portable_ps1.contains("4242"));
    assert!(portable_ps1.contains("--background"));
}

/// 【版本更新测试】【接口解析与状态】无参数，验证 Release JSON 解析、预发布拒绝、日志摘要与周期节流
#[test]
fn parses_release_json_and_tracks_check_schedule() {
    let raw = r###"{
        "tag_name": "v0.2.7",
        "html_url": "https://github.com/jswysnemc/mark-shot/releases/tag/v0.2.7",
        "body": "## Changes\n\n- Added auto updater\n- Fixed bug",
        "draft": false,
        "prerelease": false,
        "assets": [{
            "name": "mark-shot-native-0.2.7-windows-x86_64-msvc-setup.exe",
            "browser_download_url": "https://example.invalid/setup.exe",
            "size": 12345,
            "digest": "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        }]
    }"###;
    let release = parse_release(raw).unwrap();
    assert_eq!(release.version.to_string(), "0.2.7");
    assert_eq!(release.assets[0].sha256.as_deref().unwrap().len(), 64);
    assert!(summarize_notes(&release.notes, 2, 100).contains("Added auto updater"));

    let pre = r#"{"tag_name":"v0.2.7-rc.1","prerelease":true,"assets":[]}"#;
    assert!(parse_release(pre).is_err());

    let dir = tempfile::tempdir().unwrap();
    let state_path = dir.path().join("update-state.json");
    let state = UpdateState {
        last_checked_unix: 1000,
        last_notified_version: "0.2.7".into(),
        cached_latest_version: "0.2.7".into(),
        cached_release_url: release.html_url,
        cached_notes: "notes".into(),
    };
    state.save_to(&state_path);
    let loaded = UpdateState::load_from(&state_path);
    assert_eq!(loaded, state);
    assert!(!loaded.is_due(1000 + 3600, 24 * 3600));
    assert!(loaded.is_due(1000 + 24 * 3600, 24 * 3600));
}
