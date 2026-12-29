//! Sticker outlines (`getStickerOutline`): the silhouette drawn until a
//! sticker's picture is on disk, as Telegram Desktop does with a
//! document's `thumbnailPath`.
use crate::state::*;
use crate::telegram::envelope::{StickerItem, StickerOutline};
use std::sync::Arc;

/// The outline of one sticker file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutlineStage {
    /// `getStickerOutline` is out as this request.
    Asking(RequestId),
    Known(Arc<StickerOutline>),
    /// Telegram sent no outline for this sticker.
    Missing,
}

/// The outlines asked for, by sticker file id.
// shortcut: kept for the session (about 1 KB each); evict when someone
// scrolls through tens of thousands of stickers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StickerOutlines(HashMap<i32, OutlineStage>);

impl StickerOutlines {
    pub fn get(&self, file: FileId) -> Option<&Arc<StickerOutline>> {
        match self.0.get(&file.0)? {
            OutlineStage::Known(outline) => Some(outline),
            OutlineStage::Asking(_) | OutlineStage::Missing => None,
        }
    }

    pub(crate) fn asked(&mut self, file: FileId, request: RequestId) {
        self.0.insert(file.0, OutlineStage::Asking(request));
    }

    /// The answer (`None`: an error) of the request `file` waits for.
    pub(crate) fn answered(
        &mut self,
        file: FileId,
        request: Option<RequestId>,
        outline: Option<StickerOutline>,
    ) {
        let Some(stage) = self.0.get_mut(&file.0) else {
            return;
        };
        if matches!(stage, OutlineStage::Asking(asked) if Some(*asked) == request) {
            *stage = match outline {
                Some(outline) if !outline.paths.is_empty() => {
                    OutlineStage::Known(Arc::new(outline))
                }
                _ => OutlineStage::Missing,
            };
        }
    }

    /// Put an outline in by hand (offline demos).
    pub fn set(&mut self, file: FileId, outline: StickerOutline) {
        self.0
            .insert(file.0, OutlineStage::Known(Arc::new(outline)));
    }
}

impl Session {
    fn has_picture(&self, id: FileId) -> bool {
        self.file(id)
            .is_some_and(|file| file.usable_path().is_some())
    }

    /// `file` is a sticker with nothing to draw yet and no outline asked for.
    fn wants_outline(&self, file: FileId, thumb: Option<FileId>) -> bool {
        file.0 != 0
            && !self.stickers.outlines.0.contains_key(&file.0)
            && !self.has_picture(file)
            && !thumb.is_some_and(|thumb| self.has_picture(thumb))
    }

    /// Of `items`, the sticker files whose outline should be asked for.
    pub(crate) fn outlines_wanted<'a>(
        &self,
        items: impl IntoIterator<Item = &'a StickerItem>,
    ) -> Vec<FileId> {
        items
            .into_iter()
            .filter(|item| self.wants_outline(item.file_id, item.thumb_file_id))
            .map(|item| item.file_id)
            .collect()
    }

    /// The outlines the composer's suggestions and the open chat's stickers
    /// show until their pictures land.
    pub(crate) fn outlines_in_view(&self) -> Vec<FileId> {
        let mut ids = self.outlines_wanted(&self.stickers.stickers.suggestions);
        ids.extend(
            self.open_chat_id()
                .and_then(|id| self.histories.get(&id.0))
                .into_iter()
                .flat_map(|history| history.messages.values())
                .filter_map(|message| match &message.content {
                    crate::telegram::envelope::MessageContent::Sticker(sticker)
                        if self.wants_outline(sticker.file_id, sticker.thumb_file_id) =>
                    {
                        Some(sticker.file_id)
                    }
                    _ => None,
                }),
        );
        ids.sort_by_key(|id| id.0);
        ids.dedup();
        ids
    }

    /// The pictures the composer's sticker suggestions wait for. They are on
    /// screen right now, so they download ahead of the chat's thumbnails.
    pub(crate) fn suggestion_file_ids_to_download(&self) -> Vec<FileId> {
        self.stickers
            .stickers
            .suggestions
            .iter()
            .filter_map(StickerItem::display_file_id)
            .filter(|id| self.should_download(*id))
            .collect()
    }
}
