//! The shared emoji / sticker panel over the story editor: a pick lands on
//! the canvas as an item in the middle (tdesktop's editor stickers panel),
//! or, while a text is typed, an emoji goes into the text.
#![deny(clippy::indexing_slicing)]

use super::paint::new_scene_file;
use super::{Panel, StoryEditor, TextEdit};
use crate::ui::app::QiroApp;
use crate::ui::media_panel::PanelTab;
use crate::ui::status_note::StatusNote;
use gpui_kit::*;
use image::RgbaImage;
use qiro::lang::{keys, tr};
use qiro::story_scene::geometry::media_item_width;
use qiro::story_scene::{ImageItem, ItemKind, StickerItem as SceneSticker};
use qiro::telegram::envelope::StickerItem;
use std::sync::Arc;

/// Emoji are drawn this many pixels wide.
const EMOJI_EDGE: f64 = 256.0;

impl StoryEditor {
    /// A picture placed as a new item, half the canvas wide at most.
    fn place_picture(&mut self, kind: ItemKind, pixels: &RgbaImage) {
        let (w, h) = pixels.dimensions();
        let aspect = f64::from(h.max(1)) / f64::from(w.max(1));
        let width = media_item_width(aspect).min(qiro::story_scene::geometry::default_item_width());
        self.add_centered(kind, aspect, width);
        self.trim_cache();
    }

    /// An emoji drawn as a picture item.
    pub(super) fn place_emoji(&mut self, pixels: RgbaImage) {
        let file = new_scene_file(&self.work_dir, "emoji");
        let kind = ItemKind::Image(ImageItem { file: file.clone() });
        self.place_picture(kind, &pixels);
        self.keep_file(file, pixels);
    }

    /// A sticker's still picture placed as a sticker item.
    pub(super) fn place_sticker(&mut self, sticker: SceneSticker, pixels: RgbaImage) {
        let document = sticker.document_id;
        self.place_picture(ItemKind::Sticker(sticker), &pixels);
        self.assets.stickers.insert(document, Arc::new(pixels));
    }
}

/// An emoji as a picture: the system's colour emoji where it can draw
/// them, the editor's own text drawing elsewhere.
fn emoji_pixels(emoji: &str) -> Option<RgbaImage> {
    crate::ui::editor_art::rasterize_emoji(emoji, EMOJI_EDGE).or_else(|| {
        let text = qiro::story_scene::TextItem {
            text: emoji.to_owned(),
            color: qiro::story_scene::Rgba::WHITE,
            font_size: EMOJI_EDGE * 0.8,
            style: qiro::story_scene::TextStyle::Plain,
            typeface: qiro::story_scene::Typeface::Default,
            align: qiro::story_scene::Alignment::Center,
        };
        super::raster::pixmap_to_rgba(&super::text_draw::draw_text(&text, 1.0)?)
    })
}

impl QiroApp {
    /// Picks from the panel go to the editor.
    pub(in crate::ui) fn story_editor_panel_active(&self) -> bool {
        self.story_editor_in_front()
            && self
                .stories
                .editor
                .as_ref()
                .is_some_and(|editor| editor.panel == Panel::Media)
            && self.pickers.media_panel.is_open()
            && self.pickers.media_panel.reaction().is_none()
            && self.pickers.media_panel.status().is_none()
    }

    /// The Stickers button (and, while typing, the emoji button).
    pub(in crate::ui) fn toggle_story_editor_panel(
        &mut self,
        tab: PanelTab,
        cx: &mut Context<Self>,
    ) {
        if self.story_editor_panel_active() {
            if let Some(editor) = self.stories.editor.as_deref_mut() {
                editor.panel = Panel::None;
            }
            self.close_media_panel(cx);
            return;
        }
        if let Some(editor) = self.stories.editor.as_deref_mut() {
            editor.panel = Panel::Media;
        }
        self.open_media_panel(tab, cx);
    }

    /// An emoji picked in the panel. `true` when it went to the editor.
    pub(in crate::ui) fn route_story_editor_emoji(
        &mut self,
        emoji: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.story_editor_panel_active() {
            return false;
        }
        let typing = self
            .stories
            .editor
            .as_ref()
            .is_some_and(|editor| !matches!(editor.text, TextEdit::None));
        if typing {
            self.stories.editor_text.update(cx, |input, cx| {
                input.replace(emoji, window, cx);
                input.focus(window, cx);
            });
            return true;
        }
        match emoji_pixels(emoji) {
            Some(pixels) => {
                if let Some(editor) = self.stories.editor.as_deref_mut() {
                    editor.place_emoji(pixels);
                    editor.panel = Panel::None;
                }
                self.close_media_panel(cx);
            }
            None => self.set_note(StatusNote::error(tr(keys::Q_MISC_COULDNT_DRAW_THAT_EMOJI))),
        }
        cx.notify();
        true
    }

    /// A sticker or custom emoji picked in the panel. `true` when it went
    /// to the editor; a sticker not downloaded yet is fetched first.
    pub(in crate::ui) fn route_story_editor_sticker(
        &mut self,
        item: &StickerItem,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.story_editor_panel_active() {
            return false;
        }
        let roots = self.media_display_roots();
        let path = self
            .session()
            .and_then(|session| {
                session
                    .media
                    .files
                    .get(&item.file_id.0)?
                    .usable_path()
                    .map(str::to_string)
            })
            .and_then(|path| qiro::local_path::sandboxed_display_path(&path, &roots));
        let Some(path) = path else {
            if let Some(live) = self.live.as_mut() {
                let _ = live.driver.download_file(item.file_id, 16);
            }
            self.set_note(StatusNote::silent(tr(keys::Q_MISC_DOWNLOADING_THE_STICKER)));
            cx.notify();
            return true;
        };
        let sticker = SceneSticker {
            document_id: item.id,
            file_id: item.file_id.0,
            set_name: String::new(),
            set_id: item.set_id,
            set_hash: 0,
        };
        let format = item.format;
        let asked = self.stories.composer.id;
        if let Some(editor) = self.stories.editor.as_deref_mut() {
            editor.panel = Panel::None;
        }
        self.close_media_panel(cx);
        self.run_off_ui_scoped_then(
            move || crate::ui::editor_art::sticker_pixels(std::path::Path::new(&path), format),
            move |this, pixels, cx| {
                let editor = this
                    .stories
                    .editor
                    .as_deref_mut()
                    .filter(|editor| editor.composer_id == asked);
                match (editor, pixels) {
                    (Some(editor), Some(pixels)) => editor.place_sticker(sticker, pixels),
                    (Some(_), None) => {
                        this.set_note(StatusNote::error(tr(keys::Q_MISC_COULDNT_USE_THAT_STICKER)))
                    }
                    (None, _) => {}
                }
                cx.notify();
            },
            cx,
        );
        true
    }
}
