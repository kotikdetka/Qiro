//! The finished story: the backdrop, the photo with its edits and every
//! item that bakes in, drawn into one picture (tdesktop
//! `ComposeStoryPhoto`). The same drawing gives the blur brush the canvas
//! under its stroke.
#![deny(clippy::indexing_slicing)]

use super::StoryEditor;
use super::enhance::apply_edits;
use super::raster::{Assets, content, draw_placed, pixmap_to_rgba, rgba_to_pixmap, skia};
use image::RgbaImage;
use qiro::story_scene::{Background, Canvas, Item, MediaEdits, Rect};
use std::sync::Arc;
use tiny_skia::{
    FilterQuality, GradientStop, LinearGradient, Paint, Pixmap, PixmapPaint, Point, SpreadMode,
    Transform,
};

/// A photo story at least this tall is posted at 1080 x 1920, a smaller
/// one at 720 x 1280 (tdesktop `StoryPhotoMedia`).
const FULL_SIZE_SOURCE: u32 = 1920;
const JPEG_QUALITY: u8 = 90;

/// Everything the picture is drawn from, owned, so it can be drawn off the
/// UI thread.
pub(super) struct ComposeJob {
    canvas: Canvas,
    photo: Arc<RgbaImage>,
    edits: MediaEdits,
    rect: Rect,
    background: Background,
    items: Vec<Item>,
    assets: Assets,
}

impl ComposeJob {
    /// The posted size: 1080 x 1920 for a large photo, else 720 x 1280.
    pub(super) fn output_size(&self) -> (u32, u32) {
        let (w, h) = self.photo.dimensions();
        if w.max(h) >= FULL_SIZE_SOURCE {
            (1080, 1920)
        } else {
            (720, 1280)
        }
    }

    /// The story at `width` pixels wide.
    pub(super) fn draw(&self, width: u32) -> Option<RgbaImage> {
        let scale = width as f32 / self.canvas.w as f32;
        let edited = apply_edits(&self.photo, &self.edits);
        let pixmap = draw_scene(
            self.canvas,
            scale,
            &edited,
            self.rect,
            self.background,
            &self.items,
            &self.assets,
        )?;
        pixmap_to_rgba(&pixmap)
    }
}

/// The canvas drawn at `scale` output pixels per canvas pixel.
fn draw_scene(
    canvas: Canvas,
    scale: f32,
    photo: &RgbaImage,
    rect: Rect,
    background: Background,
    items: &[Item],
    assets: &Assets,
) -> Option<Pixmap> {
    let width = (canvas.w as f32 * scale).round().max(1.0) as u32;
    let height = (canvas.h as f32 * scale).round().max(1.0) as u32;
    let mut target = Pixmap::new(width, height)?;
    let mut fill = Paint::default();
    if let Some(shader) = LinearGradient::new(
        Point::from_xy(0.0, 0.0),
        Point::from_xy(0.0, height as f32),
        vec![
            GradientStop::new(0.0, skia(background.top)),
            GradientStop::new(1.0, skia(background.bottom)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        fill.shader = shader;
    }
    if let Some(all) = tiny_skia::Rect::from_xywh(0.0, 0.0, width as f32, height as f32) {
        target.fill_rect(all, &fill, Transform::identity(), None);
    }
    if let Some(picture) = rgba_to_pixmap(photo) {
        let (pw, ph) = (picture.width() as f32, picture.height() as f32);
        let transform = Transform::from_scale(scale, scale)
            .pre_translate(rect.x as f32, rect.y as f32)
            .pre_scale(rect.w as f32 / pw.max(1.0), rect.h as f32 / ph.max(1.0));
        target.draw_pixmap(
            0,
            0,
            picture.as_ref(),
            &PixmapPaint {
                quality: FilterQuality::Bicubic,
                ..PixmapPaint::default()
            },
            transform,
            None,
        );
    }
    draw_items(&mut target, items, assets, scale);
    Some(target)
}

fn draw_items(target: &mut Pixmap, items: &[Item], assets: &Assets, scale: f32) {
    let to_target = Transform::from_scale(scale, scale);
    for item in items.iter().filter(|item| item.kind.bakes()) {
        if let Some(drawn) = content(item, assets, scale) {
            draw_placed(target, &drawn, &item.placement, to_target, 1.0);
        }
    }
}

/// What was painted on a photo, owned, so it can be drawn over the full
/// picture off the UI thread.
pub(in crate::ui) struct PaintLayer {
    canvas: Canvas,
    items: Vec<Item>,
    assets: Assets,
}

impl PaintLayer {
    pub(in crate::ui) fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The picture with everything painted on it, at the picture's size.
    pub(in crate::ui) fn draw_over(&self, picture: RgbaImage) -> RgbaImage {
        if self.is_empty() {
            return picture;
        }
        let scale = picture.width() as f32 / self.canvas.w.max(1.0) as f32;
        let drawn = rgba_to_pixmap(&picture).and_then(|mut target| {
            draw_items(&mut target, &self.items, &self.assets, scale);
            pixmap_to_rgba(&target)
        });
        drawn.unwrap_or(picture)
    }
}

impl StoryEditor {
    /// What "Next" and Save to File draw.
    pub(super) fn compose_job(&self) -> ComposeJob {
        ComposeJob {
            canvas: self.scene.canvas,
            photo: self.photo.pixels.clone(),
            edits: self.scene.edits,
            rect: self.media_rect(),
            background: self.scene.background,
            items: self.shown_items(),
            assets: self.assets.clone(),
        }
    }

    fn shown_items(&self) -> Vec<Item> {
        let items = self.scene.items().into_iter();
        items.map(|(_, item)| item.clone()).collect()
    }

    pub(in crate::ui) fn paint_layer(&self) -> PaintLayer {
        PaintLayer {
            canvas: self.scene.canvas,
            items: self.shown_items(),
            assets: self.assets.clone(),
        }
    }

    /// The canvas as it shows now, from the screen copy of the photo, at
    /// `scale` (the blur brush samples it at 1).
    pub(super) fn render_canvas(&self, scale: f32) -> Option<Pixmap> {
        let edited = apply_edits(&self.photo.preview, &self.scene.edits);
        draw_scene(
            self.scene.canvas,
            scale,
            &edited,
            self.media_rect(),
            self.scene.background,
            &self.shown_items(),
            &self.assets,
        )
    }
}

/// The picture as a JPEG.
pub(super) fn encode_jpeg(image: &RgbaImage) -> Option<Vec<u8>> {
    let rgb = image::DynamicImage::ImageRgba8(image.clone()).to_rgb8();
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY)
        .encode_image(&rgb)
        .ok()?;
    Some(bytes)
}

/// The picture as a PNG.
pub(super) fn encode_png(image: &RgbaImage) -> Option<Vec<u8>> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).ok()?;
    Some(bytes.into_inner())
}
