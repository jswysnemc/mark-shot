use shot_image::Image;
use shot_stitch::{Config, Edge, Status, Stitcher};

fn page(origin: i32, width: i32, height: i32, active: bool) -> Image {
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for y in origin..origin + height {
        let phase = y.rem_euclid(97);
        for x in 0..width {
            let cell = (x - 8).max(0) / 10;
            let within = (x - 8).rem_euclid(10);
            let content = ((5..18).contains(&phase)
                || (27..40).contains(&phase)
                || (52..65).contains(&phase)
                || (77..90).contains(&phase))
                && (8..width - 8).contains(&x);
            let glyph = content
                && (1..7).contains(&within)
                && (cell * 17 + (phase - 4) * 13 + cell * phase % 7).rem_euclid(11) < 6;
            let changed = glyph && active && (cell + phase).rem_euclid(11) == 0;
            let text = glyph && !changed;
            let color = match (active, text) {
                (false, true) => 0xff898989,
                (false, false) => 0xff202020,
                (true, true) => 0xffeeeeee,
                (true, false) => 0xff303030,
            };
            pixels.push(color);
        }
    }
    Image::from_pixels(width, height, pixels).unwrap()
}

fn config() -> Config {
    Config {
        min_overlap: 32,
        accept_diff: 9.0,
        min_append: 10,
    }
}

#[test]
fn remapped_seed_is_replaced_and_the_new_look_appends() {
    let mut stitch = Stitcher::new(config()).unwrap();
    let seed = page(0, 100, 240, false);
    let active = page(0, 100, 240, true);
    stitch.push(seed).unwrap();
    let result = stitch.push(active.clone()).unwrap();
    assert_eq!(
        (result.status, result.added, result.position),
        (Status::NoProgress, 0, 0)
    );
    assert_eq!(stitch.stats().frame_count, 1);
    assert_eq!(stitch.full_image().unwrap(), Some(active.clone()));

    let result = stitch.push(page(40, 100, 240, true)).unwrap();
    assert_eq!(
        (result.status, result.added, result.edge),
        (Status::Appended, 40, Edge::End)
    );
    assert_eq!(stitch.full_image().unwrap(), Some(page(0, 100, 280, true)));
}

#[test]
fn remapped_frame_scrolled_by_300_does_not_replace_seed() {
    let mut stitch = Stitcher::new(config()).unwrap();
    let seed = page(0, 100, 240, false);
    stitch.push(seed.clone()).unwrap();
    let result = stitch.push(page(300, 100, 240, true)).unwrap();
    assert_eq!(result.status, Status::NoMatch);
    assert_eq!(stitch.full_image().unwrap(), Some(seed));
}

#[test]
fn uniform_frames_never_replace_the_seed() {
    let mut stitch = Stitcher::new(config()).unwrap();
    let seed = Image::from_pixels(100, 240, vec![0xff202020; 100 * 240]).unwrap();
    let repaint = Image::from_pixels(100, 240, vec![0xffeeeeee; 100 * 240]).unwrap();
    stitch.push(seed.clone()).unwrap();
    stitch.push(repaint).unwrap();
    assert_eq!(stitch.full_image().unwrap(), Some(seed));
}
