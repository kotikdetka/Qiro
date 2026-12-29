use super::*;

const RED: Rgba<u8> = Rgba([255, 0, 0, 255]);

fn shot() -> Shot {
    Shot {
        content: RgbaImage::from_pixel(120, 80, RED),
        caption: RgbaImage::new(30, INNER_PAD as u32),
        dpr: 1.,
    }
}

fn pixel(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    image.get_pixel_checked(x, y).map_or([0; 4], |p| p.0)
}

#[test]
fn empty_sides_are_cut_and_the_height_stays() {
    let mut wide = RgbaImage::new(200, 50);
    fill_round(&mut wide, [60., 10., 40., 20.], 0., [255, 0, 0], 1.);
    let cut = crop_sides(&wide, 1.);
    assert_eq!(cut.dimensions(), (40 + 2 * 8, 50));
    assert_eq!(crop_sides(&RgbaImage::new(9, 9), 1.).dimensions(), (9, 9));
}

#[test]
fn the_messages_lie_where_the_picture_says() {
    for frame in [false, true] {
        let look = ShotLook {
            frame,
            ..Default::default()
        };
        let picture = compose(&shot(), &look, &[]);
        let (w, h) = picture.image.dimensions();
        let [x, y, cw, ch] = picture.content.pixels(w, h).unwrap_or_default();
        assert!(cw.abs_diff(120) <= 1 && ch.abs_diff(80) <= 1, "{cw}×{ch}");
        assert_eq!(pixel(&picture.image, x + 2, y + 2), RED.0);
        assert_eq!(pixel(&picture.image, x + cw - 3, y + ch - 3), RED.0);
        if !frame {
            assert_eq!((w, h), (120 + 84, 80 + 84));
            // The card, then the background past its rounded corner.
            assert_eq!(
                pixel(&picture.image, x - 5, y + 40),
                [0x0e, 0x16, 0x21, 255]
            );
            assert_eq!(pixel(&picture.image, 0, 0), [0x23, 0x25, 0x26, 255]);
        }
    }
}

#[test]
fn every_tool_hides_only_its_part() {
    let mut messages = shot();
    // A pattern no tool may leave readable.
    for (x, _, pixel) in messages.content.enumerate_pixels_mut() {
        if x % 2 == 0 {
            *pixel = Rgba([0, 0, 0, 255]);
        }
    }
    let part = Part([0.25, 0.25, 0.5, 0.5]);
    for tool in [MaskTool::Blur, MaskTool::Pixels, MaskTool::Fill] {
        let mut content = messages.content.clone();
        hide(&mut content, part, tool, 1.);
        assert_eq!(pixel(&content, 50, 40), pixel(&content, 51, 40), "{tool:?}");
        assert_eq!(pixel(&content, 5, 5), pixel(&messages.content, 5, 5));
        assert_eq!(pixel(&content, 100, 70), pixel(&messages.content, 100, 70));
    }
}

#[test]
fn a_part_outside_the_messages_hides_nothing() {
    let mut content = shot().content;
    hide(&mut content, Part([1.2, 0., 0.5, 0.5]), MaskTool::Fill, 1.);
    hide(&mut content, Part([-1., -1., 0.5, 0.5]), MaskTool::Blur, 1.);
    assert!(content.pixels().all(|p| *p == RED));
}

#[test]
fn a_part_of_the_picture_becomes_a_part_of_the_messages() {
    let content = Part([0.25, 0.5, 0.5, 0.25]);
    assert_eq!(content.within(content), Part([0., 0., 1., 1.]));
    let left_half = Part([0.25, 0.5, 0.25, 0.25]).within(content);
    assert_eq!(left_half, Part([0., 0., 0.5, 1.]));
}
