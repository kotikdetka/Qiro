//! QIRO: letters fitted to the pixel grid for the fonts the app brings along.
//!
//! DirectWrite fits a letter to the grid only through hints inside the font
//! file. A font without them (Adwaita Sans) comes out smeared over a row more
//! at the top and bottom of every letter. FreeType, which draws Telegram
//! Desktop's text, works the hints out itself; `swash` carries the same
//! algorithm and already draws the text on Linux. Only heights are fitted:
//! widths stay the ones DirectWrite laid the line out with.

use swash::{
    CacheKey, FontRef, Setting,
    scale::{Render, ScaleContext, Source, image::Image},
    zeno::{Format, Vector},
};

/// A face drawn here instead of in DirectWrite.
#[derive(Debug)]
pub(crate) struct FittedFace {
    data: &'static [u8],
    offset: u32,
    /// One per file: the renderer's caches are keyed by it.
    key: CacheKey,
    axes: Vec<Setting<f32>>,
}

impl FittedFace {
    /// `None` for a font that has hints of its own or no outlines to fit.
    pub(crate) fn new(
        data: &'static [u8],
        index: u32,
        key: CacheKey,
        axes: Vec<Setting<f32>>,
    ) -> Option<Self> {
        let font = FontRef::from_index(data, index as usize)?;
        let has = |tag: &[u8; 4]| font.table(u32::from_be_bytes(*tag)).is_some();
        (has(b"glyf") && !has(b"fpgm") && !has(b"COLR")).then_some(Self {
            data,
            offset: font.offset,
            key,
            axes,
        })
    }

    /// The glyph's coverage and where it sits from the pen, `pixel_size` in
    /// device pixels and `shift` the part of a pixel the pen stands at.
    pub(crate) fn render(
        &self,
        context: &mut ScaleContext,
        glyph: u16,
        pixel_size: f32,
        shift: f32,
    ) -> Option<Image> {
        let font = FontRef {
            data: self.data,
            offset: self.offset,
            key: self.key,
        };
        let mut scaler = context
            .builder(font)
            .size(pixel_size)
            .hint(true)
            .variations(self.axes.iter().copied())
            .build();
        Render::new(&[Source::Outline])
            .format(Format::Alpha)
            .offset(Vector::new(shift, 0.0))
            .render(&mut scaler, glyph)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FONT: &[u8] =
        include_bytes!("../../../assets/fonts/adwaita-sans/AdwaitaSans-Regular.ttf");

    #[test]
    fn capitals_and_small_letters_end_on_whole_pixels() {
        let face = FittedFace::new(FONT, 0, CacheKey::new(), Vec::new()).unwrap();
        let mut context = ScaleContext::new();
        let charmap = FontRef::from_index(FONT, 0).unwrap().charmap();
        for (letter, height) in [('H', 9), ('П', 9), ('x', 7), ('н', 7)] {
            let glyph = charmap.map(letter);
            let image = face.render(&mut context, glyph, 13.0, 0.25).unwrap();
            assert_eq!(image.placement.height, height, "{letter}");
            assert_eq!(image.placement.top, height as i32, "{letter}");
        }
    }
}
