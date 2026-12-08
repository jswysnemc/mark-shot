use shot_image::Image;
use shot_stitch::{Config, Edge, Status, Stitcher};

const WIDTH: i32 = 480;
const HEIGHT: i32 = 420;

fn noise(x: i32, y: i32, seed: u32) -> u32 {
    let mut value = (x as u32).wrapping_mul(0x91e1_0da5)
        ^ (y as u32).wrapping_mul(0x7f4a_7c15)
        ^ seed.wrapping_mul(0x64c7_8cef);
    value ^= value >> 16;
    value = value.wrapping_mul(0x21f0_aaad);
    value ^ (value >> 15)
}

fn color(red: u32, green: u32, blue: u32) -> u32 {
    0xff00_0000 | red << 16 | green << 8 | blue
}

#[derive(Clone, Copy, Debug)]
enum Content {
    Cards,
    SparseText,
    FaintText,
    RepeatedText,
}

fn frame(top: i32, content: Content, seed: u32) -> Image {
    let mut pixels = Vec::new();
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let texture = if matches!(content, Content::Cards) {
                noise(x, y, 1) % 32
            } else {
                noise(x / 2, y / 2, 1) % 9
            };
            let background = color(62 + texture, 74 + texture, 86 + texture);
            let document_y = top + y;
            let pixel = match content {
                Content::Cards => {
                    let inside_card = (32..142).contains(&x) || (198..310).contains(&x);
                    if inside_card && (9..75).contains(&(document_y % 104)) {
                        let detail = noise(x / 3, document_y / 2, seed) % 115;
                        color(80 + detail, 72 + detail, 210 - detail)
                    } else {
                        background
                    }
                }
                Content::SparseText | Content::FaintText | Content::RepeatedText => {
                    let row = document_y % 23;
                    let line = match content {
                        Content::RepeatedText => (document_y / 23) % 2,
                        _ => document_y / 23,
                    };
                    let written = (217..258).contains(&x)
                        && (2..15).contains(&row)
                        && noise(x / 2 + row * 23, line, seed) % 7 < 4;
                    if !written {
                        background
                    } else if matches!(content, Content::FaintText) {
                        color(71 + texture, 84 + texture, 96 + texture)
                    } else {
                        color(174, 188, 205)
                    }
                }
            };
            pixels.push(pixel);
        }
    }
    Image::from_pixels(WIDTH, HEIGHT, pixels).unwrap()
}

fn expected_rows(frame: &Image, range: std::ops::Range<i32>) -> impl Iterator<Item = u32> + '_ {
    range.flat_map(|y| frame.row(y).iter().copied())
}

#[test]
fn fixed_backdrop_appends_and_prepends_whole_rows() {
    let mut stitcher = Stitcher::new(Config::default()).unwrap();
    let seed = frame(90, Content::Cards, 2);
    let lower = frame(121, Content::Cards, 2);
    let upper = frame(56, Content::Cards, 2);
    let last = frame(155, Content::Cards, 2);

    assert_eq!(
        stitcher.push(seed.clone()).unwrap().status,
        Status::FirstFrame
    );
    let grown = stitcher.push(lower.clone()).unwrap();
    assert_eq!(
        (grown.status, grown.edge, grown.added, grown.position),
        (Status::Appended, Edge::End, 31, 31)
    );
    let revisited = stitcher.push(seed.clone()).unwrap();
    assert_eq!(
        (revisited.status, revisited.position),
        (Status::NoProgress, 0)
    );
    let prepended = stitcher.push(upper.clone()).unwrap();
    assert_eq!(
        (
            prepended.status,
            prepended.edge,
            prepended.added,
            prepended.position
        ),
        (Status::Appended, Edge::Start, 34, 0)
    );
    let revisited = stitcher.push(lower.clone()).unwrap();
    assert_eq!(
        (revisited.status, revisited.position),
        (Status::NoProgress, 65)
    );
    let grown = stitcher.push(last.clone()).unwrap();
    assert_eq!(
        (grown.status, grown.edge, grown.added, grown.position),
        (Status::Appended, Edge::End, 34, 99)
    );

    let overlap_trim = HEIGHT / 8;
    let expected: Vec<_> = expected_rows(&upper, 0..34 + overlap_trim)
        .chain(expected_rows(&seed, overlap_trim..HEIGHT - overlap_trim))
        .chain(expected_rows(
            &lower,
            HEIGHT - 31 - overlap_trim..HEIGHT - overlap_trim,
        ))
        .chain(expected_rows(&last, HEIGHT - 34 - overlap_trim..HEIGHT))
        .collect();
    let image = stitcher.full_image().unwrap().unwrap();
    assert_eq!(image.height(), HEIGHT + 99);
    assert!(image.pixels() == expected);
    let preview = stitcher.image_view().unwrap();
    for y in 0..image.height() {
        assert!((0..WIDTH).all(|x| preview.pixel(x, y) == image.row(y)[x as usize]));
    }
}

#[test]
fn fixed_backdrop_tracks_sparse_and_low_contrast_text() {
    for content in [Content::SparseText, Content::FaintText] {
        let mut stitcher = Stitcher::new(Config::default()).unwrap();
        let seed = frame(0, content, 17);
        stitcher.push(seed.clone()).unwrap();
        for (top, delta) in [(31, 31), (70, 39), (97, 27)] {
            let result = stitcher.push(frame(top, content, 17)).unwrap();
            assert_eq!(
                (result.status, result.added, result.position),
                (Status::Appended, delta, top),
                "{content:?} at {top}"
            );
        }
        assert_eq!(stitcher.dimensions(), (WIDTH, HEIGHT + 97));
    }
}

#[test]
fn fixed_backdrop_does_not_join_unrelated_repeated_or_hovered_frames() {
    let mut stitcher = Stitcher::new(Config::default()).unwrap();
    let seed = frame(0, Content::Cards, 2);
    stitcher.push(seed.clone()).unwrap();
    assert_eq!(
        stitcher.push(seed.clone()).unwrap().status,
        Status::NoProgress
    );

    let mut hovered = seed.pixels().to_vec();
    for y in 315..329 {
        let start = y * WIDTH as usize;
        hovered[start + 80..start + 136].fill(0xffb4_b8bd);
    }
    let hovered = Image::from_pixels(WIDTH, HEIGHT, hovered).unwrap();
    assert_ne!(stitcher.push(hovered).unwrap().status, Status::Appended);
    let unrelated = stitcher.push(frame(59, Content::Cards, 750)).unwrap();
    assert_eq!(unrelated.status, Status::NoMatch);
    assert!(stitcher.full_image().unwrap().unwrap() == seed);
    let recovered = stitcher.push(frame(31, Content::Cards, 2)).unwrap();
    assert_eq!((recovered.status, recovered.added), (Status::Appended, 31));

    let mut repeated = Stitcher::new(Config::default()).unwrap();
    repeated.push(frame(0, Content::RepeatedText, 2)).unwrap();
    let ambiguous = repeated.push(frame(31, Content::RepeatedText, 2)).unwrap();
    assert_eq!(ambiguous.status, Status::NoMatch);
    assert_eq!(repeated.dimensions(), (WIDTH, HEIGHT));
}

fn with_bars(frame: &Image) -> Image {
    let mut pixels = frame.pixels().to_vec();
    pixels[..17 * WIDTH as usize].fill(0xff18_2230);
    pixels[(HEIGHT as usize - 60) * WIDTH as usize..].fill(0xff2b_0c22);
    Image::from_pixels(WIDTH, HEIGHT, pixels).unwrap()
}

#[test]
fn fixed_backdrop_keeps_one_copy_of_the_edge_bars() {
    let mut stitcher = Stitcher::new(Config::default()).unwrap();
    let seed = with_bars(&frame(70, Content::Cards, 2));
    let down = with_bars(&frame(119, Content::Cards, 2));
    // A card intersects the footer boundary in both frames.
    stitcher.push(seed.clone()).unwrap();
    let grown = stitcher.push(down.clone()).unwrap();
    assert_eq!((grown.status, grown.added), (Status::Appended, 49));

    let expected: Vec<_> = expected_rows(&seed, 0..HEIGHT - 60)
        .chain(expected_rows(&down, HEIGHT - 60 - 49..HEIGHT))
        .collect();
    assert!(stitcher.full_image().unwrap().unwrap().pixels() == expected);
}

#[test]
fn changing_thumbnail_does_not_move_the_document_anchor() {
    let with_video = |top, seed| {
        let mut pixels = frame(top, Content::Cards, 2).pixels().to_vec();
        for y in 118..178 {
            for x in 26..159 {
                let shade = noise(x, y, seed) % 130;
                pixels[(y * WIDTH + x) as usize] = color(55, 60 + shade, 180 - shade);
            }
        }
        Image::from_pixels(WIDTH, HEIGHT, pixels).unwrap()
    };
    let mut stitcher = Stitcher::new(Config::default()).unwrap();
    stitcher.push(with_video(0, 1)).unwrap();
    assert_ne!(
        stitcher.push(with_video(0, 2)).unwrap().status,
        Status::Appended
    );
    let result = stitcher.push(with_video(55, 3)).unwrap();
    assert_eq!(
        (result.status, result.position, result.added),
        (Status::Appended, 55, 55)
    );
}

#[test]
fn unchanged_brightness_signature_does_not_hide_real_motion() {
    use shot_stitch::profile::compute;

    let pixels = vec![0xff00_0000; WIDTH as usize];
    let blank = Image::from_pixels(WIDTH, 1, pixels.clone()).unwrap();
    let signature = compute(&blank).unwrap();
    let sampled: Vec<_> = (0..WIDTH as usize)
        .map(|x| {
            let mut row = pixels.clone();
            row[x] = 0xffff_ffff;
            let probe = Image::from_pixels(WIDTH, 1, row).unwrap();
            compute(&probe).unwrap() != signature
        })
        .collect();
    let hidden_text = |top| {
        let mut pixels = frame(top, Content::SparseText, 9).pixels().to_vec();
        for (index, pixel) in pixels.iter_mut().enumerate() {
            let x = index % WIDTH as usize;
            if sampled[x] {
                let y = index / WIDTH as usize;
                let texture = noise(x as i32 / 2, y as i32 / 2, 1) % 9;
                *pixel = color(62 + texture, 74 + texture, 86 + texture);
            }
        }
        Image::from_pixels(WIDTH, HEIGHT, pixels).unwrap()
    };
    let seed = hidden_text(0);
    let moved = hidden_text(31);
    assert_eq!(compute(&seed).unwrap(), compute(&moved).unwrap());
    assert!(seed != moved);
    let mut stitcher = Stitcher::new(Config::default()).unwrap();
    stitcher.push(seed).unwrap();
    let result = stitcher.push(moved).unwrap();
    assert_eq!(
        (result.status, result.added, result.position),
        (Status::Appended, 31, 31)
    );
}

#[test]
fn fast_steps_keep_the_exact_offset_when_overlap_is_short() {
    for (content, start, step) in [
        (Content::Cards, 0, 285),
        (Content::Cards, 17, 290),
        (Content::Cards, 0, 300),
        (Content::Cards, 17, 320),
        (Content::FaintText, 17, 110),
    ] {
        let mut stitcher = Stitcher::new(Config::default()).unwrap();
        stitcher.push(frame(start, content, 2)).unwrap();
        let result = stitcher.push(frame(start + step, content, 2)).unwrap();
        assert_eq!(
            (result.status, result.added, result.position),
            (Status::Appended, step, step),
            "{content:?} at {start} + {step}"
        );
    }
}

fn dense_gallery(top: i32) -> Image {
    let mut pixels = frame(top, Content::Cards, 2).pixels().to_vec();
    for y in 0..HEIGHT {
        let document = top + y;
        if document < 510 {
            continue;
        }
        for x in 18..WIDTH - 18 {
            if x % 113 >= 108 || document % 137 >= 129 {
                continue;
            }
            let detail = noise(x / 2, document, 11) % 117;
            pixels[(y * WIDTH + x) as usize] = color(85 + detail, 68 + detail, 202 - detail);
        }
    }
    for y in 5..27 {
        let at = (y * WIDTH) as usize;
        pixels[at + 22..at + 120].fill(0xff5f_cbb1);
        pixels[at + 405..at + 462].fill(0xffcc_49b1);
    }
    Image::from_pixels(WIDTH, HEIGHT, pixels).unwrap()
}

#[test]
fn fast_gallery_scroll_with_smooth_wallpaper() {
    const W: i32 = 960;
    const H: i32 = 800;
    let render = |top| {
        let pixels = (0..H)
            .flat_map(|y| {
                (0..W).map(move |x| {
                    let row = y + top;
                    let card = if row < 780 {
                        (38..280).contains(&x) || (430..720).contains(&x)
                    } else {
                        (14..W - 14).contains(&x) && x % 187 < 182
                    };
                    if card && row % 150 < 141 {
                        let detail = noise(x / 2, row, 12) % 123;
                        color(82 + detail, 72 + detail, 210 - detail)
                    } else {
                        // The wallpaper changes by only one level between adjacent pixels.
                        let shade = (29 - (x % 58 - 29).abs() + 24 - (y % 48 - 24).abs()) as u32;
                        color(24 + shade, 34 + shade, 51 + shade)
                    }
                })
            })
            .collect();
        Image::from_pixels(W, H, pixels).unwrap()
    };
    for keep_small_move in [true, false] {
        let mut stitcher = Stitcher::new(Config::default()).unwrap();
        let mut accepted = vec![(0, render(0))];
        stitcher.push(accepted[0].1.clone()).unwrap();
        if keep_small_move {
            let first_move = stitcher.push(render(1)).unwrap();
            assert_eq!(
                (first_move.status, first_move.position),
                (Status::NoProgress, 1)
            );
        }
        for top in [350, 720, 1130, 1530] {
            let frame = render(top);
            let result = stitcher.push(frame.clone()).unwrap();
            assert_eq!((result.status, result.position), (Status::Appended, top));
            accepted.push((top, frame));
        }

        let image = stitcher.full_image().unwrap().unwrap();
        assert_eq!(image.height(), H + 1530);
        for y in 0..image.height() {
            assert!(
                accepted.iter().any(|(top, frame)| {
                    (0..H).contains(&(y - top)) && frame.row(y - top) == image.row(y)
                }),
                "mixed pixels at row {y}, small initial move: {keep_small_move}"
            );
        }
    }
}

#[test]
fn fixed_backdrop_survives_three_fast_steps_when_cards_cover_the_wallpaper() {
    let tops = [0, 120, 243, 478, 708, 930, 1134];
    let frames: Vec<_> = tops.into_iter().map(dense_gallery).collect();
    let mut stitcher = Stitcher::new(Config::default()).unwrap();
    let mut previous = 0;
    for (index, (top, frame)) in tops.into_iter().zip(&frames).enumerate() {
        let result = stitcher.push(frame.clone()).unwrap();
        if index == 0 {
            assert_eq!(result.status, Status::FirstFrame);
        } else {
            assert_eq!(
                (result.status, result.position, result.added),
                (Status::Appended, top, top - previous),
                "frame at {top}"
            );
        }
        previous = top;
    }
    let output = stitcher.full_image().unwrap().unwrap();
    assert_eq!(output.height(), tops[6] + HEIGHT);
    for y in 0..output.height() {
        assert!(
            tops.into_iter().zip(&frames).any(|(top, frame)| {
                (0..HEIGHT).contains(&(y - top)) && frame.row(y - top) == output.row(y)
            }),
            "row {y} contains pixels from more than one viewport"
        );
        if y >= 27 {
            assert!(
                !output.row(y)[22..120].contains(&0xff5f_cbb1),
                "the sticky navigation was inserted into the page at row {y}"
            );
        }
    }
}
