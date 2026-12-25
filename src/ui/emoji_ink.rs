//! Custom emoji that take the colour of the text around them (TDLib's
//! `needs_repainting`; Telegram Desktop `DocumentData::emojiUsesTextColor`).
//! Their files hold only a shape, usually black: drawn as they are they
//! vanish on a dark plate. A still takes the text colour of the place it is
//! drawn in; an animation is tinted by the player, so its caller names the
//! colour.
#![deny(clippy::indexing_slicing)]

use super::render_decode::{OffRender, made_or_start};
use gpui_kit::*;
use image::RgbaImage;
use qiro::sticker_playback::Tint;
use qiro::telegram::envelope::StickerItem;
use smallvec::SmallVec;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A file and the colour (RGBA) it is drawn in.
type Key = (PathBuf, [u8; 4]);

thread_local! {
    static CACHE: RefCell<OffRender<Key, Arc<RenderImage>>> =
        RefCell::new(OffRender::new(128, |image| super::image_budget::retire_all([image])));
}

fn bytes(ink: Hsla) -> [u8; 4] {
    let c = Rgba::from(ink);
    [c.r, c.g, c.b, c.a].map(|v| (v.clamp(0., 1.) * 255.).round() as u8)
}

/// How the player colours `item` among text in `ink`; `None` for an emoji
/// that keeps its own colours.
pub(super) fn tint(item: &StickerItem, ink: Hsla) -> Option<Tint> {
    let [r, g, b, _] = bytes(ink);
    item.needs_repainting.then_some(Tint::Fill([b, g, r]))
}

/// The picture of `item` from its local file, in the text colour around it
/// when it takes one.
pub(super) fn still(item: &StickerItem, path: PathBuf) -> ImageSource {
    still_in(item, path, None)
}

/// [`still`] in `ink` (`None`: the text colour where it is drawn).
pub(super) fn still_in(item: &StickerItem, path: PathBuf, ink: Option<Hsla>) -> ImageSource {
    if !item.needs_repainting {
        return path.into();
    }
    ImageSource::Custom(Arc::new(move |window, cx| {
        let ink = bytes(ink.unwrap_or_else(|| window.text_style().color));
        let file = path.clone();
        let make = move || inked(&file, ink);
        made_or_start(&CACHE, (path.clone(), ink), make, window, cx).map(Ok)
    }))
}

/// The plate a custom emoji's place holds until its picture is here: the
/// text colour, faint, as skeletons are.
pub(super) fn pending() -> ImageSource {
    ImageSource::Custom(Arc::new(|window, cx| {
        let ink = bytes(window.text_style().color.opacity(0.08));
        // No file has an empty path.
        let make = move || Some(rendered(plate(ink)));
        made_or_start(&CACHE, (PathBuf::new(), ink), make, window, cx).map(Ok)
    }))
}

/// A rounded square in `ink`, with air around it.
fn plate(ink: [u8; 4]) -> RgbaImage {
    const SIDE: u32 = 48;
    const AIR: f32 = 5.;
    const RADIUS: f32 = 12.;
    let half = SIDE as f32 / 2.;
    let mut picture = RgbaImage::from_fn(SIDE, SIDE, |x, y| {
        let past = |at: u32| ((at as f32 + 0.5 - half).abs() - (half - AIR - RADIUS)).max(0.);
        let inside = (RADIUS + 0.5 - past(x).hypot(past(y))).clamp(0., 1.);
        image::Rgba([0, 0, 0, (inside * 255.).round() as u8])
    });
    fill(&mut picture, ink);
    picture
}

fn rendered(picture: RgbaImage) -> Arc<RenderImage> {
    Arc::new(RenderImage::new(SmallVec::from_buf([image::Frame::new(
        picture,
    )])))
}

fn inked(path: &Path, ink: [u8; 4]) -> Option<Arc<RenderImage>> {
    let mut picture = image::open(path).ok()?.into_rgba8();
    fill(&mut picture, ink);
    Some(rendered(picture))
}

/// Every pixel in `ink`, its own alpha kept under the ink's. The result is
/// BGRA, as GPUI's sprites are.
fn fill(picture: &mut RgbaImage, [r, g, b, alpha]: [u8; 4]) {
    for pixel in picture.pixels_mut() {
        let own = u16::from(pixel.0[3]);
        pixel.0 = [b, g, r, (own * u16::from(alpha) / 255) as u8];
    }
}

impl super::QiroApp {
    /// The still of a cell, in the text colour when the emoji asks for it.
    pub(super) fn panel_still(&self, item: &StickerItem) -> Option<ImageSource> {
        let path = self.panel_still_path(item)?;
        Some(still(item, path))
    }
}

#[cfg(test)]
mod tests {
    use super::fill;
    use image::{Rgba, RgbaImage};

    #[test]
    fn a_black_shape_takes_the_ink_and_keeps_its_edges() {
        let mut picture = RgbaImage::new(2, 1);
        picture.put_pixel(0, 0, Rgba([0, 0, 0, 255]));
        picture.put_pixel(1, 0, Rgba([0, 0, 0, 100]));
        fill(&mut picture, [200, 100, 50, 255]);
        assert_eq!(picture.get_pixel(0, 0).0, [50, 100, 200, 255]);
        assert_eq!(picture.get_pixel(1, 0).0, [50, 100, 200, 100]);
        fill(&mut picture, [255, 255, 255, 128]);
        assert_eq!(picture.get_pixel(0, 0).0[3], 128);
    }
}
