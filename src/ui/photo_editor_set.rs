//! The photo editor's Set mode for a new sticker or emoji (tdesktop
//! `boxes/sticker_creator_box.cpp`, `PrepareEditorState`, and the corners
//! button of `PhotoEditorControls`): the picked image is a movable,
//! zoomable item on a transparent square canvas, the crop is the whole
//! canvas (or the image's own ratio with "Keep original aspect ratio"), and
//! a menu picks how round the corners come out. The pixels are in
//! `qiro::sticker_image`; this is the editor state.
#![deny(clippy::indexing_slicing)]

use super::photo_edit::{CropRect, Orientation, Placed, overlay_item, render};
use super::photo_editor::{
    EditorPurpose, Gesture, HANDLE_GRAB, KeepRatio, PhotoEditor, SetEdit, preview_of,
};
use super::photo_editor_items::ItemDrag;
use super::story_editor::PaintLayer;
use gpui_kit::px;
use image::RgbaImage;
use qiro::sticker_image::{
    CANVAS_SIDE, Corners, accepts_image, fitted_width, keep_ratio_crop, original_ratio,
};
use qiro::sticker_set_box::SetKind;

/// How much one wheel pixel scales the picked image.
const ZOOM_PER_PX: f32 = 0.002;
/// The picked image's width over the canvas, at the smallest.
const BASE_MIN_WIDTH: f32 = 0.1;
/// The picked image's width over the canvas, at the largest.
pub(super) const BASE_MAX_WIDTH: f32 = 4.0;

impl PhotoEditor {
    /// An editor for an owned set: a transparent canvas with `image`
    /// fitted and centered on it as the base item. `None` for an image the
    /// editor refuses (empty, or longer than ten times its shorter side).
    pub(super) fn for_set(image: RgbaImage, set_id: i64, kind: SetKind) -> Option<Self> {
        let (width, height) = image.dimensions();
        if !accepts_image(width, height) {
            return None;
        }
        let canvas = RgbaImage::new(CANVAS_SIDE, CANVAS_SIDE);
        // Emoji keep no ratio (`RunImageEditorAndCreate` zeroes it).
        let original = match kind {
            SetKind::Stickers => original_ratio(width, height),
            SetKind::Emoji => 0.0,
        };
        let edit = SetEdit {
            corners: Default::default(),
            ratio: if original > 0.0 {
                KeepRatio::Off(original)
            } else {
                KeepRatio::NotOffered
            },
        };
        let mut editor = Self::on_canvas(EditorPurpose::Set { set_id, kind, edit }, canvas);
        let preview = preview_of(&image);
        editor.base = Some((
            Placed {
                width: fitted_width(width, height),
                image,
                center: (0.5, 0.5),
            },
            preview.into(),
        ));
        Some(editor)
    }

    /// The crop can't be dragged: it is the canvas, or the kept ratio.
    pub(super) fn fixed_crop(&self) -> bool {
        self.is_set()
    }

    /// The editor is making an image for a set (Set mode).
    pub(super) fn is_set(&self) -> bool {
        matches!(self.purpose, EditorPurpose::Set { .. })
    }

    fn set_edit_mut(&mut self) -> Option<&mut SetEdit> {
        match &mut self.purpose {
            EditorPurpose::Set { edit, .. } => Some(edit),
            _ => None,
        }
    }

    /// How round the sticker's corners come out.
    pub(super) fn corners(&self) -> Corners {
        match &self.purpose {
            EditorPurpose::Set { edit, .. } => edit.corners,
            _ => Corners::default(),
        }
    }

    /// "Keep original aspect ratio" is on.
    pub(super) fn keeps_ratio(&self) -> bool {
        matches!(
            &self.purpose,
            EditorPurpose::Set {
                edit: SetEdit {
                    ratio: KeepRatio::On(_),
                    ..
                },
                ..
            }
        )
    }

    /// The menu offers "Keep original aspect ratio".
    pub(super) fn offers_keep_ratio(&self) -> bool {
        matches!(
            &self.purpose,
            EditorPurpose::Set { edit, .. } if edit.ratio != KeepRatio::NotOffered
        )
    }

    pub(super) fn set_corners(&mut self, corners: Corners) {
        if let Some(edit) = self.set_edit_mut() {
            edit.corners = corners;
        }
    }

    /// "Keep original aspect ratio": the crop becomes the largest centered
    /// rectangle of the image's ratio, or the whole canvas again.
    pub(super) fn toggle_keep_ratio(&mut self) {
        let sideways = self.orientation.is_sideways();
        let Some(edit) = self.set_edit_mut() else {
            return;
        };
        edit.ratio = match edit.ratio {
            KeepRatio::NotOffered => return,
            KeepRatio::Off(original) => KeepRatio::On(original),
            KeepRatio::On(original) => KeepRatio::Off(original),
        };
        let ratio = edit.ratio;
        self.crop = match ratio {
            KeepRatio::On(original) => {
                // The picture's ratio as it lies now: Rotate turned it.
                let ratio = if sideways { 1.0 / original } else { original };
                let (x, y, w, h) = keep_ratio_crop(ratio);
                CropRect { x, y, w, h }
            }
            KeepRatio::Off(_) | KeepRatio::NotOffered => CropRect::FULL,
        };
    }

    /// A wheel turn over the canvas: scale the picked image about its
    /// center (up is bigger).
    pub(super) fn zoom_base(&mut self, delta_px: f32) {
        if !self.is_set() || !delta_px.is_finite() {
            return;
        }
        if let Some((item, _)) = self.base.as_mut() {
            let factor = (1.0 + delta_px * ZOOM_PER_PX).clamp(0.5, 2.0);
            item.width = (item.width * factor).clamp(BASE_MIN_WIDTH, BASE_MAX_WIDTH);
        }
    }

    /// A press on the canvas moves or resizes the picked image (its handle
    /// is the bottom-right corner).
    pub(super) fn press_base(&mut self, (x, y): (f32, f32)) {
        let (Some(bounds), Some((base, _))) = (self.image_bounds.get(), self.base.as_ref()) else {
            return;
        };
        let (scale_x, scale_y) = (bounds.size.width / px(1.), bounds.size.height / px(1.));
        let (left, top, w, h) = self.item_rect(base);
        let on_handle = ((left + w - x) * scale_x).abs() <= HANDLE_GRAB
            && ((top + h - y) * scale_y).abs() <= HANDLE_GRAB;
        let inside = (left..left + w).contains(&x) && (top..top + h).contains(&y);
        let drag = if on_handle {
            let distance = ((x - base.center.0) * scale_x).hypot((y - base.center.1) * scale_y);
            Some(ItemDrag::Resize {
                start_width: base.width,
                start_distance: distance.max(1.0),
            })
        } else if inside {
            Some(ItemDrag::Move {
                from: (x, y),
                start: base.center,
            })
        } else {
            None
        };
        self.base_selected = drag.is_some();
        self.gesture = drag.map_or(Gesture::None, Gesture::Base);
    }

    /// What "Done" renders, without the editor's UI handles, taken out of
    /// the editor so the full-size canvas turns off the UI thread.
    pub(super) fn into_set_render_job(mut self) -> SetRenderJob {
        SetRenderJob {
            paint: self.take_paint(),
            working: self.working,
            orientation: self.orientation,
            base: self.base.map(|(base, _)| base),
            crop: self.crop,
        }
    }

    /// The result: the picked image drawn on the canvas first, then the
    /// painting, cropped.
    #[cfg(test)]
    pub(super) fn render_set_image(&self) -> RgbaImage {
        SetRenderJob {
            working: self.working.clone(),
            orientation: self.orientation,
            base: self.base.as_ref().map(|(base, _)| base.clone()),
            paint: self.scene().map(|scene| scene.paint_layer()),
            crop: self.crop,
        }
        .render()
    }
}

/// The Set mode's canvas, its pending turns, the picked image and the
/// painting, ready to render anywhere.
pub(super) struct SetRenderJob {
    working: RgbaImage,
    orientation: Orientation,
    base: Option<Placed>,
    paint: Option<PaintLayer>,
    crop: CropRect,
}

impl SetRenderJob {
    pub(super) fn render(self) -> RgbaImage {
        let mut canvas = self.orientation.apply(self.working);
        if let Some(base) = &self.base {
            overlay_item(&mut canvas, base);
        }
        if let Some(paint) = &self.paint {
            canvas = paint.draw_over(canvas);
        }
        render(&canvas, self.crop)
    }
}

#[cfg(test)]
mod tests {
    use super::super::photo_editor::PhotoEditor;
    use image::RgbaImage;
    use qiro::sticker_image::Corners;
    use qiro::sticker_set_box::SetKind;

    fn editor(width: u32, height: u32, kind: SetKind) -> PhotoEditor {
        let image = RgbaImage::from_pixel(width, height, image::Rgba([10, 20, 30, 255]));
        PhotoEditor::for_set(image, 78, kind).expect("accepted")
    }

    #[test]
    fn a_set_image_sits_fitted_on_a_transparent_canvas() {
        let wide = editor(400, 200, SetKind::Stickers);
        assert_eq!(wide.working.dimensions(), (512, 512));
        assert_eq!(wide.working.get_pixel(0, 0)[3], 0);
        let (base, _) = wide.base.as_ref().expect("base item");
        assert_eq!(base.center, (0.5, 0.5));
        assert_eq!(base.width, 1.0);
        assert!(wide.fixed_crop());
        assert!(wide.offers_keep_ratio());

        let tall = editor(200, 400, SetKind::Stickers);
        assert_eq!(tall.base.as_ref().map(|(item, _)| item.width), Some(0.5));

        let emoji = editor(400, 200, SetKind::Emoji);
        assert!(!emoji.offers_keep_ratio(), "emoji keep no ratio");
        let square = editor(300, 300, SetKind::Stickers);
        assert!(!square.offers_keep_ratio());

        let long = RgbaImage::from_pixel(10, 200, image::Rgba([0, 0, 0, 255]));
        assert!(PhotoEditor::for_set(long, 78, SetKind::Stickers).is_none());
    }

    #[test]
    fn the_result_is_padded_then_masked_and_keep_ratio_cuts_the_padding() {
        let mut wide = editor(400, 200, SetKind::Stickers);
        let padded = wide.render_set_image();
        assert_eq!(padded.dimensions(), (512, 512));
        assert_eq!(padded.get_pixel(256, 10)[3], 0, "transparent band above");
        assert_eq!(
            padded.get_pixel(256, 256)[3],
            255,
            "the image in the middle"
        );

        wide.toggle_keep_ratio();
        assert!(wide.keeps_ratio());
        let kept = wide.render_set_image();
        assert_eq!(kept.dimensions(), (512, 256));
        assert_eq!(kept.get_pixel(256, 128)[3], 255);
        wide.toggle_keep_ratio();
        assert_eq!(wide.crop, super::CropRect::FULL);

        let prepared = qiro::sticker_image::prepared_sticker_image(&kept, 512, Corners::Large);
        assert_eq!(prepared.get_pixel(0, 0)[3], 0, "rounded corner");
        assert_eq!(prepared.get_pixel(256, 128)[3], 255);
    }

    #[test]
    fn keep_ratio_after_rotate_follows_the_turned_picture() {
        let mut wide = editor(400, 200, SetKind::Stickers);
        wide.rotate();
        wide.toggle_keep_ratio();
        wide.toggle_keep_ratio();
        wide.toggle_keep_ratio();
        assert_eq!(wide.crop.w * 2.0, wide.crop.h, "tall after one turn");
        wide.rotate();
        assert_eq!(wide.crop.h * 2.0, wide.crop.w, "wide after two");
    }

    /// Done hands the canvas to the worker as it is: the turn waits for
    /// the render there instead of copying the picture on the UI thread.
    #[test]
    fn done_hands_the_canvas_over_unturned() {
        let mut turned = editor(400, 200, SetKind::Stickers);
        turned.rotate();
        turned.flip();
        let expected = turned.render_set_image();
        let pixels = turned.working.as_ptr();
        let job = turned.into_set_render_job();
        assert_eq!(job.working.as_ptr(), pixels, "no copy at Done");
        assert!(job.render() == expected, "the same picture");
    }

    #[test]
    fn the_wheel_zooms_the_picked_image_within_limits() {
        let mut square = editor(300, 300, SetKind::Stickers);
        square.zoom_base(100.0);
        let width = square
            .base
            .as_ref()
            .map(|(item, _)| item.width)
            .unwrap_or(0.0);
        assert!(width > 1.0 && width <= 1.2);
        for _ in 0..200 {
            square.zoom_base(400.0);
        }
        assert_eq!(
            square.base.as_ref().map(|(item, _)| item.width),
            Some(super::BASE_MAX_WIDTH)
        );
        for _ in 0..400 {
            square.zoom_base(-400.0);
        }
        assert_eq!(
            square.base.as_ref().map(|(item, _)| item.width),
            Some(super::BASE_MIN_WIDTH)
        );
        square.set_corners(Corners::None);
        assert_eq!(square.corners(), Corners::None);
    }
}
