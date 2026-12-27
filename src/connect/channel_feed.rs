//! The feed's requests: one page of one source at a time. Read-only, as
//! the chat-list peek: no `openChat`, so nothing is marked read.
use super::*;
use crate::channel_feed::PAGE;
use crate::ids::ChatId;
use crate::state::RequestPurpose;
use crate::telegram::requests::get_chat_history;

impl<S: JsonSender> ConnectDriver<S> {
    /// Ask for the next page of a source of the feed.
    pub fn fetch_feed_page(&mut self, chat: ChatId) -> Result<(), ConnectSendError> {
        if !self.chats_path_active() {
            return Err(ConnectSendError::InvalidRequest);
        }
        let from = self.session.feed_from(chat);
        let extra = self
            .session
            .request(RequestPurpose::GetFeedPage, Some(chat));
        let limit = i32::try_from(PAGE).unwrap_or(i32::MAX);
        let sent = self
            .sender
            .send_json(&get_chat_history(extra, chat, from, 0, limit, false));
        let source = self.session.chat_list.feed.entry(chat).or_default();
        match sent {
            Ok(()) => source.begin_with(extra),
            Err(err) => {
                source.fail(err.stage_line());
                self.session.requests.take(extra);
                return Err(err);
            }
        }
        Ok(())
    }
}
