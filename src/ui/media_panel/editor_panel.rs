//! The panel over the photo and story editors (Telegram Desktop
//! `StickersPanelController`): stickers and mask sets with a "Photo" button
//! on top, or only emoji while a text is typed.

#![deny(clippy::indexing_slicing)]

use super::*;
use crate::ui::status_note::StatusNote;
use crate::ui::story_editor::{Stage, load_photo};

/// tdesktop `stickersPhotoButton*`.
const PHOTO_BUTTON_HEIGHT: f32 = 36.;
const PHOTO_BUTTON_SKIP: f32 = 10.;

impl QiroApp {
    /// A text is being typed in the editor: the panel gives emoji for it.
    pub(super) fn scene_text_wants_emoji(&self) -> bool {
        self.pickers.media_panel.for_editor()
            && self.scene_editor().is_some_and(|editor| editor.is_typing())
    }

    pub(super) fn push_add_photo(&self, rows: &mut Vec<PanelRow>) {
        if self.pickers.media_panel.for_editor() {
            rows.push(PanelRow::AddPhoto);
        }
    }

    /// The Masks tab: every installed set, or those whose title or emoji
    /// match the search.
    pub(super) fn build_mask_rows(&self, query: &str) -> (Vec<PanelRow>, Vec<PanelSection>) {
        let mut rows = Vec::new();
        let mut sections = Vec::new();
        let Some(session) = self.session() else {
            return (rows, sections);
        };
        let masks = &session.stickers.masks;
        let wanted = query.to_lowercase();
        if query.is_empty() {
            self.push_add_photo(&mut rows);
        }
        let sets = masks.installed.items();
        for set in sets {
            let title: SharedString = if set.title.is_empty() {
                set.name.clone().into()
            } else {
                set.title.clone().into()
            };
            let source = StickerSource::Mask(set.id);
            let whole = title.to_lowercase().contains(&wanted);
            let cells: Vec<PanelCell> = masks
                .set_stickers(set.id)
                .iter()
                .enumerate()
                .filter(|(_, item)| whole || item.emoji.contains(query))
                .map(|(ix, _)| PanelCell::Sticker { source, ix })
                .collect();
            if cells.is_empty() && !whole {
                continue;
            }
            sections.push(PanelSection {
                label: title.clone(),
                icon: SectionIcon::Set(source),
                first_row: rows.len(),
            });
            rows.push(PanelRow::Header {
                label: title,
                set_id: None,
            });
            push_grid(&mut rows, cells, STICKER_COLS, true);
        }
        if query.is_empty() && sets.is_empty() && !masks.installed.is_loading() {
            let line = if masks.installed.error().is_some() {
                tr(keys::Q_MISC_COULD_NOT_LOAD_MASKS)
            } else {
                tr(keys::Q_MISC_NO_MASKS_INSTALLED)
            };
            rows.push(PanelRow::Header {
                label: line.into(),
                set_id: None,
            });
        }
        (rows, sections)
    }

    /// The gear at the end of the Masks tab's footer.
    pub(super) fn manage_masks_chip(&self, inks: &PanelInks, cx: &mut Context<Self>) -> AnyElement {
        section_chip(
            "panel-manage-masks",
            Icon::new(gpui_kit::assets::IconName::Settings)
                .size(px(20.))
                .into_any_element(),
            tr(keys::Q_MISC_MANAGE_MASKS).into(),
            true,
            false,
            inks.hover,
            cx.listener(|this, _, _, cx| this.open_mask_sets(cx)),
            cx,
        )
        .text_color(inks.weak)
        .into_any_element()
    }

    /// "Photo": a picture from the computer as an item on the canvas.
    pub(super) fn editor_photo_button(
        &self,
        inks: &PanelInks,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (hover, plate) = (inks.plate, inks.chosen);
        let label = tr(keys::ATTACH_PHOTO);
        div()
            .w_full()
            .pt(px(PHOTO_BUTTON_SKIP))
            .flex()
            .justify_center()
            .child(
                div()
                    .id("editor-panel-photo")
                    .debug_selector(|| "editor-panel-photo".to_string())
                    .h(px(PHOTO_BUTTON_HEIGHT))
                    .pl(px(6.))
                    .pr(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .rounded(px(16.))
                    .bg(plate)
                    .hover(move |style| style.bg(hover))
                    .cursor_pointer()
                    .text_size(px(14.))
                    .font_bold()
                    .text_color(inks.text)
                    .role(gpui_kit::Role::Button)
                    .aria_label(label)
                    .tab_index(0)
                    .child(Icon::empty().path("icons/editor/camera.svg").size(px(24.)))
                    .child(label.to_uppercase())
                    .on_click(cx.listener(|this, _, _, cx| this.pick_editor_photo(cx))),
            )
            .into_any_element()
    }

    /// Ask for a picture; the wait is the editor's, so closing the editor
    /// ends it.
    fn pick_editor_photo(&mut self, cx: &mut Context<Self>) {
        let Some(asked) = self
            .scene_editor()
            .filter(|editor| matches!(editor.stage, Stage::Editing))
            .map(|editor| editor.composer_id)
        else {
            return;
        };
        self.close_editor_panel(cx);
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr(keys::ATTACH_PHOTO).into()),
        });
        let task = self.spawn_scoped(cx, async move |this, cx| {
            let path = match picker.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                _ => None,
            };
            let picked = match path {
                Some(path) => Some(
                    cx.background_executor()
                        .spawn(async move { load_photo(&path) })
                        .await,
                ),
                None => None,
            };
            let _ = this.update(cx, |this, cx| {
                let Some(editor) = this
                    .scene_editor_mut()
                    .filter(|editor| editor.composer_id == asked)
                else {
                    return;
                };
                editor.picking_ended();
                let failed = match picked {
                    Some(Some(pixels)) => !editor.place_photo(pixels),
                    Some(None) => true,
                    None => false,
                };
                if failed {
                    this.set_note(StatusNote::error(tr(
                        keys::Q_MISC_COULDNT_OPEN_THIS_IMAGE_FOR,
                    )));
                }
                cx.notify();
            });
        });
        if let Some(editor) = self.scene_editor_mut() {
            editor.stage = Stage::PickingPhoto { task };
        }
        cx.notify();
    }
}
