use shot_image::Image;
use shot_stitch::{Axis, Config, Edge, Status, Stitcher};

const WIDTH: i32 = 640;
const HEIGHT: i32 = 520;

fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut v = (x as u32).wrapping_mul(0x91e1_0da5)
        ^ (y as u32).wrapping_mul(0x7f4a_7c15)
        ^ seed.wrapping_mul(0x64c7_8cef);
    v ^= v >> 16;
    v = v.wrapping_mul(0x21f0_aaad);
    v ^ (v >> 15)
}

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    0xff00_0000 | (r as u32) << 16 | (g as u32) << 8 | b as u32
}

/// 【长图拼接】【透明混合】按不透明度 alpha 将前景 fg 合成到背景 bg 上，返回 ARGB 像素
fn blend(fg: u32, bg: u32, alpha: f32) -> u32 {
    let mix = |shift: u32| -> u8 {
        let f = ((fg >> shift) & 255) as f32;
        let b = ((bg >> shift) & 255) as f32;
        (f * alpha + b * (1.0 - alpha)).round().clamp(0.0, 255.0) as u8
    };
    rgb(mix(16), mix(8), mix(0))
}

/// 【长图拼接】【照片壁纸】生成带色彩渐变与局部细节的桌面风景壁纸像素
fn photo_wallpaper(x: i32, y: i32) -> u32 {
    let fx = x as f32 / WIDTH as f32;
    let fy = y as f32 / HEIGHT as f32;
    let sun_dx = fx - 0.72;
    let sun_dy = fy - 0.28;
    let glow = (-(sun_dx * sun_dx + sun_dy * sun_dy) * 7.5).exp();
    let wave = ((fx * 9.0 + fy * 3.5).sin() * 0.5 + 0.5) * 42.0;
    let detail = (hash(x / 3, y / 3, 7) % 14) as f32;
    let r = (30.0 + fy * 110.0 + glow * 135.0 + detail * 0.6).clamp(0.0, 255.0) as u8;
    let g = (42.0 + (1.0 - fy) * 85.0 + glow * 95.0 + wave * 0.5 + detail * 0.5).clamp(0.0, 255.0)
        as u8;
    let b = (75.0 + (1.0 - fy) * 125.0 + wave + detail * 0.7).clamp(0.0, 255.0) as u8;
    rgb(r, g, b)
}

/// 【长图拼接】【磨砂壁纸】生成模拟合成器高斯模糊后的超平滑色彩云团壁纸像素
fn blurred_wallpaper(x: i32, y: i32) -> u32 {
    let fx = x as f32 / WIDTH as f32;
    let fy = y as f32 / HEIGHT as f32;
    let a = ((fx * 2.4 + 0.3).sin() * (fy * 2.1 + 0.5).cos() + 1.0) * 0.5;
    let b_wave = ((fx * 1.7 - fy * 2.6 + 1.1).sin() + 1.0) * 0.5;
    let r = (28.0 + a * 165.0 + b_wave * 35.0).clamp(0.0, 255.0) as u8;
    let g = (38.0 + (1.0 - a) * 110.0 + b_wave * 75.0).clamp(0.0, 255.0) as u8;
    let b = (55.0 + (1.0 - b_wave) * 155.0 + a * 30.0).clamp(0.0, 255.0) as u8;
    rgb(r, g, b)
}

/// 【长图拼接】【纵向渐变壁纸】生成纯一维纵向渐变桌面壁纸像素
fn vertical_gradient_wallpaper(y: i32) -> u32 {
    let fy = y as f32 / (HEIGHT - 1) as f32;
    let r = (24.0 + fy * 175.0).round() as u8;
    let g = (38.0 + fy * 78.0).round() as u8;
    let b = (115.0 + (1.0 - fy) * 95.0).round() as u8;
    rgb(r, g, b)
}

/// 【长图拼接】【底层静止窗口】生成模拟透明窗口后方静止的代码编辑器画面像素
fn stationary_editor_behind(x: i32, y: i32) -> u32 {
    if x < 140 {
        // 1. 左侧文件树固定面板及静止文字行
        let row = y % 24;
        if (6..16).contains(&row) && (18..116).contains(&x) && hash(x / 3, y / 24, 31) % 5 < 2 {
            return rgb(165, 178, 198);
        }
        return rgb(34, 39, 52);
    }
    if x == 140 {
        return rgb(76, 86, 108);
    }
    if y < 38 {
        return rgb(42, 48, 64);
    }
    // 2. 右侧静止代码区域与浅色高亮块
    let row = y % 22;
    if (160..540).contains(&x)
        && (4..15).contains(&row)
        && hash(x / 2 + row * 17, y / 22, 41) % 7 < 3
    {
        return rgb(210, 196, 152);
    }
    if (180..360).contains(&y) && (200..520).contains(&x) {
        return rgb(56, 68, 92);
    }
    rgb(28, 32, 44)
}

/// 【长图拼接】【终端文本渲染】在文档坐标 (x, doc_y) 生成终端文字像素及抗锯齿覆盖率 (color, coverage)
fn terminal_glyph(x: i32, doc_y: i32, seed: u32, repeated: bool) -> (u32, f32) {
    let line_height = 24;
    let line = if repeated {
        (doc_y / line_height) % 2
    } else {
        doc_y / line_height
    };
    let in_line = doc_y.rem_euclid(line_height);
    if !(4..18).contains(&in_line) {
        return (0, 0.0);
    }
    let indent = 24 + (hash(line, 1, seed) % 4) as i32 * 18;
    let length = 180 + (hash(line, 2, seed) % 360) as i32;
    if x < indent || x >= (indent + length).min(WIDTH - 24) {
        return (0, 0.0);
    }
    let cell_x = (x - indent) / 8;
    let sub_x = (x - indent) % 8;
    if hash(cell_x, line, seed) % 9 == 0 {
        return (0, 0.0);
    }
    let stroke = hash(cell_x * 13 + sub_x / 2, line * 19 + in_line / 2, seed) % 10;
    let cov = match stroke {
        0..=2 => 1.0,
        3..=4 => 0.48,
        5 => 0.25,
        _ => 0.0,
    };
    let palette = match (cell_x / 5 + line) % 4 {
        0 => rgb(225, 232, 242),
        1 => rgb(135, 206, 250),
        2 => rgb(166, 227, 161),
        _ => rgb(249, 226, 175),
    };
    (palette, cov)
}

/// 【长图拼接】【整窗半透明帧】按整窗不透明度 alpha 将滚动终端合成到背景壁纸 bg 上
fn render_window_alpha_terminal(
    top: i32,
    alpha: f32,
    seed: u32,
    repeated: bool,
    bg: impl Fn(i32, i32) -> u32,
) -> Image {
    let canvas = rgb(24, 28, 36);
    let mut pixels = Vec::with_capacity((WIDTH * HEIGHT) as usize);
    for y in 0..HEIGHT {
        let doc_y = top + y;
        for x in 0..WIDTH {
            let (glyph_color, cov) = terminal_glyph(x, doc_y, seed, repeated);
            let window_px = if cov > 0.0 {
                blend(glyph_color, canvas, cov)
            } else {
                canvas
            };
            pixels.push(blend(window_px, bg(x, y), alpha));
        }
    }
    Image::from_pixels(WIDTH, HEIGHT, pixels).unwrap()
}

/// 【长图拼接】【背景半透明终端帧】仅终端底色半透明、前景抗锯齿文字直接混合到半透明底色上
fn render_bg_alpha_terminal(
    top: i32,
    bg_alpha: f32,
    seed: u32,
    bg: impl Fn(i32, i32) -> u32,
) -> Image {
    let canvas = rgb(20, 24, 34);
    let mut pixels = Vec::with_capacity((WIDTH * HEIGHT) as usize);
    for y in 0..HEIGHT {
        let doc_y = top + y;
        for x in 0..WIDTH {
            let base = blend(canvas, bg(x, y), bg_alpha);
            let (glyph_color, cov) = terminal_glyph(x, doc_y, seed, false);
            let px = if cov > 0.0 {
                blend(glyph_color, base, cov)
            } else {
                base
            };
            pixels.push(px);
        }
    }
    Image::from_pixels(WIDTH, HEIGHT, pixels).unwrap()
}

/// 【长图拼接】【毛玻璃卡片帧】渲染半透明卡片列表滚动在彩色壁纸上的合成画面
fn render_translucent_cards(
    top: i32,
    card_alpha: f32,
    gap_alpha: f32,
    seed: u32,
    bg: impl Fn(i32, i32) -> u32,
) -> Image {
    let mut pixels = Vec::with_capacity((WIDTH * HEIGHT) as usize);
    for y in 0..HEIGHT {
        let doc_y = top + y;
        let card_idx = doc_y / 128;
        let in_card = doc_y.rem_euclid(128);
        for x in 0..WIDTH {
            let wallpaper = bg(x, y);
            let in_box = (36..WIDTH - 36).contains(&x) && (12..114).contains(&in_card);
            if !in_box {
                pixels.push(blend(rgb(18, 22, 30), wallpaper, gap_alpha));
                continue;
            }
            let tint = match card_idx.rem_euclid(3) {
                0 => rgb(36, 42, 58),
                1 => rgb(44, 38, 56),
                _ => rgb(32, 48, 54),
            };
            let mut fg = tint;
            let (glyph, cov) = terminal_glyph(x, doc_y, seed, false);
            if cov > 0.0 && (56..WIDTH - 56).contains(&x) && (22..100).contains(&in_card) {
                fg = blend(glyph, tint, cov);
            }
            pixels.push(blend(fg, wallpaper, card_alpha));
        }
    }
    Image::from_pixels(WIDTH, HEIGHT, pixels).unwrap()
}

fn assert_sequence(name: &str, frames: Vec<(i32, Image)>) {
    let mut stitcher = Stitcher::new(Config::default()).unwrap();
    let mut expected_height = HEIGHT;
    for (index, (top, frame)) in frames.into_iter().enumerate() {
        let res = stitcher.push(frame).unwrap();
        if index == 0 {
            assert_eq!(res.status, Status::FirstFrame, "{name}: first frame");
            continue;
        }
        let target_height = (top + HEIGHT).max(expected_height);
        let expected_added = target_height - expected_height;
        assert_eq!(
            (res.status, res.position, res.added),
            (Status::Appended, top, expected_added),
            "{name}: step {index} at top={top} (got {res:?})"
        );
        expected_height = target_height;
    }
    assert_eq!(
        stitcher.dimensions(),
        (WIDTH, expected_height),
        "{name}: final dimensions"
    );
}

#[test]
fn translucent_window_alpha_over_photo_wallpaper() {
    let tops = [0, 48, 112, 205, 310];
    let frames = tops
        .into_iter()
        .map(|top| {
            (
                top,
                render_window_alpha_terminal(top, 0.72, 11, false, photo_wallpaper),
            )
        })
        .collect();
    assert_sequence("window_alpha_0.72_photo", frames);
}

#[test]
fn translucent_bg_alpha_terminal_over_photo_wallpaper() {
    let tops = [0, 52, 128, 224, 340];
    let frames = tops
        .into_iter()
        .map(|top| {
            (
                top,
                render_bg_alpha_terminal(top, 0.75, 19, photo_wallpaper),
            )
        })
        .collect();
    assert_sequence("bg_alpha_0.75_photo", frames);
}

#[test]
fn frosted_glass_blurred_terminal_over_wallpaper() {
    for (label, use_window_alpha, alpha) in [
        ("window_alpha_0.80_blur", true, 0.80),
        ("window_alpha_0.60_blur", true, 0.60),
        ("bg_alpha_0.82_blur", false, 0.82),
        ("bg_alpha_0.58_blur", false, 0.58),
    ] {
        let tops = [0, 56, 176, 366, 560];
        let frames = tops
            .into_iter()
            .map(|top| {
                let frame = if use_window_alpha {
                    render_window_alpha_terminal(top, alpha, 23, false, blurred_wallpaper)
                } else {
                    render_bg_alpha_terminal(top, alpha, 23, blurred_wallpaper)
                };
                (top, frame)
            })
            .collect();
        assert_sequence(label, frames);
    }
}

#[test]
fn translucent_window_over_vertical_gradient_wallpaper() {
    let mut stitcher = Stitcher::new(Config::default()).unwrap();
    let frame_at = |top| {
        render_window_alpha_terminal(top, 0.70, 29, false, |_, y| vertical_gradient_wallpaper(y))
    };
    assert_eq!(
        stitcher.push(frame_at(80)).unwrap().status,
        Status::FirstFrame
    );
    let down = stitcher.push(frame_at(240)).unwrap();
    assert_eq!(
        (down.status, down.edge, down.added, down.position),
        (Status::Appended, Edge::End, 160, 160),
        "vertical gradient scroll down 160px"
    );
    let back = stitcher.push(frame_at(80)).unwrap();
    assert_eq!(
        (back.status, back.position),
        (Status::NoProgress, 0),
        "vertical gradient revisit"
    );
    let up = stitcher.push(frame_at(16)).unwrap();
    assert_eq!(
        (up.status, up.edge, up.added, up.position),
        (Status::Appended, Edge::Start, 64, 0),
        "vertical gradient prepend"
    );
}

#[test]
fn translucent_cards_over_colorful_wallpaper() {
    let tops = [0, 64, 152, 260, 390];
    let frames = tops
        .into_iter()
        .map(|top| {
            (
                top,
                render_translucent_cards(top, 0.62, 0.25, 37, photo_wallpaper),
            )
        })
        .collect();
    assert_sequence("translucent_cards_0.62_photo", frames);
}

#[test]
fn translucent_terminal_over_stationary_window_behind() {
    let tops = [0, 54, 126, 218, 330];
    let frames = tops
        .into_iter()
        .map(|top| {
            (
                top,
                render_window_alpha_terminal(top, 0.75, 43, false, stationary_editor_behind),
            )
        })
        .collect();
    assert_sequence("translucent_over_stationary_editor", frames);
}

#[test]
fn translucent_backdrop_rejects_unrelated_and_repeated_frames() {
    let mut stitcher = Stitcher::new(Config::default()).unwrap();
    let seed = render_window_alpha_terminal(0, 0.72, 11, false, photo_wallpaper);
    stitcher.push(seed.clone()).unwrap();

    // 1. 局部悬停高亮不应触发错误拼接
    let mut hovered = seed.pixels().to_vec();
    for y in 260..280 {
        let start = y * WIDTH as usize;
        for px in &mut hovered[start + 90..start + 210] {
            *px = blend(rgb(180, 210, 245), *px, 0.35);
        }
    }
    let hovered = Image::from_pixels(WIDTH, HEIGHT, hovered).unwrap();
    assert_ne!(
        stitcher.push(hovered).unwrap().status,
        Status::Appended,
        "hover highlight in stationary translucent window must not append"
    );

    // 2. 相同壁纸下无关透明内容必须拒绝
    let unrelated = render_window_alpha_terminal(70, 0.72, 999, false, photo_wallpaper);
    assert_eq!(
        stitcher.push(unrelated).unwrap().status,
        Status::NoMatch,
        "unrelated translucent frame must not append"
    );

    // 3. 周期性重复行在透明背景下必须识别为歧义并拒绝
    let mut repeated = Stitcher::new(Config::default()).unwrap();
    repeated
        .push(render_window_alpha_terminal(
            0,
            0.72,
            11,
            true,
            photo_wallpaper,
        ))
        .unwrap();
    let amb = repeated
        .push(render_window_alpha_terminal(
            36,
            0.72,
            11,
            true,
            photo_wallpaper,
        ))
        .unwrap();
    assert_eq!(
        amb.status,
        Status::NoMatch,
        "repeated translucent lines must be rejected as ambiguous"
    );
}

#[test]
fn low_and_high_opacity_translucent_windows_stitch_large_steps() {
    for (label, alpha) in [
        ("low_alpha_0.45_photo", 0.45),
        ("high_alpha_0.90_photo", 0.90),
    ] {
        let tops = [0, 52, 242, 480, 740];
        let frames = tops
            .into_iter()
            .map(|top| {
                (
                    top,
                    render_window_alpha_terminal(top, alpha, 53, false, photo_wallpaper),
                )
            })
            .collect();
        assert_sequence(label, frames);
    }
}

#[test]
fn light_frosted_glass_preserves_whole_rows() {
    let canvas = rgb(242, 246, 255);
    let ink = rgb(26, 34, 48);
    let render_light = |top: i32| {
        let mut pixels = Vec::with_capacity((WIDTH * HEIGHT) as usize);
        for y in 0..HEIGHT {
            let doc_y = top + y;
            for x in 0..WIDTH {
                let (_, cov) = terminal_glyph(x, doc_y, 61, false);
                let win = if cov > 0.0 {
                    blend(ink, canvas, cov)
                } else {
                    canvas
                };
                pixels.push(blend(win, photo_wallpaper(x, y), 0.72));
            }
        }
        Image::from_pixels(WIDTH, HEIGHT, pixels).unwrap()
    };
    let tops = [0, 60, 175, 320, 485];
    let accepted: Vec<_> = tops
        .into_iter()
        .map(|top| (top, render_light(top)))
        .collect();
    let mut stitcher = Stitcher::new(Config::default()).unwrap();
    for (idx, (top, frame)) in accepted.iter().enumerate() {
        let res = stitcher.push(frame.clone()).unwrap();
        if idx == 0 {
            assert_eq!(res.status, Status::FirstFrame);
        } else {
            assert_eq!(
                (res.status, res.position),
                (Status::Appended, *top),
                "light glass step {idx} at {top}"
            );
        }
    }
    let output = stitcher.full_image().unwrap().unwrap();
    assert_eq!(output.height(), HEIGHT + 485);
    for y in 0..output.height() {
        assert!(
            accepted.iter().any(|(top, frame)| {
                (0..HEIGHT).contains(&(y - top)) && frame.row(y - top) == output.row(y)
            }),
            "row {y} mixed pixels from multiple viewports in light frosted glass"
        );
    }
}

#[test]
fn sparse_translucent_text_fast_jumps_and_small_steps() {
    let render_sparse = |top: i32| {
        let canvas = rgb(22, 26, 34);
        let mut pixels = Vec::with_capacity((WIDTH * HEIGHT) as usize);
        for y in 0..HEIGHT {
            let doc_y = top + y;
            for x in 0..WIDTH {
                let (glyph, cov) = if (160..340).contains(&x) {
                    terminal_glyph(x, doc_y, 71, false)
                } else {
                    (0, 0.0)
                };
                let win = if cov > 0.0 {
                    blend(glyph, canvas, cov)
                } else {
                    canvas
                };
                pixels.push(blend(win, blurred_wallpaper(x, y), 0.72));
            }
        }
        Image::from_pixels(WIDTH, HEIGHT, pixels).unwrap()
    };
    let tops = [0, 24, 52, 330, 620];
    let frames = tops
        .into_iter()
        .map(|top| (top, render_sparse(top)))
        .collect();
    assert_sequence("sparse_blurred_fast_and_small", frames);
}

#[test]
fn translucent_window_over_flat_pane_stationary_window() {
    let flat_panes = |x: i32, y: i32| {
        if y < HEIGHT / 2 {
            if x < WIDTH / 2 {
                rgb(22, 28, 38)
            } else {
                rgb(215, 222, 234)
            }
        } else if x < WIDTH / 2 {
            rgb(198, 206, 220)
        } else {
            rgb(30, 38, 52)
        }
    };
    let tops = [0, 48, 210, 390];
    let frames = tops
        .into_iter()
        .map(|top| {
            (
                top,
                render_window_alpha_terminal(top, 0.72, 83, false, flat_panes),
            )
        })
        .collect();
    assert_sequence("translucent_over_flat_panes", frames);
}

#[test]
fn translucent_horizontal_scroll() {
    let mut stitcher = Stitcher::new(Config::default()).unwrap();
    assert!(stitcher.set_axis(Axis::Horizontal).unwrap());
    let tops = [0, 60, 150, 270];
    for (idx, top) in tops.into_iter().enumerate() {
        let frame = render_window_alpha_terminal(top, 0.70, 97, false, photo_wallpaper)
            .transpose()
            .unwrap();
        let res = stitcher.push(frame).unwrap();
        if idx == 0 {
            assert_eq!(res.status, Status::FirstFrame);
        } else {
            assert_eq!(
                (res.status, res.position),
                (Status::Appended, top),
                "horizontal translucent scroll at {top}"
            );
        }
    }
    assert_eq!(stitcher.dimensions(), (HEIGHT + 270, WIDTH));
}
