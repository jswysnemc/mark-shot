use crate::types::Output;

/// 【Wayland】【显示器名称】取得合成器提供的显示器名称；缺失时使用稳定序号
pub fn name(output: &Output, index: usize) -> String {
    output
        .info
        .name
        .clone()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| format!("output-{}", index + 1))
}

/// 【Wayland】【显示器选择】根据名称、全桌面选项或活动序号返回捕获索引；未知名称返回错误
pub fn indices(
    names: &[String],
    requested: &[String],
    all: bool,
    active: Option<usize>,
) -> Result<Vec<usize>, String> {
    if names.is_empty() {
        return Err("the compositor reported no displays".into());
    }
    if !requested.is_empty() {
        return requested
            .iter()
            .map(|name| {
                names
                    .iter()
                    .position(|candidate| candidate == name)
                    .ok_or_else(|| {
                        format!("unknown display {name:?}; available: {}", names.join(", "))
                    })
            })
            .collect();
    }
    if all {
        return Ok((0..names.len()).collect());
    }
    Ok(vec![
        active.filter(|index| *index < names.len()).unwrap_or(0),
    ])
}

/// 【显示器匹配】【逻辑矩形】按 output 提取有效的全局逻辑原点与宽高，尺寸非正时返回空值
pub fn logical_rect(output: &Output) -> Option<((i32, i32), (i32, i32))> {
    let origin = output.info.logical_position.unwrap_or(output.info.location);
    let (width, height) = output.logical_size()?;
    (width > 0 && height > 0).then_some((origin, (width, height)))
}

/// 【显示器匹配】【点位命中】按全局逻辑坐标 point 在 outputs 中查找所在显示器索引，先查半开区间再回退闭合边缘
pub fn containing_point(outputs: &[Output], point: (i32, i32)) -> Option<usize> {
    // 1. 【显示器匹配】【精确半开区间】优先按 [left, right) x [top, bottom) 匹配，保证相邻显示器边界零重叠
    if let Some(index) = outputs
        .iter()
        .position(|output| logical_rect(output).is_some_and(|(o, s)| contains(o, s, point, false)))
    {
        return Some(index);
    }
    // 2. 【显示器匹配】【边缘回退】精确半开区间未命中时允许最外侧闭合边界，兼容分数缩放下边缘取整
    outputs
        .iter()
        .position(|output| logical_rect(output).is_some_and(|(o, s)| contains(o, s, point, true)))
}

/// 【显示器匹配】【矩形归属】按 origin 与 size 在 outputs 中以最大相交面积及最近中心选择目标显示器，兼容负坐标越界
pub fn for_geometry(outputs: &[Output], origin: (i32, i32), size: (u32, u32)) -> Option<usize> {
    use crate::features::pinned_image::placement::{self, Geometry};
    let candidates: Vec<(usize, Geometry)> = outputs
        .iter()
        .enumerate()
        .filter_map(|(index, output)| {
            let (pos, (width, height)) = logical_rect(output)?;
            Some((index, Geometry::new(pos, (width as u32, height as u32))))
        })
        .collect();
    let screens: Vec<Geometry> = candidates.iter().map(|(_, rect)| *rect).collect();
    let chosen = placement::best_output(
        Geometry::new(origin, (size.0.max(1), size.1.max(1))),
        &screens,
    )?;
    Some(candidates[chosen].0)
}

/// 【显示器匹配】【区间包含】判断 point 是否落在 origin 与 size 构成的输出矩形内，inclusive_edge 控制闭合边缘
fn contains(origin: (i32, i32), size: (i32, i32), point: (i32, i32), inclusive_edge: bool) -> bool {
    let left = i64::from(origin.0);
    let top = i64::from(origin.1);
    let right = left + i64::from(size.0);
    let bottom = top + i64::from(size.1);
    let px = i64::from(point.0);
    let py = i64::from(point.1);
    if inclusive_edge {
        px >= left && px <= right && py >= top && py <= bottom
    } else {
        px >= left && px < right && py >= top && py < bottom
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【显示器匹配测试】【构造输出】按 name、position 与 size 生成 Linux 测试显示器，无缩放变形
    #[cfg(target_os = "linux")]
    fn output(name: &str, position: (i32, i32), size: (i32, i32)) -> Output {
        use crate::types::linux_output::Info;
        use wayland_client::protocol::wl_output::{Subpixel, Transform};
        Output {
            wl_output: None,
            info: Info {
                id: 1,
                name: Some(name.into()),
                description: None,
                location: position,
                logical_position: Some(position),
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

    /// 【显示器匹配测试】【构造输出】按 name、position 与 size 生成 Windows 测试显示器，无缩放变形
    #[cfg(target_os = "windows")]
    fn output(name: &str, position: (i32, i32), size: (i32, i32)) -> Output {
        use crate::backend::windows::native::{Bounds, Monitor};
        Output::new(Monitor {
            handle: 1,
            name: name.into(),
            bounds: Bounds {
                left: position.0,
                top: position.1,
                width: size.0.max(0) as u32,
                height: size.1.max(0) as u32,
            },
            dpi: 96,
            primary: false,
        })
    }

    #[cfg(target_os = "macos")]
    fn output(name: &str, position: (i32, i32), size: (i32, i32)) -> Output {
        Output::new(1, name.into(), position, size, 2.0)
    }

    /// 【显示器匹配测试】【越界归属】验证部分拖出左边缘的负坐标贴图仍匹配相交面积最大的显示器
    #[test]
    fn for_geometry_matches_partially_off_edge_and_straddling_rects() {
        let outputs = vec![
            output("DP-1", (0, 0), (1280, 800)),
            output("DP-2", (1280, 0), (1920, 1080)),
        ];
        assert_eq!(for_geometry(&outputs, (-40, 140), (240, 160)), Some(0));
        assert_eq!(for_geometry(&outputs, (1240, 140), (240, 160)), Some(1));
        assert_eq!(for_geometry(&outputs, (1100, 140), (240, 160)), Some(0));
    }

    /// 【显示器匹配测试】【点位边界】验证半开区间优先与闭合边缘回退行为
    #[test]
    fn containing_point_prefers_half_open_then_falls_back_to_edge() {
        let outputs = vec![
            output("DP-1", (0, 0), (1280, 800)),
            output("DP-2", (1280, 0), (1920, 1080)),
        ];
        assert_eq!(containing_point(&outputs, (1280, 400)), Some(1));
        assert_eq!(containing_point(&outputs, (3200, 1080)), Some(1));
        assert_eq!(containing_point(&outputs, (-1, 400)), None);
    }
}
