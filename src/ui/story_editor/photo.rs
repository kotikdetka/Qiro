//! The same painting over a photo being edited before it is sent, set as a
//! profile photo or made into a sticker (`ui/photo_editor.rs`): the canvas
//! is the photo itself, and everything painted turns with it.
#![deny(clippy::indexing_slicing)]

use super::canvas::PhotoView;
use super::raster::DisplayCache;
use super::{Photo, StoryEditor, enhance};
use image::{RgbaImage, imageops};
use qiro::story_scene::{Background, Canvas, Rect, Rgba, turn::SceneTurn};
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// The canvas's long side, as the story's: brushes, text and handles are
/// sized for it.
const LONG_SIDE: f64 = 1920.0;

/// Photo scenes count apart from the story composers, so a sticker picked
/// for one never lands in the other.
static NEXT_SCENE: AtomicU64 = AtomicU64::new(1 << 48);

fn canvas_of((width, height): (u32, u32)) -> Canvas {
    let (w, h) = (f64::from(width.max(1)), f64::from(height.max(1)));
    let scale = LONG_SIDE / w.max(h);
    Canvas {
        w: w * scale,
        h: h * scale,
    }
}

impl StoryEditor {
    /// The paint scene of a photo `size` large; `picture` is its screen
    /// copy.
    pub(in crate::ui) fn for_photo(picture: RgbaImage, size: (u32, u32)) -> Self {
        let id = NEXT_SCENE.fetch_add(1, Ordering::Relaxed);
        let mut editor = Self::new(id, picture);
        editor.scene.canvas = canvas_of(size);
        editor.scene.background = Background {
            top: Rgba::BLACK.with_alpha(0),
            bottom: Rgba::BLACK.with_alpha(0),
        };
        editor.fill_canvas();
        editor.view = Some(PhotoView::default());
        editor
    }

    fn fill_canvas(&mut self) {
        let Canvas { w, h } = self.scene.canvas;
        self.scene.edits.canvas_rect = Some(Rect {
            x: 0.0,
            y: 0.0,
            w,
            h,
        });
    }

    /// The photo as it looks now: turned since Paint was last open, or the
    /// picture of a sticker moved.
    pub(in crate::ui) fn show_picture(&mut self, picture: RgbaImage) {
        let preview = Arc::new(enhance::preview_pixels(&picture));
        self.photo = Photo {
            pixels: Arc::new(picture),
            preview,
            shown: None,
        };
    }

    /// Turn everything painted along with the photo.
    pub(in crate::ui) fn turn_photo(&mut self, turn: SceneTurn) {
        let files: HashSet<_> = self.scene.turn(turn).into_iter().collect();
        for file in files {
            if let Some(pixels) = self.assets.files.get_mut(&file) {
                *pixels = Arc::new(match turn {
                    SceneTurn::Quarter => imageops::rotate270(&**pixels),
                    SceneTurn::Flip => imageops::flip_horizontal(&**pixels),
                });
            }
        }
        self.cache = DisplayCache::default();
        self.selection.clear();
        self.fill_canvas();
    }
}
