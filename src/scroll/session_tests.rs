use crate::scroll::frame;
use crate::scroll::session::ScrollSession;
use shot_stitch::Axis;
use tiny_skia::Rect;

fn page_frame(origin: i32, width: u32, height: u32) -> crate::types::MonitorFrame {
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
    for y in origin..origin + height as i32 {
        for x in 0..width {
            let hash = (y as u32).wrapping_mul(2_654_435_761).rotate_left(7) ^ x;
            pixels.extend_from_slice(&[
                (hash & 0xff) as u8,
                ((hash >> 8) & 0xff) as u8,
                ((hash >> 16) & 0xff) as u8,
                255,
            ]);
        }
    }
    crate::types::MonitorFrame {
        output: 0,
        pixels,
        pw_width: width,
        pw_height: height,
        pw_stride: width * 4,
        info: crate::types::StreamInfo {
            node_id: 0,
            size: Some((width as i32, height as i32)),
            position: Some((0, 0)),
        },
    }
}

fn region() -> Rect {
    Rect::from_xywh(0.0, 0.0, 40.0, 160.0).unwrap()
}

const CROP: (u32, u32, u32, u32) = (0, 0, 40, 160);

/// 【滚动截图测试】【宽背景正文】无参数和返回值，采集层不能将稀疏文字的移动帧误判为相同画面
#[test]
fn wide_capture_keeps_narrow_text_motion() {
    // 1. 【滚动截图测试】【宽选区】固定宽背景与四十像素正文，经过真实会话重复帧检测
    let mut session =
        ScrollSession::new(Rect::from_xywh(0.0, 0.0, 1280.0, 400.0).unwrap(), 0).unwrap();
    // 2. 【滚动截图测试】【连续消费】逐帧生成原图，位移和最终高度必须与输入一致
    for step in 0..=12 {
        let origin = step * 83;
        let pixels = (origin..origin + 400)
            .flat_map(|y| {
                (0..1280).map(move |x| {
                    let hash = (y as u32).wrapping_mul(2_654_435_761).rotate_left(7)
                        ^ (x as u32).wrapping_mul(2_246_822_519);
                    let value = if (540..580).contains(&x) && y % 28 < 16 {
                        20 + hash % 140
                    } else {
                        250
                    };
                    0xff00_0000 | value << 16 | value << 8 | value
                })
            })
            .collect();
        let image = shot_image::Image::from_pixels(1280, 400, pixels).unwrap();
        let accepted = if step % 2 == 0 {
            let mut capture = page_frame(0, 1280, 400);
            for y in 0..400 {
                for (x, &pixel) in image.row(y).iter().enumerate() {
                    let offset = y as usize * capture.pw_stride as usize + x * 4;
                    capture.pixels[offset..offset + 4].copy_from_slice(&[
                        (pixel >> 16) as u8,
                        (pixel >> 8) as u8,
                        pixel as u8,
                        (pixel >> 24) as u8,
                    ]);
                }
            }
            session.push_capture(capture, (0, 0, 1280, 400)).unwrap()
        } else {
            session.push(image)
        };
        assert!(accepted, "frame={step}, status={}", session.status);
        assert_eq!(session.total_height, origin + 400);
    }
}

#[test]
fn scrolling_frames_stitch_into_one_tall_image() {
    let mut session = ScrollSession::new(region(), 0).unwrap();
    assert!(session.can_toggle_axis());

    let first = frame::crop(&page_frame(0, 40, 160), CROP).unwrap();
    session.push(first);
    assert_eq!(session.length_label(), "160 px");
    assert!(session.can_toggle_axis());

    let second = frame::crop(&page_frame(40, 40, 160), CROP).unwrap();
    session.push(second);
    assert_eq!(session.length_label(), "200 px");
    assert!(!session.can_toggle_axis());
    assert!(!session.toggle_axis());

    let image = session.result().unwrap();
    assert_eq!((image.width(), image.height()), (40, 200));
}

#[test]
fn repeated_identical_frames_do_not_grow_the_image() {
    let mut session = ScrollSession::new(region(), 0).unwrap();
    let same = || frame::crop(&page_frame(0, 40, 160), CROP).unwrap();

    session.push(same());
    session.push(same());
    session.push(same());
    assert_eq!(session.length_label(), "160 px");
}

#[test]
fn horizontal_axis_still_stitches() {
    let mut session = ScrollSession::new(region(), 0).unwrap();
    assert!(session.toggle_axis());
    assert_eq!(session.axis(), Axis::Horizontal);

    let first = frame::crop(&page_frame(0, 40, 160), CROP).unwrap();
    session.push(first);
    let image = session.result().unwrap();
    assert_eq!((image.width(), image.height()), (40, 160));
    assert_eq!(session.length_label(), "40 px");
}

#[test]
fn tiny_region_is_rejected() {
    let small = Rect::from_xywh(0.0, 0.0, 8.0, 8.0).unwrap();
    assert!(ScrollSession::new(small, 0).is_err());
}

#[test]
fn capture_time_counts_toward_the_next_deadline() {
    use std::time::{Duration, Instant};

    let mut session = ScrollSession::new(region(), 0).unwrap();
    let started = Instant::now();
    assert!(session.wants_capture(started));
    session.capture_requested(started);
    assert_eq!(
        session.next_capture(started),
        Some(Duration::from_millis(24))
    );

    // The compositor takes longer than the active interval. Consuming the
    // frame must leave the next capture due, even when the frame was a repeat.
    let received = Instant::now();
    session.capture_requested(received - Duration::from_millis(32));
    let frame = frame::crop(&page_frame(0, 40, 160), CROP).unwrap();
    assert!(session.push(frame.clone()));
    assert!(session.wants_capture(received));

    let received = Instant::now();
    session.capture_requested(received - Duration::from_millis(32));
    assert!(!session.push(frame));
    assert!(session.wants_capture(received));
}

#[test]
fn idle_slows_capture_down_but_never_stops_it() {
    use std::time::{Duration, Instant};

    let mut session = ScrollSession::new(region(), 0).unwrap();
    let first = frame::crop(&page_frame(0, 40, 160), CROP).unwrap();
    session.push(first);

    let idle = Instant::now() + Duration::from_millis(1050);
    assert!(session.should_idle(idle));
    session.capture_requested(idle);
    assert_eq!(session.next_capture(idle), Some(Duration::from_millis(64)));
    assert!(!session.wants_capture(idle + Duration::from_millis(63)));
    assert!(session.wants_capture(idle + Duration::from_millis(64)));

    let second = frame::crop(&page_frame(40, 40, 160), CROP).unwrap();
    session.push(second);
    let resumed = Instant::now();
    session.capture_requested(resumed);
    assert_eq!(
        session.next_capture(resumed),
        Some(Duration::from_millis(24))
    );
    assert!(!session.should_idle(resumed));
}

#[test]
fn repeated_unmatched_frames_keep_the_recovery_hint() {
    let mut session = ScrollSession::new(region(), 0).unwrap();
    session.push(frame::crop(&page_frame(0, 40, 160), CROP).unwrap());

    let unrelated = frame::crop(&page_frame(991, 40, 160), CROP).unwrap();
    for _ in 0..3 {
        session.push(unrelated.clone());
        assert_eq!(session.status, "No overlap; scroll back slowly");
    }
    assert_eq!(session.total_height, 160);
}

/// 【滚动截图测试】【往返捕获】无参数，返回已知内容时也更新黄色范围并请求重绘，但不增加长图尺寸，无返回值
#[test]
fn capture_range_updates_when_returning_without_growth() {
    let mut session = ScrollSession::new(region(), 0).unwrap();
    for origin in [0, 40, 80] {
        assert!(session.push(frame::crop(&page_frame(origin, 40, 160), CROP).unwrap()));
        assert_eq!(session.capture_range, Some((origin, 160)));
    }
    let dimensions = session.stitcher.dimensions();
    assert!(session.push(frame::crop(&page_frame(40, 40, 160), CROP).unwrap()));
    assert_eq!(session.capture_range, Some((40, 160)));
    assert_eq!(session.stitcher.dimensions(), dimensions);
    assert!(!session.push(frame::crop(&page_frame(40, 40, 160), CROP).unwrap()));
    assert_eq!(session.capture_range, Some((40, 160)));
}
