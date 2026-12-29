//! The mini chat's requests (a long press on a chat). Read-only: no
//! `openChat` and no `viewMessages`, so nothing is marked read.
use super::*;
use crate::ids::{ChatId, MessageId, RequestId};
use crate::state::RequestPurpose;
use crate::telegram::requests::get_chat_history;

/// Chats whose pages are kept.
const KEPT: usize = 8;

impl<S: JsonSender> ConnectDriver<S> {
    /// The mini chat of `chat_id` opens: its newest page is asked for and
    /// older ones held from before go. Deduped while a page is in flight.
    pub fn fetch_chat_preview_history(
        &mut self,
        chat_id: ChatId,
    ) -> Result<Option<RequestId>, ConnectSendError> {
        if !self.chats_path_active() {
            return Err(ConnectSendError::InvalidRequest);
        }
        let purpose = RequestPurpose::GetChatPreview;
        if self.session.requests.has_purpose_for_chat(purpose, chat_id) {
            return Ok(None);
        }
        let previews = &mut self.session.chat_list.chat_preview_fetch;
        if previews.len() >= KEPT {
            previews.clear();
        }
        previews.remove(&chat_id);
        self.ask_chat_preview(chat_id, MessageId(0)).map(Some)
    }

    /// The next older page of an open mini chat; `Ok(None)` while one is on
    /// the way and past the first message.
    pub fn fetch_chat_preview_older(
        &mut self,
        chat_id: ChatId,
    ) -> Result<Option<RequestId>, ConnectSendError> {
        if !self.chats_path_active() {
            return Err(ConnectSendError::InvalidRequest);
        }
        match self.session.chat_preview_older_from(chat_id) {
            Some(from) => self.ask_chat_preview(chat_id, from).map(Some),
            None => Ok(None),
        }
    }

    fn ask_chat_preview(
        &mut self,
        chat_id: ChatId,
        from: MessageId,
    ) -> Result<RequestId, ConnectSendError> {
        let extra = self
            .session
            .request(RequestPurpose::GetChatPreview, Some(chat_id));
        let limit = PREVIEW_HISTORY_LIMIT;
        let sent = self
            .sender
            .send_json(&get_chat_history(extra, chat_id, from, 0, limit, false));
        let previews = &mut self.session.chat_list.chat_preview_fetch;
        let preview = previews.entry(chat_id).or_default();
        match sent {
            Ok(()) => preview.begin_with(extra),
            Err(err) => {
                preview.fail(err.stage_line());
                self.session.requests.take(extra);
                return Err(err);
            }
        }
        Ok(extra)
    }

    /// The pictures and custom emoji of an open mini chat's `messages`
    /// download as an open chat's do.
    pub fn fetch_chat_preview_media(
        &mut self,
        chat_id: ChatId,
        messages: &[crate::state::HistoryMessage],
    ) -> Result<(), ConnectSendError> {
        if !self.chats_path_active() {
            return Ok(());
        }
        let emoji = self.session.custom_emoji_in(messages);
        let mut ask = self.session.unresolved_custom_emoji_ids(emoji.clone());
        ask.truncate(100);
        self.lookup_custom_emoji(&ask)?;
        let (mut thumbs, whole) = self.session.preview_files(chat_id, messages);
        thumbs.extend(self.session.custom_emoji_files_for(&emoji));
        self.download_thumbnails(&thumbs);
        for file in whole {
            self.download_file(file, AUTO_MEDIA_DOWNLOAD_PRIORITY)?;
        }
        Ok(())
    }
}
