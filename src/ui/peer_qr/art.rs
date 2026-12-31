//! The box's pictures, made off the UI thread and kept while it is open:
//! the backdrop gradient, the code in its ink and a still of each picked
//! emoji. Each is derived from the box state; the cache only saves making
//! it again. [`QiroApp::qr_prepare_art`] starts the work when the box or
//! what it shows changes; drawing only looks pictures up.
#![deny(clippy::indexing_slicing)]

use super::super::app::QiroApp;
use super::code_view::{Before, Code, millis};
use super::qr_path::{QrGrid, qr_svg};
use gpui_kit::*;
use qiro::peer_qr::appearance::{
    GRADIENT_RADIUS_TO_CARD, GRADIENT_STEPS, PeerQrColors, gradient_stops,
};
use qiro::peer_qr::color::Rgb;
use qiro::peer_qr::layout::{CARD_WIDTH, card_layout};
use qiro::peer_qr::motion::{Wave, mix_colors};
use smallvec::SmallVec;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

/// The gradient is smooth, so it is made at half the logical size and
/// drawn scaled up.
const BACKDROP_SCALE: f64 = 0.5;
/// The code is made at three pixels per point: sharp at 2× and when the
/// card grows on a wide box.
const CODE_SCALE: f64 = 3.;
/// One emoji still, in pixels.
const STILL_PIXELS: u32 = 160;

/// The gradient's radius in points: everything past it is the edge color.
pub(super) fn backdrop_radius() -> f64 {
    f64::from(GRADIENT_RADIUS_TO_CARD) * CARD_WIDTH
}

pub(super) enum Slot<T = Arc<RenderImage>> {
    /// Being made off the UI thread; dropping the slot cancels the work.
    Loading {
        _job: Task<()>,
    },
    Ready {
        image: T,
        /// When it came up, or came back up.
        at: Instant,
    },
    Failed,
}

impl<T: Clone> Slot<T> {
    pub(super) fn ready(&self) -> Option<(T, Instant)> {
        match self {
            Slot::Ready { image, at } => Some((image.clone(), *at)),
            Slot::Loading { .. } | Slot::Failed => None,
        }
    }
}

/// A code's picture and the modules it shows.
type CodeArt = (Arc<RenderImage>, Arc<QrGrid>);

/// The open box's pictures, newest last.
#[derive(Default)]
pub(super) struct Art {
    backdrops: Vec<((Rgb, Rgb), Slot)>,
    codes: Vec<((String, Rgb), Slot<CodeArt>)>,
    /// When the box got its first code.
    began: Option<Instant>,
    stills: HashMap<String, Slot>,
}

/// Keep the shown picture and the one it replaces.
const KEEP: usize = 2;

fn trim<K, T: Clone>(list: &mut Vec<(K, Slot<T>)>, picture: impl Fn(T) -> Arc<RenderImage>) {
    while list.len() > KEEP {
        let (_, slot) = list.remove(0);
        if let Some((made, _)) = slot.ready() {
            super::super::image_budget::retire_all([picture(made)]);
        }
    }
}

/// Whether `key` is in `list`. One that comes back up moves to the end, as
/// if just made, so it takes over from the last one shown.
fn bring_up<K: PartialEq, T>(list: &mut Vec<(K, Slot<T>)>, key: &K) -> bool {
    let Some(index) = list.iter().position(|(k, _)| k == key) else {
        return false;
    };
    if index + 1 < list.len() {
        let (key, mut slot) = list.remove(index);
        if let Slot::Ready { at, .. } = &mut slot {
            *at = Instant::now();
        }
        list.push((key, slot));
    }
    true
}

impl Art {
    /// Drop everything (the box closed).
    pub(super) fn clear(&mut self) {
        let images = self
            .backdrops
            .drain(..)
            .filter_map(|(_, slot)| slot.ready().map(|(image, _)| image))
            .chain(
                self.codes
                    .drain(..)
                    .filter_map(|(_, slot)| slot.ready().map(|((image, _), _)| image)),
            )
            .collect::<Vec<_>>();
        self.began = None;
        super::super::image_budget::retire_all(images);
        // Only the stills Qiro drew are here; a set's sprites stay in its atlas.
        let stills = std::mem::take(&mut self.stills);
        super::super::image_budget::retire_all(
            stills
                .into_values()
                .filter_map(|slot| slot.ready().map(|(image, _)| image)),
        );
    }

    /// The still of `emoji`, when made, for the saved image.
    pub(super) fn still(&self, emoji: &str) -> Option<Arc<RenderImage>> {
        self.stills
            .get(emoji)
            .and_then(|slot| slot.ready())
            .map(|(image, _)| image)
    }
}

/// `image` wrapped for GPUI, which wants BGRA.
fn render_image(mut image: image::RgbaImage) -> Arc<RenderImage> {
    for pixel in image.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Arc::new(RenderImage::new(SmallVec::from_buf([image::Frame::new(
        image,
    )])))
}

/// The radial gradient around its center, `2 × radius` across (tdesktop
/// `PaintAppearanceGradient`: OKLab stops mixed linearly between).
fn backdrop_pixels(center: Rgb, edge: Rgb) -> image::RgbaImage {
    let radius = backdrop_radius() * BACKDROP_SCALE;
    let side = (2. * radius).ceil().max(1.) as u32;
    let stops = gradient_stops(center, edge);
    let channel = |rgb: Rgb, shift: u32| f64::from((rgb.to_hex() >> shift) & 0xFF);
    image::RgbaImage::from_fn(side, side, |x, y| {
        let dx = f64::from(x) + 0.5 - radius;
        let dy = f64::from(y) + 0.5 - radius;
        let t = ((dx * dx + dy * dy).sqrt() / radius).clamp(0., 1.) * GRADIENT_STEPS as f64;
        let index = (t.floor() as usize).min(GRADIENT_STEPS.saturating_sub(1));
        let fraction = t - index as f64;
        let from = stops.get(index).copied().unwrap_or(edge);
        let till = stops.get(index + 1).copied().unwrap_or(edge);
        let mix = |shift| {
            let a = channel(from, shift);
            (a + (channel(till, shift) - a) * fraction)
                .round()
                .clamp(0., 255.) as u8
        };
        image::Rgba([mix(16), mix(8), mix(0), 255])
    })
}

/// A system-font emoji drawn through the SVG renderer's emoji fallback.
fn emoji_svg(emoji: &str) -> String {
    let escaped = emoji
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64"><text x="32" y="53" font-size="54" text-anchor="middle">{escaped}</text></svg>"#
    )
}

fn rasterize(
    renderer: &SvgRenderer,
    svg: &str,
    width: u32,
    height: u32,
) -> Option<Arc<RenderImage>> {
    let parsed = renderer.parse_svg(svg.as_bytes()).ok()?;
    let size = size(
        DevicePixels(i32::try_from(width).ok()?),
        DevicePixels(i32::try_from(height).ok()?),
    );
    renderer
        .render_parsed(&parsed, SvgSize::ExactSize(size))
        .ok()
}

/// The place of what to draw for `key`: its own picture, or the last one
/// made while it is on its way. `None` when it failed.
fn shown_index<K: PartialEq, T>(list: &[(K, Slot<T>)], key: &K) -> Option<usize> {
    let ready = |slot: &Slot<T>| matches!(slot, Slot::Ready { .. });
    match list.iter().position(|(k, _)| k == key) {
        Some(index) if list.get(index).is_some_and(|(_, slot)| ready(slot)) => Some(index),
        Some(index)
            if list
                .get(index)
                .is_some_and(|(_, slot)| matches!(slot, Slot::Failed)) =>
        {
            None
        }
        _ => list.iter().rposition(|(_, slot)| ready(slot)),
    }
}

/// One frame of the backdrop.
pub(super) struct Backdrop {
    pub(super) image: Option<Arc<RenderImage>>,
    /// The one it spreads over, the wave, and how old that is.
    pub(super) before: Option<(Arc<RenderImage>, Wave, f64)>,
    /// The colors drawn over it.
    pub(super) colors: PeerQrColors,
}

impl QiroApp {
    /// Start making what the open box draws and has not got yet: its
    /// backdrop, its code and the stills of the picked emoji.
    pub(super) fn qr_prepare_art(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.qr_view() else {
            return;
        };
        self.ensure_qr_backdrop(view.appearance.center, view.appearance.edge, cx);
        if let Some(shown) = &view.shown {
            let side = card_layout(CARD_WIDTH, view.peer_box()).qr.width;
            self.ensure_qr_code(&shown.link, view.colors.ink, side, cx);
        }
        let emoji: Vec<String> = self
            .peer_qr
            .open
            .as_ref()
            .map(|open| {
                let previous = open
                    .swap
                    .iter()
                    .flat_map(|swap| swap.previous.iter().cloned());
                let picks: Vec<_> = open.state.emoji().iter().cloned().chain(previous).collect();
                super::plain_picks(&picks)
            })
            .unwrap_or_default();
        for emoji in emoji {
            self.ensure_qr_still(&emoji, cx);
        }
    }

    fn ensure_qr_backdrop(&mut self, center: Rgb, edge: Rgb, cx: &mut Context<Self>) {
        let key = (center, edge);
        let art = &mut self.peer_qr.art;
        if bring_up(&mut art.backdrops, &key) {
            return;
        }
        let job = self.run_off_ui_held(
            move || render_image(backdrop_pixels(center, edge)),
            move |this, image, cx| {
                let art = &mut this.peer_qr.art;
                if let Some((_, slot)) = art.backdrops.iter_mut().find(|(k, _)| *k == key) {
                    *slot = Slot::Ready {
                        image,
                        at: Instant::now(),
                    };
                    trim(&mut art.backdrops, |image| image);
                }
                cx.notify();
            },
            cx,
        );
        self.peer_qr
            .art
            .backdrops
            .push((key, Slot::Loading { _job: job }));
    }

    fn ensure_qr_code(&mut self, link: &str, ink: Rgb, side: f64, cx: &mut Context<Self>) {
        let key = (link.to_string(), ink);
        let art = &mut self.peer_qr.art;
        if bring_up(&mut art.codes, &key) {
            return;
        }
        let renderer = cx.svg_renderer();
        let link = link.to_string();
        let pixels = (side * CODE_SCALE).round().max(1.) as u32;
        let wanted = key.clone();
        let job = self.run_off_ui_held(
            move || {
                let grid = QrGrid::encode(&link)?;
                let svg = qr_svg(&grid, side, ink.to_hex());
                let image = rasterize(&renderer, &svg, pixels, pixels)?;
                Some((image, Arc::new(grid)))
            },
            move |this, image, cx| {
                let art = &mut this.peer_qr.art;
                if let Some((_, slot)) = art.codes.iter_mut().find(|(k, _)| *k == key) {
                    *slot = match image {
                        Some(image) => Slot::Ready {
                            image,
                            at: Instant::now(),
                        },
                        None => Slot::Failed,
                    };
                    trim(&mut art.codes, |(image, _)| image);
                    art.began.get_or_insert_with(Instant::now);
                }
                cx.notify();
            },
            cx,
        );
        self.peer_qr
            .art
            .codes
            .push((wanted, Slot::Loading { _job: job }));
    }

    fn ensure_qr_still(&mut self, emoji: &str, cx: &mut Context<Self>) {
        if super::super::emoji_sprites::sprite(emoji).is_some()
            || self.peer_qr.art.stills.contains_key(emoji)
        {
            return;
        }
        let renderer = cx.svg_renderer();
        let svg = emoji_svg(emoji);
        let key = emoji.to_string();
        let job = self.run_off_ui_held(
            move || rasterize(&renderer, &svg, STILL_PIXELS, STILL_PIXELS),
            move |this, image, cx| {
                if let Some(slot) = this.peer_qr.art.stills.get_mut(&key) {
                    *slot = match image {
                        Some(image) => Slot::Ready {
                            image,
                            at: Instant::now(),
                        },
                        None => Slot::Failed,
                    };
                }
                cx.notify();
            },
            cx,
        );
        self.peer_qr
            .art
            .stills
            .insert(emoji.to_string(), Slot::Loading { _job: job });
    }

    /// The backdrop now: the one for `(center, edge)`, or the one it
    /// replaces until it is made. A new one spreads from the card over
    /// `farthest` points.
    pub(super) fn qr_backdrop_frame(
        &self,
        center: Rgb,
        edge: Rgb,
        farthest: f64,
        now: Instant,
        animate: bool,
    ) -> Backdrop {
        let list = &self.peer_qr.art.backdrops;
        let shown = shown_index(list, &(center, edge));
        let entry = |index: usize| {
            let ((center, edge), slot) = list.get(index)?;
            let (image, at) = slot.ready()?;
            Some((image, at, PeerQrColors::compute(*center, *edge)))
        };
        let Some((image, at, colors)) = shown.and_then(entry) else {
            return Backdrop {
                image: None,
                before: None,
                colors: PeerQrColors::compute(center, edge),
            };
        };
        let wave = Wave::at(millis(at, now), farthest).filter(|_| animate);
        let before = shown
            .and_then(|index| (0..index).rev().find_map(entry))
            .zip(wave);
        Backdrop {
            image: Some(image),
            colors: before.as_ref().map_or(colors, |((_, _, from), wave)| {
                mix_colors(from, &colors, wave.blend)
            }),
            before: before.map(|((image, _, _), wave)| (image, wave, millis(at, now))),
        }
    }

    /// The code for `link` in `ink`, or the one it replaces while the new
    /// one is made. A code that failed draws nothing: the old one is
    /// another link's, and Copy and Share carry the new link.
    pub(super) fn qr_code(&self, link: &str, ink: Rgb) -> Option<Code> {
        let codes = &self.peer_qr.art.codes;
        let index = shown_index(codes, &(link.to_string(), ink))?;
        let ((link, _), slot) = codes.get(index)?;
        let ((image, grid), shown) = slot.ready()?;
        let before = codes
            .iter()
            .take(index)
            .rev()
            .find_map(|((old, _), slot)| slot.ready().map(|(made, _)| (old, made)));
        Some(Code {
            image,
            grid,
            shown,
            began: self.peer_qr.art.began?,
            before: match before {
                None => Before::Nothing,
                Some((old, (image, _))) if old == link => Before::Ink(image),
                Some((_, (image, grid))) => Before::Link(image, grid),
            },
        })
    }

    /// The picture of `emoji` in the pattern: the emoji set's sprite, or
    /// the system glyph once drawn.
    pub(super) fn qr_emoji_still(&self, emoji: &str) -> Option<Arc<RenderImage>> {
        super::super::emoji_sprites::sprite(emoji).or_else(|| self.peer_qr.art.still(emoji))
    }
}

#[cfg(test)]
mod tests {
    use super::{Rgb, backdrop_pixels};

    #[test]
    fn the_gradient_runs_from_center_to_edge() {
        let center = Rgb::hex(0xFF_0000);
        let edge = Rgb::hex(0x00_00FF);
        let image = backdrop_pixels(center, edge);
        let side = image.width();
        let middle = image.get_pixel(side / 2, side / 2);
        let corner = image.get_pixel(0, 0);
        assert!(middle[0] > 240 && middle[2] < 20, "{middle:?}");
        assert_eq!(corner.0, [0, 0, 255, 255]);
    }
}
