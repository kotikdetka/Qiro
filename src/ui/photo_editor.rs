//! The photo editor for a picked photo (Telegram Desktop's photo editor):
//! a crop with handles, quarter turns and a flip here, and Paint over the
//! same picture, which is the story editor's scene
//! (`story_editor/photo.rs`): brushes, text, shapes, stickers and masks.
//! The pixels live in `photo_edit`; this is the crop's canvas and the
//! mouse handling, the bar under it is in `photo_editor_bar.rs`.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::composer_sends::TrayItem;
use super::owned_image::OwnedImage;
use super::photo_edit::{CropRect, Orientation, Placed, RenderJob, flip, overlay_item, rotate_ccw};
use super::photo_editor_items::ItemDrag;
use super::story_editor::{Backdrop, MARGIN, MARGIN_BOTTOM, StoryEditor, TITLE_ROOM};
use crate::ui::status_note::StatusNote;
use gpui_kit::*;
use image::RgbaImage;
use qiro::lang::{keys, tr};
use qiro::sticker_image::Corners as StickerCorners;
use qiro::sticker_set_box::SetKind;
use qiro::story_scene::turn::SceneTurn;
use smallvec::SmallVec;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

/// Grab distance around a crop corner, in screen pixels.
pub(super) const HANDLE_GRAB: f32 = 14.0;

/// What the edited picture is for.
#[derive(Clone, PartialEq)]
pub(super) enum EditorPurpose {
    /// A pending composer attachment, as it was when the editor opened.
    Attachment(TrayItem),
    /// The media of a message being edited (`edit_media_tools.rs`): the
    /// edit the editor was opened for, so its result lands only while that
    /// very edit is still the pending one (not a later edit of the same
    /// message).
    MessageEdit { edit: super::chat_ui_state::EditId },
    /// A new sticker or emoji for a set the user owns: the image sits on a
    /// transparent square canvas, the crop is fixed, and the result is
    /// fitted to the set's side (tdesktop's `fixedCrop` editor from
    /// `StickerCreatorBox`; `photo_editor_set.rs`).
    Set {
        set_id: i64,
        kind: SetKind,
        edit: SetEdit,
    },
    /// A profile, group or channel photo: a square crop shown as a circle,
    /// confirmed with "Set Photo" (tdesktop `PrepareProfilePhoto`;
    /// `photo_editor_profile.rs`).
    Profile(super::profile_photo_sources::PhotoTarget),
}

#[derive(Clone, Copy)]
pub(super) enum CropDrag {
    /// Corner 0..4: top-left, top-right, bottom-right, bottom-left.
    Corner(usize),
    Move {
        from: (f32, f32),
        start: CropRect,
    },
}

/// What the pointer is doing on the editor, from press to release: one
/// gesture at a time, so a crop handle and the picked image never move
/// together.
#[derive(Clone, Copy)]
pub(super) enum Gesture {
    None,
    Crop(CropDrag),
    /// Dragging the Set mode's picked image.
    Base(ItemDrag),
}

/// Set mode's choices, part of its purpose: how round the sticker's
/// corners come out and whether the picked image's ratio is kept.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct SetEdit {
    pub(super) corners: StickerCorners,
    pub(super) ratio: KeepRatio,
}

/// "Keep original aspect ratio" in Set mode.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum KeepRatio {
    /// The picked image has no ratio to keep (emoji, or a square).
    NotOffered,
    /// Offered with the picked image's ratio, off.
    Off(f64),
    /// On: the crop is the largest centered rectangle of that ratio.
    On(f64),
}

pub(super) struct PhotoEditor {
    pub(super) purpose: EditorPurpose,
    /// The picture as opened; `orientation` says how it shows.
    pub(super) working: RgbaImage,
    pub(super) orientation: Orientation,
    preview: OwnedImage,
    pub(super) crop: CropRect,
    /// The crop keeps this width over height; `None` is a free crop.
    pub(super) ratio: Option<f32>,
    /// Set mode's picked image on the transparent canvas, movable and
    /// zoomable, with its display copy.
    pub(super) base: Option<(Placed, OwnedImage)>,
    pub(super) base_selected: bool,
    /// The pointer gesture in progress (`Gesture`).
    pub(super) gesture: Gesture,
    /// What was painted on the photo; kept after Paint closes, so it can
    /// be opened and changed again.
    scene: Option<Box<StoryEditor>>,
    /// The painting over a transparent screen copy, shown under the crop.
    painted: Option<OwnedImage>,
    /// Where the image was painted last frame, for mapping the pointer.
    pub(super) image_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    backdrop: Backdrop,
}

/// A display copy of `image` (at most 1600 px), in GPUI's BGRA order.
pub(super) fn preview_of(image: &RgbaImage) -> Arc<RenderImage> {
    let (width, height) = image.dimensions();
    let scale = (1600.0 / width.max(height) as f32).min(1.0);
    let mut small = if scale < 1.0 {
        image::imageops::thumbnail(
            image,
            ((width as f32 * scale) as u32).max(1),
            ((height as f32 * scale) as u32).max(1),
        )
    } else {
        image.clone()
    };
    for pixel in small.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Arc::new(RenderImage::new(SmallVec::from_buf([image::Frame::new(
        small,
    )])))
}

/// `preview` turned by `turn`, from its own pixels, so a quarter turn never
/// touches the full-size picture.
fn turned_preview(
    preview: &RenderImage,
    turn: fn(&RgbaImage) -> RgbaImage,
) -> Option<Arc<RenderImage>> {
    let size = preview.size(0);
    let (width, height) = (
        u32::try_from(size.width.0).ok()?,
        u32::try_from(size.height.0).ok()?,
    );
    let pixels = RgbaImage::from_raw(width, height, preview.as_bytes(0)?.to_vec())?;
    Some(Arc::new(RenderImage::new(SmallVec::from_buf([
        image::Frame::new(turn(&pixels)),
    ]))))
}

impl PhotoEditor {
    pub(super) fn new(purpose: EditorPurpose, working: RgbaImage) -> Self {
        Self {
            ratio: matches!(purpose, EditorPurpose::Profile(_)).then_some(1.),
            purpose,
            preview: preview_of(&working).into(),
            working,
            orientation: Orientation::default(),
            crop: CropRect::FULL,
            base: None,
            base_selected: false,
            gesture: Gesture::None,
            scene: None,
            painted: None,
            image_bounds: Rc::new(Cell::new(None)),
            backdrop: Backdrop::default(),
        }
    }

    /// An editor on the photo of a message being edited.
    pub(super) fn for_message_edit(edit: super::chat_ui_state::EditId, working: RgbaImage) -> Self {
        Self::new(EditorPurpose::MessageEdit { edit }, working)
    }

    /// An editor on a transparent canvas with `working` as its base item
    /// (`photo_editor_set.rs` fills the rest in).
    pub(super) fn on_canvas(purpose: EditorPurpose, canvas: RgbaImage) -> Self {
        Self::new(purpose, canvas)
    }

    /// The picture's size as it shows, turns included.
    pub(super) fn dimensions(&self) -> (u32, u32) {
        self.orientation.dimensions(self.working.dimensions())
    }

    /// Turn the preview the way `turn` turns the picture; the full-size
    /// picture turns when it renders.
    fn turn_preview(&mut self, turn: fn(&RgbaImage) -> RgbaImage) {
        self.preview = match turned_preview(&self.preview, turn) {
            Some(preview) => preview.into(),
            None => preview_of(&self.orientation.apply(self.working.clone())).into(),
        };
    }

    /// What "Done" renders, taken out of the editor so it runs off the UI
    /// thread.
    pub(super) fn into_render_job(self) -> RenderJob {
        RenderJob {
            working: self.working,
            orientation: self.orientation,
            crop: self.crop,
            paint: self.scene.map(|scene| scene.paint_layer()),
        }
    }

    /// Paint is open over the photo: the story editor's layer draws it
    /// (`scene_editor`), not this overlay.
    pub(super) fn is_painting(&self) -> bool {
        self.scene
            .as_ref()
            .is_some_and(|scene| scene.mode.is_paint())
    }

    pub(super) fn scene(&self) -> Option<&StoryEditor> {
        self.scene.as_deref()
    }

    pub(super) fn scene_mut(&mut self) -> Option<&mut StoryEditor> {
        self.scene.as_deref_mut()
    }

    pub(super) fn take_paint(&mut self) -> Option<super::story_editor::PaintLayer> {
        self.scene.take().map(|scene| scene.paint_layer())
    }

    fn preview_size(&self) -> Option<(u32, u32)> {
        let size = self.preview.size(0);
        Some((
            u32::try_from(size.width.0).ok()?,
            u32::try_from(size.height.0).ok()?,
        ))
    }

    /// The screen copy of what Paint goes over.
    fn shown_picture(&self) -> Option<RgbaImage> {
        let (width, height) = self.preview_size()?;
        let mut picture = RgbaImage::from_raw(width, height, self.preview.as_bytes(0)?.to_vec())?;
        for pixel in picture.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        if let Some((base, _)) = &self.base {
            overlay_item(&mut picture, base);
        }
        Some(picture)
    }

    pub(super) fn open_paint(&mut self) {
        let Some(picture) = self.shown_picture() else {
            return;
        };
        let scene = match self.scene.take() {
            Some(mut scene) => {
                scene.show_picture(picture);
                scene
            }
            None => Box::new(StoryEditor::for_photo(picture, self.dimensions())),
        };
        self.scene.insert(scene).enter_paint();
        self.gesture = Gesture::None;
        self.base_selected = false;
    }

    /// Paint closed: show what it left under the crop.
    pub(super) fn paint_ended(&mut self) {
        let Some((width, height)) = self.preview_size() else {
            return;
        };
        let layer = self.scene.as_ref().map(|scene| scene.paint_layer());
        self.painted = layer
            .filter(|layer| !layer.is_empty())
            .map(|layer| preview_of(&layer.draw_over(RgbaImage::new(width, height))).into());
    }

    pub(super) fn rotate(&mut self) {
        self.turn(SceneTurn::Quarter);
    }

    pub(super) fn flip(&mut self) {
        self.turn(SceneTurn::Flip);
    }

    /// Turn the whole edit one way: the picked image, the orientation, the
    /// preview, the crop and the painting turn together in one place, and a
    /// gesture in progress (made on the old picture) ends.
    fn turn(&mut self, turn: SceneTurn) {
        let (width, height) = self.dimensions();
        let pixels: fn(&RgbaImage) -> RgbaImage = match turn {
            SceneTurn::Quarter => rotate_ccw,
            SceneTurn::Flip => flip,
        };
        self.base = self.base.take().map(|(item, _)| {
            let item = match turn {
                SceneTurn::Quarter => item.rotated_ccw(width, height),
                SceneTurn::Flip => item.flipped(),
            };
            let preview = preview_of(&item.image).into();
            (item, preview)
        });
        match turn {
            SceneTurn::Quarter => {
                self.orientation = self.orientation.rotated_ccw();
                self.crop = self.crop.rotated_ccw();
                self.ratio = self.ratio.map(|ratio| 1. / ratio);
            }
            SceneTurn::Flip => {
                self.orientation = self.orientation.flipped();
                self.crop = self.crop.flipped();
            }
        }
        self.turn_preview(pixels);
        let painted = self.painted.take();
        self.painted = painted
            .and_then(|painted| turned_preview(&painted, pixels))
            .map(Into::into);
        if let Some(scene) = self.scene.as_mut() {
            scene.turn_photo(turn);
        }
        self.gesture = Gesture::None;
    }

    /// The pointer in normalized image coordinates (may fall outside 0..1).
    fn normalized(&self, position: Point<Pixels>) -> Option<(f32, f32)> {
        let bounds = self.image_bounds.get()?;
        Some((
            (position.x - bounds.origin.x) / bounds.size.width,
            (position.y - bounds.origin.y) / bounds.size.height,
        ))
    }

    fn press(&mut self, position: Point<Pixels>) {
        let Some((x, y)) = self.normalized(position) else {
            return;
        };
        if self.fixed_crop() {
            self.press_base((x, y));
            return;
        }
        let Some(bounds) = self.image_bounds.get() else {
            return;
        };
        let crop = self.crop;
        let corners = [
            (crop.x, crop.y),
            (crop.x + crop.w, crop.y),
            (crop.x + crop.w, crop.y + crop.h),
            (crop.x, crop.y + crop.h),
        ];
        let near = corners.iter().position(|&(cx, cy)| {
            let dx = (cx - x) * (bounds.size.width / px(1.));
            let dy = (cy - y) * (bounds.size.height / px(1.));
            dx.abs() <= HANDLE_GRAB && dy.abs() <= HANDLE_GRAB
        });
        self.gesture = match near {
            Some(corner) => Gesture::Crop(CropDrag::Corner(corner)),
            None if (crop.x..crop.x + crop.w).contains(&x)
                && (crop.y..crop.y + crop.h).contains(&y) =>
            {
                Gesture::Crop(CropDrag::Move {
                    from: (x, y),
                    start: crop,
                })
            }
            None => Gesture::None,
        };
    }

    fn drag_to(&mut self, position: Point<Pixels>) {
        let Some((x, y)) = self.normalized(position) else {
            return;
        };
        let drag = match self.gesture {
            Gesture::None => return,
            Gesture::Base(drag) => return self.drag_base((x, y), drag),
            Gesture::Crop(drag) => drag,
        };
        let (x, y) = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
        match drag {
            CropDrag::Move { from, start } => {
                self.crop = CropRect {
                    x: start.x + x - from.0,
                    y: start.y + y - from.1,
                    ..start
                }
                .clamped();
            }
            CropDrag::Corner(corner) => {
                if let Some(crop) = self.ratio_corner_drag(corner, (x, y)) {
                    self.crop = crop;
                    return;
                }
                let crop = self.crop;
                let (mut left, mut top) = (crop.x, crop.y);
                let (mut right, mut bottom) = (crop.x + crop.w, crop.y + crop.h);
                let min = CropRect::MIN_SIDE;
                match corner {
                    0 => (left, top) = (x.min(right - min), y.min(bottom - min)),
                    1 => (right, top) = (x.max(left + min), y.min(bottom - min)),
                    2 => (right, bottom) = (x.max(left + min), y.max(top + min)),
                    _ => (left, bottom) = (x.min(right - min), y.max(top + min)),
                }
                self.crop = CropRect {
                    x: left,
                    y: top,
                    w: right - left,
                    h: bottom - top,
                }
                .clamped();
            }
        }
    }

    fn release(&mut self) {
        self.gesture = Gesture::None;
    }
}

impl QiroApp {
    /// Open the editor on a pending photo attachment.
    pub(super) fn open_photo_editor(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(item) = self.tray_item(index) else {
            return;
        };
        // A held Send takes the tray once its renders land, which would
        // close this editor and lose its edits without a word.
        if self.pending_send().send_is_held() {
            self.set_note(super::status_note::StatusNote::silent(qiro::lang::tr(
                qiro::lang::keys::Q_OPS_PHOTOS_ARE_SENDING,
            )));
            cx.notify();
            return;
        }
        let render = self
            .pending_attachments()
            .get(index)
            .and_then(|attachment| attachment.extras.photo_render().cloned());
        if let Some(render) = render {
            let view = self
                .session()
                .map(|s| s.view_generation)
                .unwrap_or_default();
            self.viewer
                .photo_editor
                .defer(super::viewer_state::DeferredOpen { render, view });
            cx.notify();
            return;
        }
        self.viewer.photo_editor.clear_deferred();
        self.open_photo_editor_for(item, cx);
    }

    /// Open the editor on the open tray's photo at `path`.
    pub(super) fn open_photo_editor_on(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        let index = self
            .pending_attachments()
            .iter()
            .position(|attachment| attachment.path == path);
        if let Some(item) = index.and_then(|index| self.tray_item(index)) {
            self.open_photo_editor_for(item, cx);
        }
    }

    fn open_photo_editor_for(&mut self, item: TrayItem, cx: &mut Context<Self>) {
        let path = item.path.clone();
        self.decode_image_then(
            path,
            move |this, result, cx| {
                match result {
                    Ok(pixels) => {
                        // Another editor opened while this one decoded: keep
                        // it. A photo sent or removed meanwhile has no editor.
                        if this.viewer.photo_editor.is_none()
                            && this.composer_sends.holds_item(&item)
                        {
                            this.viewer
                                .photo_editor
                                .open(PhotoEditor::new(EditorPurpose::Attachment(item), pixels));
                        }
                    }
                    Err(_) => this.set_note(StatusNote::error(tr(
                        keys::Q_MISC_COULDNT_OPEN_THIS_IMAGE_FOR,
                    ))),
                }
                cx.notify();
            },
            cx,
        );
    }

    pub(super) fn close_photo_editor(&mut self, cx: &mut Context<Self>) {
        self.viewer.photo_editor.close();
        cx.notify();
    }

    pub(super) fn photo_editor_mut(
        &mut self,
        edit: impl FnOnce(&mut PhotoEditor),
        cx: &mut Context<Self>,
    ) {
        if let Some(editor) = self.viewer.photo_editor.as_mut() {
            edit(editor);
            cx.notify();
        }
    }

    /// The crop's overlay: the picture in the middle, the bar below. Paint
    /// has the story editor's layer instead.
    pub(super) fn photo_editor_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        // A profile photo crop opens over the dialog it came from, in a
        // dialog of its own (`photo_editor_profile.rs`).
        if self.viewer.photo_editor.as_ref()?.is_profile() {
            return None;
        }
        self.photo_editor_overlay_body(cx)
    }

    /// `photo_editor_overlay` past its cheap check. A debug build reserves this
    /// builder's whole frame on entry, so frames that show nothing skip
    /// it (docs/decisions/main-thread-stack.md).
    /// The outer function repeats this body's first check; keep the two in step.
    #[inline(never)]
    pub(super) fn photo_editor_overlay_body(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let editor = self
            .viewer
            .photo_editor
            .as_ref()
            .filter(|editor| !editor.is_painting())?;
        let app = cx.entity().downgrade();
        let preview = editor.preview.clone();
        let preview_size = preview.size(0);
        let (preview_w, preview_h) = (preview_size.width.0 as f32, preview_size.height.0 as f32);
        let crop = editor.crop;
        let image_bounds = editor.image_bounds.clone();
        let base = editor
            .base
            .as_ref()
            .map(|(item, preview)| (editor.item_rect(item), Arc::clone(preview)));
        let base_selected = editor.base_selected;
        let painted = editor.painted.as_ref().map(|painted| Arc::clone(painted));
        let is_set = editor.is_set();
        let round_crop = editor.is_profile();
        let corner_multiplier = editor.corners().multiplier();
        let surface = canvas(
            move |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                // Fit the picture into the canvas.
                // Fit (and scale small pictures up), like Telegram Desktop.
                let scale =
                    (bounds.size.width / px(preview_w)).min(bounds.size.height / px(preview_h));
                let fit_size = size(px(preview_w * scale), px(preview_h * scale));
                let origin = point(
                    bounds.origin.x + (bounds.size.width - fit_size.width) / 2.,
                    bounds.origin.y + (bounds.size.height - fit_size.height) / 2.,
                );
                let fit = Bounds {
                    origin,
                    size: fit_size,
                };
                image_bounds.set(Some(fit));
                let _ = window.paint_image(fit, fit, Corners::default(), preview, 0, false);
                let at = |(x, y): (f32, f32)| {
                    point(
                        origin.x + fit_size.width * x,
                        origin.y + fit_size.height * y,
                    )
                };
                // The picked image may reach past the canvas; it is cut at
                // the edge, as the render cuts it.
                window.with_content_mask(Some(ContentMask::rect(fit)), |window| {
                    if let Some(((left, top, w, h), picture)) = base {
                        let item_bounds =
                            Bounds::from_corners(at((left, top)), at((left + w, top + h)));
                        paint_editor_item(window, item_bounds, picture, base_selected);
                    }
                    if let Some(painted) = painted {
                        let _ = window.paint_image(fit, fit, Corners::default(), painted, 0, false);
                    }
                });
                // Outside the crop is shaded: what shows is what will be sent.
                {
                    let shade = gpui_kit::black().opacity(0.55);
                    let crop_bounds = Bounds::from_corners(
                        at((crop.x, crop.y)),
                        at((crop.x + crop.w, crop.y + crop.h)),
                    );
                    for band in [
                        Bounds::from_corners(fit.origin, point(fit.right(), crop_bounds.top())),
                        Bounds::from_corners(
                            point(fit.left(), crop_bounds.bottom()),
                            fit.bottom_right(),
                        ),
                        Bounds::from_corners(
                            point(fit.left(), crop_bounds.top()),
                            point(crop_bounds.left(), crop_bounds.bottom()),
                        ),
                        Bounds::from_corners(
                            point(crop_bounds.right(), crop_bounds.top()),
                            point(fit.right(), crop_bounds.bottom()),
                        ),
                    ] {
                        window.paint_quad(fill(band, shade));
                    }
                    if round_crop {
                        // The photo is shown round (`CropType::Ellipse`).
                        window.paint_quad(quad(
                            crop_bounds,
                            Corners::all(crop_bounds.size.width / 2.),
                            gpui_kit::transparent_black(),
                            px(1.5),
                            gpui_kit::white().opacity(0.9),
                            BorderStyle::Solid,
                        ));
                    }
                    if is_set {
                        // The fixed sticker frame, rounded like the corners
                        // choice; no handles, as it can't be dragged.
                        let radius =
                            crop_bounds.size.width.min(crop_bounds.size.height) * corner_multiplier;
                        window.paint_quad(quad(
                            crop_bounds,
                            Corners::all(radius),
                            gpui_kit::transparent_black(),
                            px(1.),
                            gpui_kit::white().opacity(0.8),
                            BorderStyle::Solid,
                        ));
                    } else {
                        window.paint_quad(outline(
                            crop_bounds,
                            gpui_kit::white(),
                            BorderStyle::Solid,
                        ));
                        for corner in [
                            crop_bounds.origin,
                            crop_bounds.top_right(),
                            crop_bounds.bottom_right(),
                            crop_bounds.bottom_left(),
                        ] {
                            window.paint_quad(fill(
                                Bounds::centered_at(corner, size(px(10.), px(10.))),
                                gpui_kit::white(),
                            ));
                        }
                    }
                }
                window.set_cursor_style(CursorStyle::PointingHand, &hitbox);
                let down_app = app.clone();
                let down_hitbox = hitbox.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble
                        && event.button == MouseButton::Left
                        && down_hitbox.is_hovered(window)
                    {
                        let position = event.position;
                        let _ = down_app.update(cx, |this, cx| {
                            this.photo_editor_mut(|editor| editor.press(position), cx)
                        });
                    }
                });
                let move_app = app.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble
                        && event.pressed_button == Some(MouseButton::Left)
                    {
                        let position = event.position;
                        let _ = move_app.update(cx, |this, cx| {
                            this.photo_editor_mut(|editor| editor.drag_to(position), cx)
                        });
                    }
                });
                let up_app = app.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
                        let _ = up_app.update(cx, |this, cx| {
                            this.photo_editor_mut(PhotoEditor::release, cx)
                        });
                    }
                });
                if is_set {
                    // The wheel zooms the picked image (tdesktop's scene
                    // zoom in the sticker editor).
                    let wheel_hitbox = hitbox.clone();
                    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                        if phase == DispatchPhase::Bubble && wheel_hitbox.is_hovered(window) {
                            let delta = event.delta.pixel_delta(px(20.)).y / px(1.);
                            let _ = app.update(cx, |this, cx| {
                                this.photo_editor_mut(|editor| editor.zoom_base(delta), cx)
                            });
                        }
                    });
                }
            },
        )
        .size_full();

        Some(
            div()
                .id("photo-editor")
                .absolute()
                .inset_0()
                .occlude()
                .text_color(gpui_kit::white())
                .child(editor.backdrop.element())
                .child(
                    div()
                        .absolute()
                        .left(px(MARGIN))
                        .right(px(MARGIN))
                        .top(px(MARGIN + TITLE_ROOM))
                        .bottom(px(MARGIN_BOTTOM))
                        .child(surface),
                )
                // tdesktop `photoEditorAbout`: what happens with the photo.
                .children(editor.contact_photo().and_then(|(user_id, mode)| {
                    let name = self.session()?.user(user_id)?.display_name();
                    Some(
                        div()
                            .absolute()
                            .left(px(10.))
                            .right(px(10.))
                            .top(px(12.))
                            .text_center()
                            .text_sm()
                            .child(mode.confirm_text(&name)),
                    )
                }))
                .child(
                    div()
                        .absolute()
                        .left(px(MARGIN))
                        .right(px(MARGIN))
                        .bottom(px(MARGIN))
                        .flex()
                        .justify_center()
                        .child(self.photo_editor_crop_bar(editor, cx)),
                )
                .into_any_element(),
        )
    }
}

/// A placed picture, with a dashed frame and a resize handle when selected.
fn paint_editor_item(
    window: &mut Window,
    item_bounds: Bounds<Pixels>,
    picture: Arc<RenderImage>,
    selected: bool,
) {
    let _ = window.paint_image(
        item_bounds,
        item_bounds,
        Corners::default(),
        picture,
        0,
        false,
    );
    if selected {
        window.paint_quad(outline(item_bounds, gpui_kit::white(), BorderStyle::Dashed));
        window.paint_quad(fill(
            Bounds::centered_at(item_bounds.bottom_right(), size(px(12.), px(12.))),
            gpui_kit::white(),
        ));
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "photo_editor_tests.rs"]
mod tests;
