//! 【GNOME多屏】【指针定位】无 layer-shell 协议时通过 GNOME 扩展查询全局指针所在的逻辑显示器

use crate::types::Output;
use std::time::Duration;

const BUS_TIMEOUT: Duration = Duration::from_millis(150);
const THREAD_TIMEOUT: Duration = Duration::from_millis(200);
const TARGETS: &[(&str, &str, &str)] = &[
    (
        "org.gnome.Shell",
        "/org/gnome/Shell/Extensions/MarkShotPin",
        "org.gnome.Shell.Extensions.MarkShotPin",
    ),
    (
        "org.gnome.Shell.Extensions.MarkShotPin",
        "/org/gnome/Shell/Extensions/MarkShotPin",
        "org.gnome.Shell.Extensions.MarkShotPin",
    ),
    (
        "org.gnome.Shell",
        "/org/gnome/Shell/Extensions/MarkShotScrollHelper",
        "org.gnome.Shell.Extensions.MarkShotScrollHelper",
    ),
    (
        "org.gnome.Shell.Extensions.MarkShotScrollHelper",
        "/org/gnome/Shell/Extensions/MarkShotScrollHelper",
        "org.gnome.Shell.Extensions.MarkShotScrollHelper",
    ),
];

/// 【GNOME多屏】【桌面识别】按 desktop 的冒号分隔项判断是否运行在 GNOME 会话，返回识别结果
pub(super) fn is_gnome(desktop: &str) -> bool {
    desktop
        .split(':')
        .any(|part| part.eq_ignore_ascii_case("GNOME"))
}

/// 【GNOME多屏】【矩形包含】按 origin、size 与 inclusiveEdge 判断点 pointer 是否落在输出矩形内，返回是否命中
fn contains(
    origin: (i32, i32),
    size: (i32, i32),
    pointer: (i32, i32),
    inclusive_edge: bool,
) -> bool {
    let (width, height) = size;
    if width <= 0 || height <= 0 {
        return false;
    }
    let left = i64::from(origin.0);
    let top = i64::from(origin.1);
    let right = left + i64::from(width);
    let bottom = top + i64::from(height);
    let px = i64::from(pointer.0);
    let py = i64::from(pointer.1);
    if inclusive_edge {
        px >= left && px <= right && py >= top && py <= bottom
    } else {
        px >= left && px < right && py >= top && py < bottom
    }
}

/// 【GNOME多屏】【输出匹配】按全局逻辑坐标 pointer 在 outputs 中查找包含该坐标的输出索引，未命中返回空
pub(super) fn match_output(outputs: &[Output], pointer: (i32, i32)) -> Option<usize> {
    let rect = |output: &Output| {
        let origin = output.info.logical_position.unwrap_or(output.info.location);
        let size = output.logical_size()?;
        Some((origin, size))
    };
    // 1. 【GNOME多屏】【精确半开区间】优先按 [left, right) x [top, bottom) 匹配，保证相邻显示器边界零重叠
    if let Some(index) = outputs
        .iter()
        .position(|output| rect(output).is_some_and(|(o, s)| contains(o, s, pointer, false)))
    {
        return Some(index);
    }
    // 2. 【GNOME多屏】【边缘回退】精确半开区间未命中时允许最外侧闭合边界，兼容分数缩放下边缘取整
    outputs
        .iter()
        .position(|output| rect(output).is_some_and(|(o, s)| contains(o, s, pointer, true)))
}

/// 【GNOME多屏】【总线查询】在已建立的会话总线 connection 上依次探测扩展指针接口，返回全局逻辑坐标或空
async fn query_connection(connection: &zbus::Connection) -> Option<(i32, i32)> {
    for &(destination, path, interface) in TARGETS {
        let Ok(reply) = connection
            .call_method(
                Some(destination),
                path,
                Some(interface),
                "PointerPosition",
                &(),
            )
            .await
        else {
            continue;
        };
        if let Ok(point) = reply.body().deserialize::<(i32, i32)>() {
            return Some(point);
        }
    }
    None
}

/// 【GNOME多屏】【总线索取】在独立当前线程运行时中限时查询扩展指针位置，避免阻塞调用线程或触发 Tokio 嵌套异常
fn query_pointer() -> Option<(i32, i32)> {
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    let spawned = std::thread::Builder::new()
        .name("gnome-pointer".into())
        .spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            let result = runtime.block_on(async {
                let Ok(Ok(connection)) =
                    tokio::time::timeout(BUS_TIMEOUT, zbus::Connection::session()).await
                else {
                    return None;
                };
                tokio::time::timeout(BUS_TIMEOUT, query_connection(&connection))
                    .await
                    .ok()
                    .flatten()
            });
            let _ = sender.send(result);
        });
    if let Err(error) = spawned {
        log::info!("【GNOME多屏】【线程启动】无法创建指针查询线程: {error}");
        return None;
    }
    match receiver.recv_timeout(THREAD_TIMEOUT) {
        Ok(point) => point,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            log::info!("【GNOME多屏】【总线索取】查询扩展指针位置超时，回退默认输出");
            None
        }
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => None,
    }
}

/// 【GNOME多屏】【活动输出】按 outputs 在无 layer-shell 的 GNOME 多屏下通过扩展定位光标所在输出索引，单屏或不可用时返回空
pub(super) fn active_output(outputs: &[Output]) -> Option<usize> {
    if outputs.len() <= 1 {
        return None;
    }
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if !is_gnome(&desktop) {
        return None;
    }
    let pointer = query_pointer()?;
    let matched = match_output(outputs, pointer);
    if let Some(index) = matched {
        log::info!(
            "【GNOME多屏】【活动输出】按扩展指针位置 ({}, {}) 选定输出索引 {index}",
            pointer.0,
            pointer.1
        );
    }
    matched
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::linux_output::Info;
    use std::{io::BufRead, process::Command};
    use wayland_client::protocol::wl_output::{Subpixel, Transform};

    struct Bus(std::process::Child);

    impl Drop for Bus {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    struct MockPinExtension {
        point: (i32, i32),
    }

    #[zbus::interface(name = "org.gnome.Shell.Extensions.MarkShotPin")]
    impl MockPinExtension {
        fn pointer_position(&self) -> (i32, i32) {
            self.point
        }
    }

    /// 【GNOME多屏测试】【构造输出】按 id、逻辑起点与逻辑尺寸生成测试输出，返回 Output
    fn fake_output(id: u32, origin: (i32, i32), size: (i32, i32)) -> Output {
        Output {
            wl_output: None,
            info: Info {
                id,
                name: Some(format!("DP-{id}")),
                description: None,
                location: origin,
                logical_position: Some(origin),
                logical_size: Some(size),
                physical_size: (0, 0),
                make: String::new(),
                model: String::new(),
                scale_factor: 1,
                subpixel: Subpixel::Unknown,
                transform: Transform::Normal,
                modes: Vec::new(),
            },
        }
    }

    #[test]
    fn gnome_desktop_detection_matches_session_tokens() {
        assert!(is_gnome("GNOME"));
        assert!(is_gnome("ubuntu:GNOME"));
        assert!(is_gnome("GNOME-Classic:GNOME"));
        assert!(is_gnome("gnome:wayland"));
        assert!(!is_gnome("KDE"));
        assert!(!is_gnome("niri"));
        assert!(!is_gnome("GNOMEISH"));
    }

    #[test]
    fn match_output_handles_negative_origins_fractional_sizes_and_boundaries() {
        let outputs = vec![
            fake_output(1, (-1920, 0), (1920, 1080)),
            fake_output(2, (0, 0), (1707, 960)),
            fake_output(3, (0, 960), (2560, 1440)),
        ];
        assert_eq!(match_output(&outputs, (-1, 500)), Some(0));
        assert_eq!(match_output(&outputs, (0, 0)), Some(1));
        assert_eq!(match_output(&outputs, (1706, 959)), Some(1));
        assert_eq!(match_output(&outputs, (0, 960)), Some(2));
        assert_eq!(match_output(&outputs, (2560, 2400)), Some(2));
        assert_eq!(match_output(&outputs, (5000, 5000)), None);
    }

    #[test]
    fn dbus_query_reads_pointer_position_and_matches_output() {
        let mut bus = Bus(Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address=1"])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap());
        let mut address = String::new();
        std::io::BufReader::new(bus.0.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        let address = address.trim().to_owned();

        let outputs = vec![
            fake_output(1, (0, 0), (1920, 1080)),
            fake_output(2, (1920, 0), (2560, 1440)),
        ];

        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let server = zbus::connection::Builder::address(address.as_str())
                .unwrap()
                .name("org.gnome.Shell")
                .unwrap()
                .serve_at(
                    "/org/gnome/Shell/Extensions/MarkShotPin",
                    MockPinExtension { point: (2300, 420) },
                )
                .unwrap()
                .build()
                .await
                .unwrap();
            let client = zbus::connection::Builder::address(address.as_str())
                .unwrap()
                .build()
                .await
                .unwrap();

            let point = query_connection(&client).await;
            assert_eq!(point, Some((2300, 420)));
            assert_eq!(match_output(&outputs, point.unwrap()), Some(1));
            drop(server);
        });
    }
}
