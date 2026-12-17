//! The photo's own edits: the screen copy, the quarter turns and flip, the
//! backdrop colours behind it, and Enhance (tdesktop
//! `editor_enhance.cpp`: a contrast-limited, tile-wise histogram
//! equalisation of the value channel, mixed in by the wheel's amount).
#![deny(clippy::indexing_slicing)]

use image::{RgbaImage, imageops};
use qiro::story_scene::{Background, MediaEdits, Rgba};

/// The longest side of the screen copy.
const PREVIEW_SIDE: u32 = 1600;
/// Enhance works on a 4 x 4 grid of tiles.
const TILES: usize = 4;

/// The photo scaled down to at most `PREVIEW_SIDE`.
pub(in crate::ui) fn preview_pixels(image: &RgbaImage) -> RgbaImage {
    let (w, h) = image.dimensions();
    let longest = w.max(h);
    if longest <= PREVIEW_SIDE || longest == 0 {
        return image.clone();
    }
    let ratio = f64::from(PREVIEW_SIDE) / f64::from(longest);
    let (nw, nh) = (
        ((f64::from(w) * ratio).round() as u32).max(1),
        ((f64::from(h) * ratio).round() as u32).max(1),
    );
    imageops::resize(image, nw, nh, imageops::FilterType::Triangle)
}

/// The two colours of the gradient around the photo: the average of its
/// top and bottom bands, dimmed (tdesktop fills the story behind a photo
/// that does not cover it with the photo's own colours).
pub(in crate::ui) fn dominant_background(image: &RgbaImage) -> Background {
    let (w, h) = image.dimensions();
    if w == 0 || h == 0 {
        return Background::default();
    }
    let band = (h / 10).max(1);
    let average = |rows: std::ops::Range<u32>| {
        let (mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64);
        let step = (w / 64).max(1);
        for y in rows {
            for x in (0..w).step_by(step as usize) {
                let pixel = image.get_pixel(x, y).0;
                let [pr, pg, pb, _] = pixel;
                r += u64::from(pr);
                g += u64::from(pg);
                b += u64::from(pb);
                n += 1;
            }
        }
        let n = n.max(1);
        let dim = |sum: u64| ((sum / n) as f64 * 0.8).round().clamp(0.0, 255.0) as u8;
        Rgba::rgb(dim(r), dim(g), dim(b))
    };
    Background {
        top: average(0..band),
        bottom: average(h.saturating_sub(band)..h),
    }
}

/// `image` turned, flipped and enhanced as `edits` say.
pub(in crate::ui) fn apply_edits(image: &RgbaImage, edits: &MediaEdits) -> RgbaImage {
    let mut out = match edits.angle % 360 {
        90 => imageops::rotate90(image),
        180 => imageops::rotate180(image),
        270 => imageops::rotate270(image),
        _ => image.clone(),
    };
    if edits.flipped {
        imageops::flip_horizontal_in_place(&mut out);
    }
    if edits.enhance > 0 {
        enhance(&mut out, edits.enhance);
    }
    out
}

fn value(pixel: [u8; 4]) -> u8 {
    let [r, g, b, _] = pixel;
    r.max(g).max(b)
}

/// One tile's value map: its histogram clipped at `limit` per bin, the
/// excess spread evenly, then equalised.
fn tile_map(histogram: &[u32; 256], count: u32, limit: u32) -> [u8; 256] {
    let mut clipped = *histogram;
    let mut excess = 0u32;
    for bin in &mut clipped {
        if *bin > limit {
            excess += *bin - limit;
            *bin = limit;
        }
    }
    let spread = excess / 256;
    let mut map = [0u8; 256];
    let mut sum = 0u32;
    for (bin, out) in clipped.iter().zip(map.iter_mut()) {
        sum += bin + spread;
        *out = ((u64::from(sum) * 255) / u64::from(count.max(1))).min(255) as u8;
    }
    map
}

/// RGB (0..=1) to hue (0..6), saturation, value.
fn to_hsv(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let hue = if delta <= f64::EPSILON {
        0.0
    } else if (max - r).abs() <= f64::EPSILON {
        ((g - b) / delta).rem_euclid(6.0)
    } else if (max - g).abs() <= f64::EPSILON {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    let saturation = if max <= f64::EPSILON {
        0.0
    } else {
        delta / max
    };
    (hue, saturation, max)
}

fn from_hsv(hue: f64, saturation: f64, value: f64) -> (f64, f64, f64) {
    let c = value * saturation;
    let x = c * (1.0 - (hue.rem_euclid(2.0) - 1.0).abs());
    let m = value - c;
    let (r, g, b) = match hue as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (r + m, g + m, b + m)
}

/// Enhance by `amount` (1..=100) in place (tdesktop `editor_enhance.cpp`):
/// contrast-limited equalisation of the value channel over a 4 x 4 grid,
/// saturation x 1.2 and value x 1.1, mixed in by the amount.
pub(in crate::ui) fn enhance(image: &mut RgbaImage, amount: u8) {
    let (w, h) = image.dimensions();
    if w < TILES as u32 || h < TILES as u32 {
        return;
    }
    let (tw, th) = (w as usize / TILES, h as usize / TILES);
    let mut histograms = vec![[0u32; 256]; TILES * TILES];
    for (x, y, pixel) in image.enumerate_pixels() {
        let tx = (x as usize / tw.max(1)).min(TILES - 1);
        let ty = (y as usize / th.max(1)).min(TILES - 1);
        if let Some(histogram) = histograms.get_mut(ty * TILES + tx)
            && let Some(bin) = histogram.get_mut(usize::from(value(pixel.0)))
        {
            *bin += 1;
        }
    }
    let count = (tw * th) as u32;
    let limit = ((1.25 * f64::from(count) / 256.0) as u32).max(1);
    let maps: Vec<[u8; 256]> = histograms
        .iter()
        .map(|histogram| tile_map(histogram, count, limit))
        .collect();
    let mix = f64::from(amount.min(100)) / 100.0;
    let lookup = |tx: usize, ty: usize, v: u8| -> f64 {
        maps.get(ty * TILES + tx)
            .and_then(|map| map.get(usize::from(v)))
            .map_or(f64::from(v), |mapped| f64::from(*mapped))
    };
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let v_old = value(pixel.0);
        // Bilinear between the four nearest tile centres.
        let fx = (x as f64 / tw as f64 - 0.5).clamp(0.0, (TILES - 1) as f64);
        let fy = (y as f64 / th as f64 - 0.5).clamp(0.0, (TILES - 1) as f64);
        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(TILES - 1), (y0 + 1).min(TILES - 1));
        let (ax, ay) = (fx - x0 as f64, fy - y0 as f64);
        let top = lookup(x0, y0, v_old) * (1.0 - ax) + lookup(x1, y0, v_old) * ax;
        let bottom = lookup(x0, y1, v_old) * (1.0 - ax) + lookup(x1, y1, v_old) * ax;
        let v_new = top * (1.0 - ay) + bottom * ay;
        let [r, g, b, a] = pixel.0;
        let unit = |c: u8| f64::from(c) / 255.0;
        let (hue, saturation, _) = to_hsv(unit(r), unit(g), unit(b));
        let (er, eg, eb) = from_hsv(
            hue,
            (saturation * 1.2).min(1.0),
            (v_new / 255.0 * 1.1).min(1.0),
        );
        let blend = |old: u8, new: f64| {
            (f64::from(old) * (1.0 - mix) + new * 255.0 * mix)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        pixel.0 = [blend(r, er), blend(g, eg), blend(b, eb), a];
    }
}
