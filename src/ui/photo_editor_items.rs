//! Set mode's picked image under the pointer: its rectangle, and moving
//! and resizing it (split from `photo_editor.rs`).
#![deny(clippy::indexing_slicing)]
use super::photo_edit::Placed;
use super::photo_editor::PhotoEditor;
use super::photo_editor_set::BASE_MAX_WIDTH;
use gpui_kit::px;

#[derive(Clone, Copy)]
pub(super) enum ItemDrag {
    Move {
        from: (f32, f32),
        start: (f32, f32),
    },
    Resize {
        start_width: f32,
        start_distance: f32,
    },
}

impl PhotoEditor {
    /// An item's rectangle in normalized coordinates (left, top, w, h).
    pub(super) fn item_rect(&self, item: &Placed) -> (f32, f32, f32, f32) {
        let (width, height) = self.dimensions();
        let w = item.width;
        let h = item.width * item.aspect() * width as f32 / height.max(1) as f32;
        (item.center.0 - w / 2.0, item.center.1 - h / 2.0, w, h)
    }

    pub(super) fn drag_base(&mut self, (x, y): (f32, f32), drag: ItemDrag) {
        let (Some((item, _)), Some(bounds)) = (self.base.as_mut(), self.image_bounds.get()) else {
            return;
        };
        match drag {
            ItemDrag::Move { from, start } => {
                item.center = (
                    (start.0 + x - from.0).clamp(0.0, 1.0),
                    (start.1 + y - from.1).clamp(0.0, 1.0),
                );
            }
            ItemDrag::Resize {
                start_width,
                start_distance,
            } => {
                let (scale_x, scale_y) = (bounds.size.width / px(1.), bounds.size.height / px(1.));
                let distance = ((x - item.center.0) * scale_x).hypot((y - item.center.1) * scale_y);
                item.width = (start_width * distance / start_distance).clamp(0.03, BASE_MAX_WIDTH);
            }
        }
    }
}
