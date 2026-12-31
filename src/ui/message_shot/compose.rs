//! The picture itself: the captured messages with what was hidden in them,
//! on a card, on a background, in a frame. Pixels in, pixels out; runs off
//! the UI thread. All images are RGBA with premultiplied alpha.
#![deny(clippy::indexing_slicing)]

use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};
use qiro::message_shot::{ShotCard, ShotLook};

/// From the card's edge to the messages; the caption stands in it.
pub(super) const INNER_PAD: f32 = 22.;
const OUTER_PAD: f32 = 20.;
const CARD_RADIUS: f32 = 20.;
const SHADOW_DOWN: f32 = 14.;
const SHADOW_ALPHA: f32 = 150. / 255.;
const FILL: [u8; 3] = [110, 110, 120];
const FILL_RADIUS: f32 = 6.;

/// The frame's picture and the hole in it: x, y, width, height.
const FRAME: &[u8] = include_bytes!("../../../assets/shot/frame.jpg");
const HOLE: [u32; 4] = [139, 191, 388, 607];

/// What the hidden window drew, `dpr` pixels to a point.
#[derive(PartialEq)]
pub(super) struct Shot {
    pub(super) content: RgbaImage,
    /// The caption in white, [`INNER_PAD`] high.
    pub(super) caption: RgbaImage,
    pub(super) dpr: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MaskTool {
    Blur,
    Pixels,
    Fill,
}

/// A rectangle in shares of the picture it lies in: x, y, width, height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Part(pub(super) [f32; 4]);

impl Part {
    /// This part of a whole picture, as a part of `inner` in it.
    pub(super) fn within(self, inner: Part) -> Part {
        let ([x, y, w, h], [ix, iy, iw, ih]) = (self.0, inner.0);
        Part([(x - ix) / iw, (y - iy) / ih, w / iw, h / ih])
    }

    /// In whole pixels of a `width`×`height` picture, clipped to it.
    fn pixels(self, width: u32, height: u32) -> Option<[u32; 4]> {
        let [x, y, w, h] = self.0;
        let span = |from: f32, len: f32, all: u32| {
            let start = (from * all as f32).clamp(0., all as f32) as u32;
            let end = ((from + len) * all as f32).clamp(0., all as f32) as u32;
            (end > start).then_some((start, end - start))
        };
        let ((x, w), (y, h)) = (span(x, w, width)?, span(y, h, height)?);
        Some([x, y, w, h])
    }
}

pub(super) struct Picture {
    pub(super) image: RgbaImage,
    /// Where the messages ended up.
    pub(super) content: Part,
}

/// `messages` without the empty columns at its sides.
pub(super) fn crop_sides(messages: &RgbaImage, dpr: f32) -> RgbaImage {
    let (width, height) = messages.dimensions();
    let mut used: Option<(u32, u32)> = None;
    for (x, _, pixel) in messages.enumerate_pixels() {
        if pixel.0[3] > 6 {
            used = Some(used.map_or((x, x), |(from, to)| (from.min(x), to.max(x))));
        }
    }
    let Some((from, to)) = used else {
        return messages.clone();
    };
    let margin = (8. * dpr) as u32;
    let from = from.saturating_sub(margin);
    let to = (to + margin).min(width.saturating_sub(1));
    imageops::crop_imm(messages, from, 0, to - from + 1, height).to_image()
}

pub(super) fn compose(shot: &Shot, look: &ShotLook, masks: &[(Part, MaskTool)]) -> Picture {
    let mut content = shot.content.clone();
    for (part, tool) in masks {
        hide(&mut content, *part, *tool, shot.dpr);
    }
    let scaled = |v: f32| (v * shot.dpr) as u32;
    let (inner, outer) = (scaled(INNER_PAD), scaled(OUTER_PAD));
    let (card_w, card_h) = (content.width() + 2 * inner, content.height() + 2 * inner);
    let (width, height) = (card_w + 2 * outer, card_h + 2 * outer);
    let mut out = gradient(width, height, look.colors());
    let card = [outer as f32, outer as f32, card_w as f32, card_h as f32];
    let radius = CARD_RADIUS * shot.dpr;
    let ink = match look.card {
        ShotCard::Dark => Some([0x0e, 0x16, 0x21]),
        ShotCard::Light => Some([0xe9, 0xee, 0xf2]),
        ShotCard::Bare => None,
    };
    if let Some(ink) = ink {
        if look.shadow {
            // Blurred by drawing it an eighth of its size.
            let [x, y, w, h] = card.map(|v| v / 8.);
            let mut small = RgbaImage::new(width / 8 + 2, height / 8 + 2);
            let down = SHADOW_DOWN * shot.dpr / 8.;
            let shade = [0, 0, 0];
            fill_round(
                &mut small,
                [x, y + down, w, h],
                radius / 8.,
                shade,
                SHADOW_ALPHA,
            );
            let shadow = imageops::resize(&small, width, height, FilterType::Triangle);
            draw(&mut out, &shadow, 0, 0, |p| p);
        }
        fill_round(&mut out, card, radius, ink, 1.);
    }
    let at = outer + inner;
    draw(&mut out, &content, at, at, |p| p);
    if look.caption {
        let (share, black) = match look.card {
            ShotCard::Dark => (0.38, false),
            ShotCard::Light => (0.38, true),
            ShotCard::Bare => (0.6, false),
        };
        // In the card's bottom margin, or the background's without a card.
        let (right, middle) = if ink.is_some() {
            (outer + inner, outer + card_h - inner / 2)
        } else {
            (outer, height - outer / 2)
        };
        let (w, h) = shot.caption.dimensions();
        let x = width.saturating_sub(right + w);
        draw(
            &mut out,
            &shot.caption,
            x,
            middle.saturating_sub(h / 2),
            |p| {
                let ink = if black { 0. } else { 1. };
                let [r, g, b, a] = p;
                [r * share * ink, g * share * ink, b * share * ink, a * share]
            },
        );
    }
    let mut origin = [at, at];
    if look.frame
        && let Some((framed, by)) = framed(&out)
    {
        out = framed;
        origin = [at + by[0], at + by[1]];
    }
    let (w, h) = (out.width() as f32, out.height() as f32);
    Picture {
        content: Part([
            origin[0] as f32 / w,
            origin[1] as f32 / h,
            content.width() as f32 / w,
            content.height() as f32 / h,
        ]),
        image: out,
    }
}

/// Blur and pixels are counted in points, so letters are lost at any `dpr`.
fn hide(content: &mut RgbaImage, part: Part, tool: MaskTool, dpr: f32) {
    let Some([x, y, w, h]) = part.pixels(content.width(), content.height()) else {
        return;
    };
    if tool == MaskTool::Fill {
        let rect = [x, y, w, h].map(|v| v as f32);
        fill_round(content, rect, FILL_RADIUS * dpr, FILL, 1.);
        return;
    }
    let (factor, filter) = match tool {
        MaskTool::Pixels => (9., FilterType::Nearest),
        MaskTool::Blur | MaskTool::Fill => (6., FilterType::Triangle),
    };
    let factor = ((factor * dpr) as u32).max(1);
    let under = imageops::crop_imm(content, x, y, w, h).to_image();
    let (small_w, small_h) = ((w / factor).max(1), (h / factor).max(1));
    let mut small = imageops::resize(&under, small_w, small_h, filter);
    if tool == MaskTool::Blur {
        // The second pass makes it softer.
        small = imageops::resize(&small, (small_w / 2).max(1), (small_h / 2).max(1), filter);
    }
    let hidden = imageops::resize(&small, w, h, filter);
    imageops::replace(content, &hidden, i64::from(x), i64::from(y));
}

fn gradient(width: u32, height: u32, colors: [u32; 2]) -> RgbaImage {
    let [a, b] = colors.map(|c| [16, 8, 0].map(|shift| ((c >> shift) & 0xff) as f32));
    let (w, h) = (width as f32, height as f32);
    let length = (w * w + h * h).max(1.);
    RgbaImage::from_fn(width, height, |x, y| {
        let t = (((x as f32 + 0.5) * w + (y as f32 + 0.5) * h) / length).clamp(0., 1.);
        let mix = |a: f32, b: f32| (a + (b - a) * t).round() as u8;
        Rgba([mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2]), 255])
    })
}

/// `over` on top of `out` at (`x`, `y`), each pixel (0..=1) through `tint`.
fn draw(
    out: &mut RgbaImage,
    over: &RgbaImage,
    x: u32,
    y: u32,
    tint: impl Fn([f32; 4]) -> [f32; 4],
) {
    for (dx, dy, pixel) in over.enumerate_pixels() {
        if pixel.0[3] == 0 {
            continue;
        }
        if let Some(under) = out.get_pixel_mut_checked(x + dx, y + dy) {
            blend(under, tint(pixel.0.map(|c| f32::from(c) / 255.)));
        }
    }
}

fn blend(under: &mut Rgba<u8>, over: [f32; 4]) {
    let rest = 1. - over[3];
    for (channel, over) in under.0.iter_mut().zip(over) {
        *channel = (over * 255. + f32::from(*channel) * rest)
            .round()
            .clamp(0., 255.) as u8;
    }
}

fn fill_round(out: &mut RgbaImage, rect: [f32; 4], radius: f32, ink: [u8; 3], alpha: f32) {
    let [x, y, w, h] = rect;
    let radius = radius.min(w / 2.).min(h / 2.);
    let [r, g, b] = ink.map(|c| f32::from(c) / 255.);
    let last = |v: f32, limit: u32| (v.ceil().max(0.) as u32).min(limit);
    let (right, bottom) = (last(x + w, out.width()), last(y + h, out.height()));
    for py in (y.max(0.) as u32)..bottom {
        for px in (x.max(0.) as u32)..right {
            // The distance to the rounded edge, inside below zero.
            let dx = (px as f32 + 0.5 - x - w / 2.).abs() - (w / 2. - radius);
            let dy = (py as f32 + 0.5 - y - h / 2.).abs() - (h / 2. - radius);
            let edge = dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - radius;
            let cover = (0.5 - edge).clamp(0., 1.) * alpha;
            if cover > 0.
                && let Some(under) = out.get_pixel_mut_checked(px, py)
            {
                blend(under, [r * cover, g * cover, b * cover, cover]);
            }
        }
    }
}

/// `inside` hung in the frame, and how far that moved it. The frame is cut
/// in nine: the corners keep their shape, the sides stretch.
fn framed(inside: &RgbaImage) -> Option<(RgbaImage, [u32; 2])> {
    let art = image::load_from_memory(FRAME).ok()?.into_rgba8();
    let [hx, hy, hw, hh] = HOLE;
    let (art_w, art_h) = art.dimensions();
    let scale = inside.width() as f32 / hw as f32;
    let side = |v: u32| ((v as f32 * scale).round() as u32).max(1);
    let (left, top) = (side(hx), side(hy));
    let (right, bottom) = (side(art_w - hx - hw), side(art_h - hy - hh));
    let (w, h) = inside.dimensions();
    let mut out = RgbaImage::from_pixel(w + left + right, h + top + bottom, Rgba([255; 4]));
    // Where each third starts and how long it is: in the art, in the result.
    let columns = [
        (0, hx, 0, left),
        (hx, hw, left, w),
        (hx + hw, art_w - hx - hw, left + w, right),
    ];
    let rows = [
        (0, hy, 0, top),
        (hy, hh, top, h),
        (hy + hh, art_h - hy - hh, top + h, bottom),
    ];
    for (row, (sy, sh, dy, dh)) in rows.into_iter().enumerate() {
        for (column, (sx, sw, dx, dw)) in columns.into_iter().enumerate() {
            if row == 1 && column == 1 {
                continue;
            }
            let piece = imageops::crop_imm(&art, sx, sy, sw, sh).to_image();
            let piece = imageops::resize(&piece, dw, dh, FilterType::Triangle);
            imageops::replace(&mut out, &piece, i64::from(dx), i64::from(dy));
        }
    }
    imageops::replace(&mut out, inside, i64::from(left), i64::from(top));
    Some((out, [left, top]))
}

#[cfg(test)]
#[path = "compose_tests.rs"]
mod tests;
