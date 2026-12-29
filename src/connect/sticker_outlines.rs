//! Connect driver: sticker outlines, the silhouettes shown until a
//! sticker's picture is on disk.
use super::*;
use crate::ids::FileId;
use crate::state::{RequestPurpose, StickersPurpose};
use crate::telegram::envelope::StickerItem;
use crate::telegram::requests::get_sticker_outline;

impl<S: JsonSender> ConnectDriver<S> {
    /// Ask for the outlines of `items` that have nothing to draw yet.
    pub fn ensure_sticker_outlines(
        &mut self,
        items: &[StickerItem],
    ) -> Result<(), ConnectSendError> {
        if !self.chats_path_active() {
            return Ok(());
        }
        let files = self.session.outlines_wanted(items);
        self.ask_sticker_outlines(files)
    }

    /// `getStickerOutline` answers from memory, without the network.
    pub(super) fn ask_sticker_outlines(
        &mut self,
        files: Vec<FileId>,
    ) -> Result<(), ConnectSendError> {
        for file in files {
            let extra = self.session.request(
                RequestPurpose::Stickers(StickersPurpose::GetStickerOutline { file_id: file.0 }),
                None,
            );
            if let Err(err) = self.sender.send_json(&get_sticker_outline(extra, file)) {
                self.session.requests.take(extra);
                return Err(err);
            }
            self.session.stickers.outlines.asked(file, extra);
        }
        Ok(())
    }
}
