// The particles follow mokaGram's `shaders/thanos_*` (GPLv3).
//! The dust itself: a deleted message's row, read back as it was painted,
//! cut into specks that each carry their own piece of the picture.
//!
//! Where a speck is depends on the time alone, so nothing is stepped from
//! frame to frame. The specks are drawn into one picture per frame: as
//! quads of their own they would be a hundred thousand primitives.
#![deny(clippy::indexing_slicing)]

use super::*;
use image::{Rgba, RgbaImage};
use std::cell::{Cell, OnceCell};
use std::ops::Range;

/// A speck per point of the row, and at most this many.
const MAX_SPECKS: f32 = 120_000.;
/// Everything runs this much faster than the clock.
const SPEED: f32 = 1.65;
/// The effect is over at this phase, [`DUST_LIFE`] seconds in.
const LAST_PHASE: f32 = 6.;
/// The phase by which the front has crossed the row, and its soft edge as a
/// share of the row's width.
const FRONT: f32 = 0.8;
const EDGE: f32 = 0.8;
/// Upward pull, in points per squared unit of phase.
const LIFT: f32 = 80.;

/// One speck: where its piece of the row is, and how it flies.
struct Speck {
    x: f32,
    y: f32,
    vx: f32,
    /// Upwards.
    vy: f32,
    life: f32,
}

/// A row cut into specks.
pub(super) struct Cloud {
    /// What the row looked like, premultiplied, `scale` pixels to a point.
    picture: RgbaImage,
    scale: f32,
    area: Bounds<Pixels>,
    cell: (f32, f32),
    specks: Vec<Speck>,
}

/// What a ghost's dust is made of, once its row has been read back.
pub(super) enum Made {
    Drift(Cloud),
    Pulled(Vec<black_hole::Grain>),
}

/// What a row painted: its bounds and the paint marks around it, in the
/// frame it was painted in.
struct Painting {
    frame: u64,
    marks: Range<usize>,
    bounds: Bounds<Pixels>,
}

/// A crumbling ghost's dust: made in the frame that first paints its row
/// after the message is gone.
#[derive(Default)]
pub(super) struct Dust {
    painted: Cell<Option<Painting>>,
    made: OnceCell<Made>,
}

impl Dust {
    pub(super) fn is_made(&self) -> bool {
        self.made.get().is_some()
    }

    pub(super) fn cloud(&self) -> Option<&Cloud> {
        match self.made.get()? {
            Made::Drift(cloud) => Some(cloud),
            Made::Pulled(_) => None,
        }
    }

    pub(super) fn grains(&self) -> Option<&[black_hole::Grain]> {
        match self.made.get()? {
            Made::Pulled(grains) => Some(grains),
            Made::Drift(_) => None,
        }
    }
}

/// A ghost's share of the frame's dust.
pub(super) struct Flying {
    pub(super) t: f32,
    pub(super) seed: u64,
    pub(super) leaving: Leaving,
    pub(super) palette: Rc<Palette>,
    pub(super) dust: Rc<Dust>,
}

/// Read back the rows this frame painted for ghosts that have no dust yet.
pub(super) fn make(flying: &[Flying], window: &Window) {
    let frame = window.frame_number();
    let fresh: Vec<(&Flying, Painting)> = flying
        .iter()
        .filter(|ghost| !ghost.dust.is_made())
        .filter_map(|ghost| Some((ghost, ghost.dust.painted.take()?)))
        .filter(|(_, painting)| painting.frame == frame)
        .collect();
    if fresh.is_empty() {
        return;
    }
    let marks: Vec<Range<usize>> = fresh.iter().map(|(_, p)| p.marks.clone()).collect();
    // No readback (an HDR window): the dust is drawn from the palette.
    let shot = window.capture_painted(&marks).ok();
    let scale = window.scale_factor();
    let pulled = fresh
        .iter()
        .filter(|(ghost, _)| ghost.leaving == Leaving::Pulled)
        .count();
    for (ghost, painting) in fresh {
        let area = painting.bounds;
        let picture = shot
            .as_ref()
            .map(|shot| cut(shot, area, scale))
            .filter(|picture| picture.pixels().any(|pixel| pixel.0[3] > 0))
            .unwrap_or_else(|| ghost.palette.picture(area, scale));
        let made = match ghost.leaving {
            Leaving::Drift => Made::Drift(Cloud::new(picture, area, scale, ghost.seed, MAX_SPECKS)),
            Leaving::Pulled => {
                let (picture, area) = trim(&picture, area, scale);
                let cloud =
                    Cloud::new(picture, area, scale, ghost.seed, black_hole::budget(pulled));
                Made::Pulled(cloud.grains(ghost.seed))
            }
        };
        // Filled once: a ghost that has its dust was left out above.
        let _ = ghost.dust.made.set(made);
    }
}

/// The part of the window's picture under `area`; what lies outside the
/// window stays clear.
fn cut(shot: &RgbaImage, area: Bounds<Pixels>, scale: f32) -> RgbaImage {
    let (width, height) = pixels(area.size, scale);
    let left = (area.left() / px(1.) * scale).round() as i64;
    let top = (area.top() / px(1.) * scale).round() as i64;
    let mut picture = RgbaImage::new(width, height);
    image::imageops::replace(&mut picture, shot, -left, -top);
    picture
}

/// A size in whole device pixels, never more than a row could have.
fn pixels(size: Size<Pixels>, scale: f32) -> (u32, u32) {
    let side = |length: Pixels| (length / px(1.) * scale).ceil().clamp(1., 16_384.) as u32;
    (side(size.width), side(size.height))
}

/// `picture` and its `area` without the clear margins.
fn trim(picture: &RgbaImage, area: Bounds<Pixels>, scale: f32) -> (RgbaImage, Bounds<Pixels>) {
    let mut seen: Option<(u32, u32, u32, u32)> = None;
    for (x, y, pixel) in picture.enumerate_pixels() {
        if pixel.0[3] > 0 {
            let (l, t, r, b) = seen.unwrap_or((x, y, x, y));
            seen = Some((l.min(x), t.min(y), r.max(x), b.max(y)));
        }
    }
    let Some((left, top, right, bottom)) = seen else {
        return (picture.clone(), area);
    };
    let (width, height) = (right - left + 1, bottom - top + 1);
    let points = |pixels: u32| px(pixels as f32 / scale);
    (
        image::imageops::crop_imm(picture, left, top, width, height).to_image(),
        Bounds::new(
            area.origin + point(points(left), points(top)),
            size(points(width), points(height)),
        ),
    )
}

/// How far the effect has run `t` seconds in. It starts at the clock's pace
/// and speeds up past phase 1.
fn phase(t: f32) -> f32 {
    const STEP: f32 = 1. / 240.;
    let (mut phase, mut left) = (0f32, t);
    while left > 0. && phase < LAST_PHASE {
        let late = ((phase - 1.) / 2.5).clamp(0., 1.);
        let smoother = late * late * late * (late * (late * 6. - 15.) + 10.);
        phase += left.min(STEP) * (1. + 1.2 * smoother) * SPEED;
        left -= STEP;
    }
    phase
}

/// How long the specks of a column (`0..1` across the row) have been flying:
/// the front lets go of a column over [`EDGE`] of the row's width.
fn flown(column: f32, phase: f32) -> f32 {
    let per_width = FRONT / (1. + EDGE);
    let since = phase - column * per_width;
    let letting_go = EDGE * per_width;
    if since <= 0. {
        0.
    } else if since < letting_go {
        since * since / (2. * letting_go)
    } else {
        since - letting_go / 2.
    }
}

/// How big and how opaque every speck is at `phase`.
fn shrink(phase: f32) -> f32 {
    (1. - ((phase - 0.9) / 5.1).clamp(0., 1.)).powi(3)
}

/// A speck placed for a frame, in device pixels.
struct Placed {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    alpha: f32,
    /// Its piece of the picture starts here.
    from: (f32, f32),
}

impl Cloud {
    fn new(picture: RgbaImage, area: Bounds<Pixels>, scale: f32, seed: u64, most: f32) -> Self {
        let width = (area.size.width / px(1.)).max(1.);
        let height = (area.size.height / px(1.)).max(1.);
        // Finer than a point only costs; coarser where the row is big.
        let side = (width * height / most).sqrt().max(1.);
        let (cols, rows) = ((width / side).ceil(), (height / side).ceil());
        let cell = (width / cols, height / rows);
        let mut random = Random::new(seed);
        let mut specks = Vec::new();
        for row in 0..rows as u32 {
            for col in 0..cols as u32 {
                let (x, y) = (col as f32 * cell.0, row as f32 * cell.1);
                let direction = random.next() * std::f32::consts::TAU;
                let speed = (0.1 + random.next() * 0.1) * 320.;
                let life = 1.5 + random.next() * 1.5;
                let middle = (x + cell.0 / 2., y + cell.1 / 2.);
                let clear = picture
                    .get_pixel_checked((middle.0 * scale) as u32, (middle.1 * scale) as u32)
                    .is_none_or(|pixel| pixel.0[3] == 0);
                if clear {
                    continue;
                }
                specks.push(Speck {
                    x,
                    y,
                    vx: direction.cos() * speed,
                    vy: direction.sin() * speed,
                    life,
                });
            }
        }
        Self {
            picture,
            scale,
            area,
            cell,
            specks,
        }
    }

    /// The same specks for the black hole, each in the one colour at its
    /// middle.
    fn grains(&self, seed: u64) -> Vec<black_hole::Grain> {
        let mut random = Random::new(seed);
        let width = (self.area.size.width / px(1.)).max(1.);
        self.specks
            .iter()
            .filter_map(|speck| {
                let pixel = self.picture.get_pixel_checked(
                    ((speck.x + self.cell.0 / 2.) * self.scale) as u32,
                    ((speck.y + self.cell.1 / 2.) * self.scale) as u32,
                )?;
                let [r, g, b, a] = straight(*pixel).0.map(u32::from);
                Some(black_hole::Grain {
                    x: self.area.left() / px(1.) + speck.x,
                    y: self.area.top() / px(1.) + speck.y,
                    size: self.cell.0.max(self.cell.1),
                    release: speck.x / width * black_hole::SWEEP + random.next() * 0.06,
                    color: Hsla::from(rgba((r << 24) | (g << 16) | (b << 8) | a)),
                })
            })
            .collect()
    }

    fn place(&self, t: f32, scale: f32, placed: &mut Vec<Placed>) {
        let phase = phase(t);
        let size = shrink(phase);
        if size <= 0. {
            return;
        }
        let width = (self.area.size.width / px(1.)).max(1.);
        let (left, top) = (self.area.left() / px(1.), self.area.top() / px(1.));
        let (cell_width, cell_height) = self.cell;
        // A speck shrinks towards its own middle.
        let inset = (1. - size) / 2.;
        placed.extend(self.specks.iter().filter_map(|speck| {
            let flown = flown(speck.x / width, phase);
            let alpha = ((speck.life - 0.6 * flown) / 0.6).clamp(0., 1.) * size;
            let risen = speck.vy * flown + LIFT / 2. * flown * flown;
            (alpha > 0.).then_some(Placed {
                left: (left + speck.x + speck.vx * flown + inset * cell_width) * scale,
                top: (top + speck.y - risen + inset * cell_height) * scale,
                width: cell_width * size * scale,
                height: cell_height * size * scale,
                alpha,
                from: (speck.x * self.scale, speck.y * self.scale),
            })
        }));
    }
}

/// Draw the clouds over `pane`, each `t` seconds in.
pub(super) fn paint(pane: Bounds<Pixels>, clouds: &[(f32, &Cloud)], window: &mut Window) {
    let scale = window.scale_factor();
    let mut flying = Vec::with_capacity(clouds.len());
    for (t, cloud) in clouds {
        let mut placed = Vec::with_capacity(cloud.specks.len());
        cloud.place(*t, scale, &mut placed);
        flying.push((*cloud, placed));
    }
    let Some(mut frame) = Frame::around(pane, scale, flying.iter().flat_map(|(_, p)| p)) else {
        return;
    };
    for (cloud, placed) in &flying {
        for speck in placed {
            frame.draw(cloud, speck);
        }
    }
    let (left, top) = (frame.left as f32 / scale, frame.top as f32 / scale);
    let (width, height) = frame.picture.dimensions();
    let bounds = Bounds::new(
        point(px(left), px(top)),
        size(px(width as f32 / scale), px(height as f32 / scale)),
    );
    let image = std::sync::Arc::new(frame.into_image());
    let painted = window.paint_image(bounds, bounds, Corners::default(), image.clone(), 0, false);
    if let Err(error) = painted {
        eprintln!("qiro: vanish: the dust was not drawn: {error:#}");
    }
    // The next frame draws its own.
    crate::ui::image_budget::retire_all([image]);
}

/// The picture one frame of dust is drawn into, premultiplied.
struct Frame {
    left: i32,
    top: i32,
    picture: RgbaImage,
}

impl Frame {
    /// As big as the specks reach, within the pane.
    fn around<'a>(
        pane: Bounds<Pixels>,
        scale: f32,
        specks: impl Iterator<Item = &'a Placed>,
    ) -> Option<Self> {
        let (mut left, mut top) = (f32::MAX, f32::MAX);
        let (mut right, mut bottom) = (f32::MIN, f32::MIN);
        for speck in specks {
            left = left.min(speck.left);
            top = top.min(speck.top);
            right = right.max(speck.left + speck.width);
            bottom = bottom.max(speck.top + speck.height);
        }
        let left = left.max(pane.left() / px(1.) * scale).floor();
        let top = top.max(pane.top() / px(1.) * scale).floor();
        let right = right.min(pane.right() / px(1.) * scale).ceil();
        let bottom = bottom.min(pane.bottom() / px(1.) * scale).ceil();
        if right <= left || bottom <= top {
            return None;
        }
        let side = |from: f32, to: f32| (to - from).min(16_384.) as u32;
        Some(Self {
            left: left as i32,
            top: top as i32,
            picture: RgbaImage::new(side(left, right), side(top, bottom)),
        })
    }

    /// Every pixel whose middle the speck covers, as a GPU would fill it.
    fn draw(&mut self, cloud: &Cloud, speck: &Placed) {
        let (x, y) = (speck.left - self.left as f32, speck.top - self.top as f32);
        let (width, height) = self.picture.dimensions();
        let covered = |from: f32, length: f32, most: u32| {
            let first = (from - 0.5).ceil().max(0.) as u32;
            let end = (from + length - 0.5).ceil().max(0.) as u32;
            first..end.min(most)
        };
        let piece = (cloud.cell.0 * cloud.scale, cloud.cell.1 * cloud.scale);
        for to_y in covered(y, speck.height, height) {
            let down = (to_y as f32 + 0.5 - y) / speck.height;
            let from_y = (speck.from.1 + down * piece.1) as u32;
            for to_x in covered(x, speck.width, width) {
                let along = (to_x as f32 + 0.5 - x) / speck.width;
                let from_x = (speck.from.0 + along * piece.0) as u32;
                let (Some(from), Some(to)) = (
                    cloud.picture.get_pixel_checked(from_x, from_y),
                    self.picture.get_pixel_mut_checked(to_x, to_y),
                ) else {
                    continue;
                };
                let keep = 1. - f32::from(from.0[3]) / 255. * speck.alpha;
                for (to, from) in to.0.iter_mut().zip(from.0) {
                    *to = (f32::from(from) * speck.alpha + f32::from(*to) * keep + 0.5) as u8;
                }
            }
        }
    }

    /// GPUI's pictures are BGRA, not premultiplied.
    fn into_image(mut self) -> RenderImage {
        for pixel in self.picture.pixels_mut() {
            if pixel.0[3] > 0 {
                let [r, g, b, a] = straight(*pixel).0;
                *pixel = Rgba([b, g, r, a]);
            }
        }
        RenderImage::new([image::Frame::new(self.picture)])
    }
}

fn straight(pixel: Rgba<u8>) -> Rgba<u8> {
    let [r, g, b, a] = pixel.0;
    let alpha = u32::from(a).max(1);
    let back = |channel: u8| ((u32::from(channel) * 255 + alpha / 2) / alpha).min(255) as u8;
    Rgba([back(r), back(g), back(b), a])
}

/// A ghost's whole row, for the one frame its dust is made from.
pub(super) struct Recorded {
    pub(super) child: AnyElement,
    pub(super) dust: Rc<Dust>,
}

impl Element for Recorded {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let child = self.child.request_layout(window, cx);
        let style = Style {
            size: size(relative(1.).into(), auto()),
            ..Style::default()
        };
        (window.request_layout(style, [child], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let start = window.paint_mark();
        self.child.paint(window, cx);
        self.dust.painted.set(Some(Painting {
            frame: window.frame_number(),
            marks: start..window.paint_mark(),
            bounds,
        }));
    }
}

/// What the dust is coloured like where the row can't be read back: the
/// bubble's fill, specks of its text, a photo's preview.
pub(super) struct Palette {
    pub(super) fill: Hsla,
    pub(super) text: Hsla,
    /// A photo's preview: it fills the bubble's width from the top.
    pub(super) photo: Option<RgbaImage>,
    /// The bubble within its row; `None` for a row without one.
    pub(super) bubble: Option<Bounds<Pixels>>,
}

impl Palette {
    /// The row drawn roughly, premultiplied. Clear when it has no bubble.
    fn picture(&self, area: Bounds<Pixels>, scale: f32) -> RgbaImage {
        let (width, height) = pixels(area.size, scale);
        let mut picture = RgbaImage::new(width, height);
        let Some(bubble) = self.bubble else {
            return picture;
        };
        let (left, top) = (bubble.left() / px(1.), bubble.top() / px(1.));
        let (width, height) = (bubble.size.width / px(1.), bubble.size.height / px(1.));
        let radius = BUBBLE_RADIUS.min(height / 2.).min(width / 2.);
        let photo = self
            .photo
            .as_ref()
            .filter(|photo| photo.width() > 0 && photo.height() > 0 && width > 0.);
        let photo_height = photo.map_or(0., |photo| {
            (width * photo.height() as f32 / photo.width() as f32).min(height)
        });
        let [fill, text] = [self.fill, self.text].map(|color| {
            let bytes = u32::from(gpui_kit::Rgba::from(color)).to_be_bytes();
            premultiplied(Rgba(bytes))
        });
        let mut random = Random::new(1);
        for (x, y, pixel) in picture.enumerate_pixels_mut() {
            let (x, y) = (x as f32 / scale - left, y as f32 / scale - top);
            let inside = x >= 0. && y >= 0. && x < width && y < height;
            let dx = (radius - x).max(x - (width - radius)).max(0.);
            let dy = (radius - y).max(y - (height - radius)).max(0.);
            if !inside || dx * dx + dy * dy > radius * radius {
                continue;
            }
            let from_photo = photo.filter(|_| y < photo_height).and_then(|photo| {
                photo.get_pixel_checked(
                    (x / width * photo.width() as f32) as u32,
                    (y / photo_height * photo.height() as f32) as u32,
                )
            });
            let padded = x > 8. && x < width - 8. && y > 6. && y < height - 6.;
            *pixel = match from_photo {
                Some(photo) => premultiplied(*photo),
                None if padded && random.next() < 0.16 => text,
                None => fill,
            };
        }
        picture
    }
}

fn premultiplied(pixel: Rgba<u8>) -> Rgba<u8> {
    let [r, g, b, a] = pixel.0;
    let under = |channel: u8| (u32::from(channel) * u32::from(a) / 255) as u8;
    Rgba([under(r), under(g), under(b), a])
}

#[cfg(test)]
mod tests {
    // Not `super::*`: it brings gpui's `test` macro over the plain one.
    use super::super::DUST_LIFE;
    use super::{
        Cloud, Frame, LAST_PHASE, MAX_SPECKS, Palette, Placed, flown, phase, shrink, trim,
    };
    use gpui_kit::{Bounds, Pixels, hsla, point, px, size, white};
    use image::{Rgba, RgbaImage};

    fn area(width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(10.), px(20.)), size(px(width), px(height)))
    }

    /// Two colours side by side, so a speck that shows another's piece of
    /// the picture is seen.
    fn picture(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, y| {
            Rgba([(x % 251) as u8, (y % 251) as u8, 90, 255])
        })
    }

    fn drawn(cloud: &Cloud, t: f32, scale: f32) -> Option<Frame> {
        let mut placed: Vec<Placed> = Vec::new();
        cloud.place(t, scale, &mut placed);
        let pane = Bounds::new(point(px(0.), px(0.)), size(px(2000.), px(2000.)));
        let mut frame = Frame::around(pane, scale, placed.iter())?;
        for speck in &placed {
            frame.draw(cloud, speck);
        }
        Some(frame)
    }

    #[test]
    fn the_dust_starts_as_the_very_picture_of_the_row() {
        for scale in [1., 2.] {
            let picture = picture((60. * scale) as u32, (40. * scale) as u32);
            let cloud = Cloud::new(picture.clone(), area(60., 40.), scale, 7, MAX_SPECKS);
            let frame = drawn(&cloud, 0., scale).unwrap();
            assert_eq!(
                (frame.left, frame.top),
                ((10. * scale) as i32, (20. * scale) as i32)
            );
            assert!(frame.picture == picture, "scale {scale}");
        }
    }

    #[test]
    fn it_goes_left_to_right_rises_and_is_gone_by_the_end() {
        assert!(flown(0., 0.2) > 0. && flown(1., 0.2) == 0.);
        assert!(flown(1., 1.) > 0.);
        let cloud = Cloud::new(picture(60, 40), area(60., 40.), 1., 7, MAX_SPECKS);
        let height = |t: f32| {
            let mut placed: Vec<Placed> = Vec::new();
            cloud.place(t, 1., &mut placed);
            placed.iter().map(|speck| speck.top).sum::<f32>() / placed.len() as f32
        };
        let heights = [height(0.), height(0.6), height(1.2), height(1.8)];
        assert!(heights.is_sorted_by(|a, b| b < a), "{heights:?}");
        assert!(phase(DUST_LIFE) >= LAST_PHASE && shrink(LAST_PHASE) == 0.);
        assert!(drawn(&cloud, DUST_LIFE, 1.).is_none());
    }

    #[test]
    fn a_big_row_gets_coarser_specks_and_a_clear_one_none() {
        let cloud = Cloud::new(picture(1200, 900), area(1200., 900.), 1., 1, MAX_SPECKS);
        assert!(cloud.specks.len() as f32 <= MAX_SPECKS * 1.01);
        assert!(cloud.specks.len() as f32 > MAX_SPECKS * 0.9);
        let clear = Cloud::new(RgbaImage::new(60, 40), area(60., 40.), 1., 1, MAX_SPECKS);
        assert!(clear.specks.is_empty() && drawn(&clear, 0., 1.).is_none());
    }

    #[test]
    fn a_trimmed_picture_keeps_its_place() {
        let mut margins = RgbaImage::new(40, 20);
        margins.put_pixel(10, 4, Rgba([1, 2, 3, 255]));
        margins.put_pixel(29, 15, Rgba([1, 2, 3, 255]));
        let (trimmed, place) = trim(&margins, area(20., 10.), 2.);
        assert_eq!(trimmed.dimensions(), (20, 12));
        assert_eq!(place.origin, point(px(15.), px(22.)));
    }

    /// A zero-width or zero-height photo preview used to underflow and
    /// panic; a row with no bubble leaves nothing.
    #[test]
    fn the_rough_picture_covers_the_bubble_alone() {
        let palette = |photo, bubble| Palette {
            fill: hsla(0.6, 0.8, 0.5, 1.),
            text: white(),
            photo,
            bubble,
        };
        let bubble = Bounds::new(point(px(20.), px(0.)), size(px(60.), px(40.)));
        for (w, h) in [(0, 0), (0, 5), (5, 0), (5, 5)] {
            let drawn = palette(Some(RgbaImage::new(w, h)), Some(bubble));
            let drawn = drawn.picture(area(200., 40.), 1.);
            assert_eq!(drawn.dimensions(), (200, 40));
            assert_eq!(drawn.get_pixel(10, 20).0[3], 0);
        }
        let filled = palette(None, Some(bubble)).picture(area(200., 40.), 1.);
        assert_eq!(filled.get_pixel(50, 20).0[3], 255);
        assert_eq!(filled.get_pixel(20, 0).0[3], 0, "a rounded corner");
        let bare = palette(None, None).picture(area(200., 40.), 1.);
        assert!(bare.pixels().all(|pixel| pixel.0[3] == 0));
    }
}
