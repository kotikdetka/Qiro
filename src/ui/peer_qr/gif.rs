//! The profile screenshot as a looping GIF (Telegram Desktop fork's
//! `mokagram_profile_gif.cpp`): the emoji drift and play behind the still
//! card, all frames share one palette, and the end blends into the start.
//! Runs off the UI thread.
#![deny(clippy::indexing_slicing)]

use super::background::frame_at;
use super::export::{Part, Picture, PictureTile, picture_size, render_rgba};
use gpui_kit::{RenderImage, SvgRenderer};
use image::{Rgba, RgbaImage};

/// The largest GIF, in pixels.
const MAX_WIDTH: f64 = 720.;
const MAX_HEIGHT: f64 = 1080.;
const FRAME_MS: i64 = 40;
const FRAMES: usize = 120;
/// The last frames blend into as many taken before the first.
const LOOP_BLEND: usize = 12;
const PALETTE: usize = 255;
/// Six bits a channel.
const BUCKETS: usize = 1 << 18;

fn bucket([r, g, b]: [u8; 3]) -> usize {
    (usize::from(r >> 2) << 12) | (usize::from(g >> 2) << 6) | usize::from(b >> 2)
}

#[derive(Clone, Copy, Default)]
struct Sample {
    count: u64,
    sums: [u64; 3],
}

impl Sample {
    fn color(&self) -> [u64; 3] {
        self.sums.map(|sum| sum / self.count.max(1))
    }
}

/// A group of colors that gets one entry of the palette.
struct ColorBox {
    samples: Vec<Sample>,
    total: Sample,
    /// The channel the group is widest in, and how wide.
    axis: usize,
    range: u64,
}

impl ColorBox {
    fn new(samples: Vec<Sample>) -> Self {
        let mut total = Sample::default();
        let (mut low, mut high) = ([u64::MAX; 3], [0; 3]);
        for sample in &samples {
            total.count += sample.count;
            for (((sum, add), value), (low, high)) in total
                .sums
                .iter_mut()
                .zip(sample.sums)
                .zip(sample.color())
                .zip(low.iter_mut().zip(high.iter_mut()))
            {
                *sum += add;
                *low = value.min(*low);
                *high = value.max(*high);
            }
        }
        let mut widest = (0, 0);
        for (axis, (low, high)) in low.iter().zip(high).enumerate() {
            let range = high.saturating_sub(*low);
            if range > widest.1 {
                widest = (axis, range);
            }
        }
        Self {
            samples,
            total,
            axis: widest.0,
            range: widest.1,
        }
    }

    fn priority(&self) -> f64 {
        if self.samples.len() < 2 {
            return 0.;
        }
        self.range as f64 * (self.total.count as f64).sqrt()
    }

    /// Two groups split at the weighted median.
    fn split(mut self) -> (Self, Self) {
        let axis = self.axis;
        self.samples
            .sort_by_key(|sample| sample.color().get(axis).copied());
        let mut count = 0;
        let half = self.total.count / 2;
        let at = self
            .samples
            .iter()
            .position(|sample| {
                count += sample.count;
                count >= half
            })
            .map_or(1, |at| at + 1)
            .clamp(1, self.samples.len().saturating_sub(1).max(1));
        let right = self.samples.split_off(at.min(self.samples.len()));
        (Self::new(self.samples), Self::new(right))
    }
}

/// The colors every frame uses and the nearest of them to each bucket.
struct Palette {
    colors: Vec<[u8; 3]>,
    nearest: Vec<u8>,
}

impl Palette {
    /// From every fourth pixel of `frames`: groups of colors are split at
    /// their median, keeping the detail of a photo and of small emoji.
    fn build<'a>(frames: impl Iterator<Item = &'a RgbaImage>) -> Option<Self> {
        let mut histogram = vec![Sample::default(); BUCKETS];
        for frame in frames {
            for row in frame.rows().step_by(2) {
                for Rgba([r, g, b, _]) in row.step_by(2) {
                    let color = [*r, *g, *b];
                    let sample = histogram.get_mut(bucket(color))?;
                    sample.count += 1;
                    for (sum, value) in sample.sums.iter_mut().zip(color) {
                        *sum += u64::from(value);
                    }
                }
            }
        }
        histogram.retain(|sample| sample.count > 0);
        let mut boxes = vec![ColorBox::new(histogram)];
        while boxes.len() < PALETTE {
            let largest = boxes
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| a.priority().total_cmp(&b.priority()))
                .filter(|(_, group)| group.priority() > 0.)
                .map(|(index, _)| index);
            let Some(index) = largest else {
                break;
            };
            let (left, right) = boxes.swap_remove(index).split();
            boxes.extend([left, right]);
        }
        let colors: Vec<[u8; 3]> = boxes
            .iter()
            .map(|group| group.total.color().map(|value| value.min(255) as u8))
            .collect();
        let nearest = (0..BUCKETS)
            .map(|index| {
                let of = |shift: usize| ((index >> shift) & 63) as i32 * 4 + 2;
                let (r, g, b) = (of(12), of(6), of(0));
                colors
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, [cr, cg, cb])| {
                        let (r, g, b) =
                            (r - i32::from(*cr), g - i32::from(*cg), b - i32::from(*cb));
                        2 * r * r + 4 * g * g + b * b
                    })
                    .map_or(0, |(index, _)| index as u8)
            })
            .collect();
        Some(Self { colors, nearest })
    }

    fn indexed(&self, frame: &RgbaImage) -> Vec<u8> {
        frame
            .pixels()
            .map(|Rgba([r, g, b, _])| {
                self.nearest
                    .get(bucket([*r, *g, *b]))
                    .copied()
                    .unwrap_or_default()
            })
            .collect()
    }
}

/// `top` over `base` at `alpha`.
fn over(base: &mut Rgba<u8>, top: [f32; 3], alpha: f32) {
    let Rgba([r, g, b, _]) = base;
    for (base, top) in [r, g, b].into_iter().zip(top) {
        *base = (f32::from(*base) + (top - f32::from(*base)) * alpha).round() as u8;
    }
}

/// Draw one tile's picture, turned, on `frame`; four samples a pixel.
fn stamp(frame: &mut RgbaImage, still: &RenderImage, at: usize, tile: &PictureTile, scale: f64) {
    let (Some(bytes), side) = (still.as_bytes(at), still.size(at)) else {
        return;
    };
    let (columns, rows) = (side.width.0.max(0) as usize, side.height.0.max(0) as usize);
    let (cx, cy, size) = (tile.x * scale, tile.y * scale, tile.size * scale);
    if size <= 0. {
        return;
    }
    let (sin, cos) = tile.tilt.to_radians().sin_cos();
    let reach = size * (sin.abs() + cos.abs()) / 2.;
    let clip = |value: f64, end: u32| value.clamp(0., f64::from(end)) as u32;
    let (from_x, till_x) = (
        clip((cx - reach).floor(), frame.width()),
        clip((cx + reach).ceil(), frame.width()),
    );
    let (from_y, till_y) = (
        clip((cy - reach).floor(), frame.height()),
        clip((cy + reach).ceil(), frame.height()),
    );
    let sample = |x: f64, y: f64| -> Option<[f32; 4]> {
        let (dx, dy) = (x - cx, y - cy);
        let u = (dx * cos + dy * sin) / size + 0.5;
        let v = (dy * cos - dx * sin) / size + 0.5;
        if !(0. ..1.).contains(&u) || !(0. ..1.).contains(&v) {
            return None;
        }
        let column = (u * columns as f64) as usize;
        let row = (v * rows as f64) as usize;
        let start = (row * columns + column) * 4;
        match bytes.get(start..start + 4)? {
            [b, g, r, a] => Some([*r, *g, *b, *a].map(f32::from)),
            _ => None,
        }
    };
    for y in from_y..till_y {
        for x in from_x..till_x {
            let mut sum = [0f32; 3];
            let mut alpha = 0f32;
            for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                if let Some([r, g, b, a]) = sample(f64::from(x) + ox, f64::from(y) + oy) {
                    for (sum, value) in sum.iter_mut().zip([r, g, b]) {
                        *sum += value * a;
                    }
                    alpha += a;
                }
            }
            if alpha > 0. {
                let color = sum.map(|sum| sum / alpha);
                let alpha = alpha / (4. * 255.) * tile.opacity as f32;
                if let Some(pixel) = frame.get_pixel_mut_checked(x, y) {
                    over(pixel, color, alpha);
                }
            }
        }
    }
}

/// How far frame `index` of [`FRAMES`] has gone into the blend's own frame,
/// and which that is.
fn loop_blend(index: usize) -> Option<(usize, f32)> {
    let overlap = index.checked_sub(FRAMES - LOOP_BLEND)?;
    let t = (overlap + 1) as f32 / LOOP_BLEND as f32;
    Some((overlap, t * t * (3. - 2. * t)))
}

/// What stays the same in every frame.
struct Scene<'a> {
    picture: &'a Picture,
    backdrop: RgbaImage,
    card: RgbaImage,
    scale: f64,
}

impl Scene<'_> {
    /// The frame `step` frames after the picture was taken.
    fn frame(&self, step: usize) -> RgbaImage {
        let elapsed = self.picture.elapsed_ms + step as i64 * FRAME_MS;
        let mut frame = self.backdrop.clone();
        for tile in self.picture.tiles_at(elapsed) {
            if let Some(still) = self.picture.stills.get(tile.still) {
                let at = frame_at(still, elapsed);
                stamp(&mut frame, still, at, &tile, self.scale);
            }
        }
        for (base, Rgba([r, g, b, a])) in frame.pixels_mut().zip(self.card.pixels()) {
            if *a > 0 {
                over(base, [*r, *g, *b].map(f32::from), f32::from(*a) / 255.);
            }
        }
        frame
    }
}

/// `count` results of `make`, made on every core, in order.
fn on_every_core<T: Send>(
    count: usize,
    first: usize,
    make: &(impl Fn(usize) -> T + Sync),
) -> Option<Vec<T>> {
    std::thread::scope(|scope| {
        let jobs: Vec<_> = (first..first + count)
            .map(|index| scope.spawn(move || make(index)))
            .collect();
        jobs.into_iter().map(|job| job.join().ok()).collect()
    })
}

/// The picture as GIF bytes: a loop, or one frame when nothing moves.
pub(super) fn render_gif(renderer: &SvgRenderer, picture: &Picture) -> Option<Vec<u8>> {
    let (width, height) = picture_size(&picture.card);
    let scale = (MAX_WIDTH / width).min(MAX_HEIGHT / height);
    let scene = Scene {
        picture,
        backdrop: render_rgba(renderer, picture, Part::Backdrop, scale)?,
        card: render_rgba(renderer, picture, Part::Card, scale)?,
        scale,
    };
    let (columns, rows) = scene.backdrop.dimensions();
    let animated = !picture.stills.is_empty();
    let cores = std::thread::available_parallelism().map_or(4, |cores| cores.get());
    let intro = if animated {
        on_every_core(LOOP_BLEND, 0, &|step| scene.frame(step))?
    } else {
        Vec::new()
    };
    let first = scene.frame(intro.len());
    let palette = Palette::build(intro.iter().chain([&first]))?;
    let mut bytes = Vec::new();
    let mut encoder = gif::Encoder::new(
        &mut bytes,
        u16::try_from(columns).ok()?,
        u16::try_from(rows).ok()?,
        palette.colors.as_flattened(),
    )
    .ok()?;
    let count = if animated { FRAMES } else { 1 };
    if animated {
        encoder.set_repeat(gif::Repeat::Infinite).ok()?;
    }
    let indexed = |index: usize| {
        let mut frame = scene.frame(intro.len() + index);
        if let Some((blend, alpha)) = loop_blend(index)
            && let Some(start) = intro.get(blend)
        {
            for (base, Rgba([r, g, b, _])) in frame.pixels_mut().zip(start.pixels()) {
                over(base, [*r, *g, *b].map(f32::from), alpha);
            }
        }
        palette.indexed(&frame)
    };
    let mut done = 0;
    while done < count {
        let batch = cores.min(count - done);
        for buffer in on_every_core(batch, done, &indexed)? {
            encoder
                .write_frame(&gif::Frame {
                    delay: (FRAME_MS / 10) as u16,
                    width: u16::try_from(columns).ok()?,
                    height: u16::try_from(rows).ok()?,
                    buffer: buffer.into(),
                    ..gif::Frame::default()
                })
                .ok()?;
        }
        done += batch;
    }
    drop(encoder);
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_frame_is_the_one_before_the_first() {
        assert_eq!(loop_blend(0), None);
        assert_eq!(loop_blend(FRAMES - LOOP_BLEND - 1), None);
        assert_eq!(loop_blend(FRAMES - 1), Some((LOOP_BLEND - 1, 1.)));
    }

    #[test]
    fn a_few_colors_keep_their_exact_values() {
        let mut frame = RgbaImage::from_pixel(8, 8, Rgba([250, 10, 20, 255]));
        for x in 0..4 {
            for y in 0..8 {
                frame.put_pixel(x, y, Rgba([10, 200, 90, 255]));
            }
        }
        let palette = Palette::build([&frame].into_iter()).expect("a palette");
        assert_eq!(palette.colors.len(), 2);
        let colors: Vec<_> = palette
            .indexed(&frame)
            .into_iter()
            .filter_map(|index| palette.colors.get(usize::from(index)).copied())
            .collect();
        assert_eq!(colors.first(), Some(&[10, 200, 90]));
        assert_eq!(colors.last(), Some(&[250, 10, 20]));
    }

    #[test]
    fn many_colors_never_pass_the_palette_size() {
        let frame = RgbaImage::from_fn(256, 256, |x, y| {
            Rgba([x as u8, y as u8, (x ^ y) as u8, 255])
        });
        let palette = Palette::build([&frame].into_iter()).expect("a palette");
        assert_eq!(palette.colors.len(), PALETTE);
    }
}
