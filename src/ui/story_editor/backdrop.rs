//! What lies behind the photo editors (tdesktop `layer_backdrop.cpp`): the
//! window under them, blurred and darkened. A plain dark fill where the
//! window cannot be read back (HDR).
#![deny(clippy::indexing_slicing)]

use crate::ui::owned_image::OwnedImage;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use image::RgbaImage;
use qiro::wallpaper_raster::{Raster, blur};
use smallvec::SmallVec;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

/// The layer over the window, and how strong it is over a dark and over a
/// light one.
const LAYER: u32 = 16;
const OVER_DARK: u32 = 128;
const OVER_LIGHT: u32 = 192;
/// The picture is blurred this many times smaller than the window.
const SHRINK: u32 = 4;
const BLUR_RADIUS: u32 = 24;

/// What the picture was taken for; anything else needs a new one.
#[derive(Clone, Copy, PartialEq)]
struct Taken {
    window: Size<Pixels>,
    scale: f32,
    dark: bool,
}

/// An editor's backdrop, taken when it is first painted and again when the
/// window's size or theme changes.
#[derive(Clone, Default)]
pub(in crate::ui) struct Backdrop(Rc<Cell<Option<(Taken, Option<OwnedImage>)>>>);

impl Backdrop {
    /// The backdrop as the first child of the editor's layer.
    pub(in crate::ui) fn element(&self) -> impl IntoElement + use<> {
        let kept = self.0.clone();
        canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                let now = Taken {
                    window: window.viewport_size(),
                    scale: window.scale_factor(),
                    dark: cx.theme().is_dark(),
                };
                let (taken, picture) = match kept.take() {
                    Some((taken, picture)) if taken == now => (taken, picture),
                    _ => {
                        let under = window
                            .capture_painted(std::slice::from_ref(&(0..window.paint_mark())))
                            .ok();
                        let picture = under.and_then(|under| blurred(&under, now.dark));
                        (now, picture.map(OwnedImage::new))
                    }
                };
                window.paint_quad(fill(bounds, gpui_kit::rgb(0x0b0b0c)));
                if let Some(picture) = &picture {
                    let whole = Bounds::new(Point::default(), now.window);
                    let _ = window.with_content_mask(
                        Some(ContentMask {
                            bounds,
                            ..Default::default()
                        }),
                        |window| {
                            window.paint_image(
                                whole,
                                whole,
                                Corners::default(),
                                Arc::clone(picture),
                                0,
                                false,
                            )
                        },
                    );
                }
                kept.set(Some((taken, picture)));
            },
        )
        .absolute()
        .inset_0()
        .size_full()
    }
}

/// `under` (premultiplied) small, darkened and blurred, in GPUI's BGRA.
fn blurred(under: &RgbaImage, dark: bool) -> Option<Arc<RenderImage>> {
    let (width, height) = under.dimensions();
    if width == 0 || height == 0 {
        return None;
    }
    let mut small =
        image::imageops::thumbnail(under, (width / SHRINK).max(1), (height / SHRINK).max(1));
    let layer = if dark { OVER_DARK } else { OVER_LIGHT };
    for pixel in small.pixels_mut() {
        let [r, g, b, _] = pixel.0;
        let mix = |channel: u8| {
            let mixed = (u32::from(channel) * (255 - layer) + LAYER * layer) / 255;
            u8::try_from(mixed).unwrap_or(u8::MAX)
        };
        pixel.0 = [mix(b), mix(g), mix(r), u8::MAX];
    }
    let (width, height) = small.dimensions();
    let mut raster = Raster {
        width,
        height,
        bgra: small.into_raw(),
    };
    blur(&mut raster, BLUR_RADIUS);
    let image = RgbaImage::from_raw(raster.width, raster.height, raster.bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_buf([
        image::Frame::new(image),
    ]))))
}

#[cfg(test)]
mod tests {
    use super::{RgbaImage, blurred};

    #[test]
    fn a_light_window_is_darkened_more_than_a_dark_one() {
        let white = RgbaImage::from_pixel(64, 64, image::Rgba([255; 4]));
        let shade = |dark| {
            let picture = blurred(&white, dark).expect("a picture");
            assert_eq!(picture.size(0).width.0, 16);
            picture.as_bytes(0).and_then(|bytes| bytes.first().copied())
        };
        assert_eq!(shade(true), Some(135));
        assert_eq!(shade(false), Some(75));
        assert!(blurred(&RgbaImage::new(0, 0), true).is_none());
    }
}
