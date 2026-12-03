use shot_image::Image;
use shot_stitch::{Axis, Config, Edge, Status, Stitcher};

fn frame(origin: i32, width: i32, height: i32) -> Image {
    let mut pixels = Vec::new();
    for y in origin..origin + height {
        for x in 0..width {
            let hash = (y as u32).wrapping_mul(2_654_435_761).rotate_left(7)
                ^ (x as u32).wrapping_mul(2246822519);
            pixels.push(0xff000000 | (hash & 0x00ffffff));
        }
    }
    Image::from_pixels(width, height, pixels).unwrap()
}

fn config() -> Config {
    Config {
        min_overlap: 32,
        accept_diff: 0.5,
        min_append: 10,
    }
}

#[test]
fn forward_revisit_and_prepend_keep_exact_content() {
    let mut stitch = Stitcher::new(config()).unwrap();
    assert_eq!(
        stitch.push(frame(100, 80, 180)).unwrap().status,
        Status::FirstFrame
    );
    let result = stitch.push(frame(145, 80, 180)).unwrap();
    assert_eq!(
        (result.status, result.added, result.edge),
        (Status::Appended, 45, Edge::End)
    );
    let result = stitch.push(frame(110, 80, 180)).unwrap();
    assert_eq!((result.status, result.position), (Status::NoProgress, 10));
    assert_eq!(
        stitch.push(frame(100, 80, 180)).unwrap().status,
        Status::NoProgress
    );
    let result = stitch.push(frame(60, 80, 180)).unwrap();
    assert_eq!(
        (result.status, result.added, result.edge),
        (Status::Appended, 40, Edge::Start)
    );
    assert_eq!(stitch.full_image().unwrap().unwrap(), frame(60, 80, 265));
    assert_eq!(stitch.stats().frame_count, 3);
}

#[test]
fn pending_motion_accumulates_against_original_anchor() {
    let mut stitch = Stitcher::new(config()).unwrap();
    stitch.push(frame(0, 80, 180)).unwrap();
    for origin in [3, 6, 9] {
        assert_eq!(
            stitch.push(frame(origin, 80, 180)).unwrap().status,
            Status::NoProgress
        );
    }
    let result = stitch.push(frame(12, 80, 180)).unwrap();
    assert_eq!((result.status, result.added), (Status::Appended, 12));
    assert_eq!(stitch.full_image().unwrap().unwrap(), frame(0, 80, 192));
}

#[test]
fn horizontal_stitch_and_axis_lock() {
    let mut stitch = Stitcher::new(config()).unwrap();
    assert!(stitch.set_axis(Axis::Horizontal).unwrap());
    stitch.push(frame(0, 64, 180).transpose().unwrap()).unwrap();
    assert!(!stitch.axis_locked());
    assert_eq!(
        stitch
            .push(frame(40, 64, 180).transpose().unwrap())
            .unwrap()
            .status,
        Status::Appended
    );
    assert!(!stitch.set_axis(Axis::Vertical).unwrap());
    assert_eq!(
        stitch.full_image().unwrap().unwrap(),
        frame(0, 64, 220).transpose().unwrap()
    );
}

#[test]
fn seed_axis_switch_preserves_image_and_cache() {
    let mut stitch = Stitcher::new(config()).unwrap();
    let seed = frame(0, 64, 180);
    stitch.push(seed.clone()).unwrap();
    assert!(stitch.set_axis(Axis::Horizontal).unwrap());
    assert_eq!(stitch.full_image().unwrap(), Some(seed.clone()));
    let revision = stitch.revision();
    assert_eq!(stitch.full_image().unwrap(), Some(seed));
    assert_eq!(revision, stitch.revision());
}

#[test]
fn rejected_frames_do_not_replace_anchor() {
    let mut stitch = Stitcher::new(config()).unwrap();
    stitch.push(frame(0, 80, 180)).unwrap();
    assert_eq!(
        stitch.push(frame(0, 81, 180)).unwrap().status,
        Status::NoMatch
    );
    assert_eq!(
        stitch.push(frame(10000, 80, 180)).unwrap().status,
        Status::NoMatch
    );
    assert_eq!(
        stitch.push(frame(40, 80, 180)).unwrap().status,
        Status::Appended
    );
    assert_eq!(stitch.full_image().unwrap().unwrap(), frame(0, 80, 220));
    let mut blank = Stitcher::new(config()).unwrap();
    let image = Image::from_pixels(80, 180, vec![0xffffffff; 80 * 180]).unwrap();
    blank.push(image.clone()).unwrap();
    assert_eq!(blank.push(image).unwrap().status, Status::NoProgress);
}

#[test]
fn config_and_session_isolation() {
    assert!(
        Stitcher::new(Config {
            min_overlap: i32::MAX,
            ..config()
        })
        .is_err()
    );
    assert!(
        Stitcher::new(Config {
            min_overlap: 0,
            ..config()
        })
        .is_err()
    );
    assert!(
        Stitcher::new(Config {
            accept_diff: f32::NAN,
            ..config()
        })
        .is_err()
    );
    let mut first = Stitcher::new(config()).unwrap();
    let second = Stitcher::new(config()).unwrap();
    first.push(frame(0, 80, 180)).unwrap();
    assert_eq!(second.stats().frame_count, 0);
}

/// A floating fixed element
fn pinned(origin: i32, (x, y, w, h): (i32, i32, i32, i32)) -> Image {
    let page = frame(origin, 80, 180);
    let mut pixels = page.pixels().to_vec();
    for row in y..y + h {
        for col in x..x + w {
            pixels[(row * 80 + col) as usize] = if (row + col) % 3 == 0 {
                0xffffffff
            } else {
                0xff3a6ea5
            };
        }
    }
    Image::from_pixels(80, 180, pixels).unwrap()
}

fn scroll_past(float: (i32, i32, i32, i32)) {
    let mut stitch = Stitcher::new(Config::default()).unwrap();
    let last = 200;
    for origin in (0..=last).step_by(20) {
        stitch.push(pinned(origin, float)).unwrap();
    }
    let result = stitch.full_image().unwrap().unwrap();
    let page = frame(0, 80, last + 180);
    assert_eq!(result.height(), page.height());
    let (_, y, _, h) = float;
    let kept = last + y..last + y + h;
    for row in 0..result.height() {
        if !kept.contains(&row) {
            assert_eq!(result.row(row), page.row(row), "row {row}");
        }
    }
}

/// like "jump to bottom"
fn above_footer(origin: i32) -> Image {
    let page = frame(origin, 80, 400);
    let mut pixels = page.pixels().to_vec();
    for row in 334..400 {
        for col in 0..80 {
            pixels[(row * 80 + col) as usize] = if row >= 360 {
                0xff202020 | ((row * 7 + col * 3) as u32 & 0x3f)
            } else if (30..70).contains(&col) {
                if (row + col) % 3 == 0 {
                    0xffffffff
                } else {
                    0xff3a6ea5
                }
            } else {
                pixels[(row * 80 + col) as usize]
            };
        }
    }
    Image::from_pixels(80, 400, pixels).unwrap()
}

#[test]
fn button_at_the_bottom_stays_only_in_the_last_screen() {
    scroll_past((50, 140, 20, 20));
}

#[test]
fn tab_in_the_middle_of_the_side_stays_only_in_the_last_screen() {
    scroll_past((68, 70, 12, 40));
}

#[test]
fn plaque_right_above_a_sticky_footer_stays_only_in_the_last_screen() {
    let mut stitch = Stitcher::new(Config::default()).unwrap();
    let last = 400;
    for origin in (0..=last).step_by(26) {
        stitch.push(above_footer(origin)).unwrap();
    }
    let result = stitch.full_image().unwrap().unwrap();
    let height = result.height();
    let end = (0..=last).step_by(26).last().unwrap();
    assert_eq!(height, end + 400);
    // with a step of exactly one plaque the rows right above the last one are only ever
    // seen next to it, so a sliver of the previous plaque may stay in the last screen
    let page = frame(0, 80, end + 360);
    for row in 0..height - 66 - 26 {
        assert_eq!(result.row(row), page.row(row), "row {row}");
    }
}

#[test]
fn a_jump_far_from_the_last_step_is_found_to_the_pixel() {
    // noise fits at one offset only, every third offset of a coarse search misses it
    for jump in [200, 201, 202, 203] {
        let mut stitch = Stitcher::new(config()).unwrap();
        stitch.push(frame(0, 80, 400)).unwrap();
        let result = stitch.push(frame(jump, 80, 400)).unwrap();
        assert_eq!(
            (result.status, result.added),
            (Status::Appended, jump),
            "jump {jump}"
        );
        assert_eq!(
            stitch.full_image().unwrap().unwrap(),
            frame(0, 80, 400 + jump)
        );
    }
}

/// `frame` with every column the signatures don't read changed: alike to them, not to the eye.
fn lookalike(origin: i32, width: i32, height: i32) -> Image {
    let read: std::collections::HashSet<i32> = (0..shot_stitch::profile::BAND_COUNT)
        .flat_map(|band| {
            let (start, end) = shot_stitch::profile::band_columns(width, band);
            let count = (end - start + 1).clamp(1, 9);
            let step = if count > 1 {
                (end - start) as f32 / (count - 1) as f32
            } else {
                0.0
            };
            (0..count).map(move |i| (start as f32 + i as f32 * step).round() as i32)
        })
        .collect();
    let page = frame(origin, width, height);
    let mut pixels = page.pixels().to_vec();
    for (i, p) in pixels.iter_mut().enumerate() {
        if !read.contains(&(i as i32 % width)) {
            *p ^= 0x00ffffff;
        }
    }
    Image::from_pixels(width, height, pixels).unwrap()
}

#[test]
fn a_frame_that_only_looks_alike_is_not_taken() {
    let mut stitch = Stitcher::new(config()).unwrap();
    for origin in (0..=900).step_by(100) {
        stitch.push(frame(origin, 1000, 400)).unwrap();
    }
    let before = stitch.full_image().unwrap().unwrap();
    assert_eq!(before, frame(0, 1000, 1300));
    for origin in [800, 790] {
        let result = stitch.push(lookalike(origin, 1000, 400)).unwrap();
        assert_eq!(result.status, Status::NoMatch);
    }
    assert_eq!(stitch.full_image().unwrap().unwrap(), before);
    let result = stitch.push(frame(1000, 1000, 400)).unwrap();
    assert_eq!(result.status, Status::Appended);
    assert_eq!(stitch.full_image().unwrap().unwrap(), frame(0, 1000, 1400));
}

/// 【长图拼接测试】【视图等价】验证 image_view 与 take_image 在浮层端帧还原及双轴下与 full_image 逐像素一致
#[test]
fn image_view_and_take_image_match_full_image_with_floats() {
    for axis in [Axis::Vertical, Axis::Horizontal] {
        let mut stitch = Stitcher::new(Config::default()).unwrap();
        assert!(stitch.set_axis(axis).unwrap());
        for origin in (0..=200).step_by(20) {
            let mut image = pinned(origin, (50, 140, 20, 20));
            if axis == Axis::Horizontal {
                image = image.transpose().unwrap();
            }
            stitch.push(image).unwrap();
        }
        let expected = stitch.full_image().unwrap().unwrap();
        let view = stitch.image_view().unwrap();
        assert_eq!(
            (view.width(), view.height()),
            (expected.width(), expected.height())
        );
        for y in 0..expected.height() {
            for x in 0..expected.width() {
                assert_eq!(
                    view.pixel(x, y),
                    expected.row(y)[x as usize],
                    "{axis:?} ({x}, {y})"
                );
            }
        }
        let owned = stitch.take_image().unwrap();
        assert!(stitch.image_view().is_none());
        assert_eq!(stitch.pixel_storage().allocated_bytes, 0);
        let mut row_idx = 0;
        owned
            .for_each_row(|pixels| {
                assert_eq!(pixels, expected.row(row_idx), "{axis:?} row {row_idx}");
                row_idx += 1;
                Ok::<(), ()>(())
            })
            .unwrap();
        assert_eq!(row_idx, expected.height());
    }
}
