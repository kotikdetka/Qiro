//! The mini chat a long press on a chat opens: a chat's messages from the
//! newest back, a page at a time, with nothing opened or marked read.
use super::*;
use crate::ids::{ChatId, FileId, MessageId, RequestId};
use crate::settings::AutoDownloadKind;
use crate::telegram::envelope::ParsedMessage;

impl Session {
    pub(super) fn apply_chat_preview_page(
        &mut self,
        chat: ChatId,
        request: RequestId,
        page: Vec<ParsedMessage>,
    ) {
        for message in &page {
            self.remember_files(&message.files);
        }
        let source = self.chat_list.chat_preview_fetch.entry(chat).or_default();
        crate::channel_feed::add_page(source, request, page);
    }

    /// What the mini chat of `chat` shows, oldest first: its pages, in the
    /// live copy where the history has one, and what came after them.
    ///
    /// shortcut: a message deleted while the mini chat is open stays in it
    /// until it is opened again, unless the history held it.
    pub fn chat_preview_messages(&self, chat: ChatId) -> Vec<HistoryMessage> {
        let history = self.histories.get(&chat.0);
        let held = self
            .chat_list
            .chat_preview_fetch
            .get(&chat)
            .and_then(|fetch| fetch.data())
            .filter(|held| !held.posts.is_empty());
        let Some(held) = held else {
            return history
                .into_iter()
                .flat_map(|history| history.messages.values().cloned())
                .collect();
        };
        let newest = held.posts.first().map_or(0, |post| post.id.0);
        let live = |id: i64| history.and_then(|history| history.messages.get(&id));
        let pages = held.posts.iter().rev().map(|post| {
            live(post.id.0)
                .cloned()
                .unwrap_or_else(|| history_message(post.clone(), false))
        });
        let later = history
            .into_iter()
            .flat_map(|history| history.messages.values())
            .filter(|message| message.id.0 > newest)
            .cloned();
        pages.chain(later).collect()
    }

    /// Where the mini chat's next page starts: its oldest held message.
    /// `None` while a page is on the way, and once the history ended.
    pub fn chat_preview_older_from(&self, chat: ChatId) -> Option<MessageId> {
        let fetch = self.chat_list.chat_preview_fetch.get(&chat)?;
        if fetch.is_loading() {
            return None;
        }
        match fetch.data() {
            Some(held) if held.ended => None,
            Some(held) => Some(held.posts.last().map_or(MessageId(0), |post| post.id)),
            None => Some(MessageId(0)),
        }
    }

    /// The custom emoji of `messages`.
    pub(crate) fn custom_emoji_in(&self, messages: &[HistoryMessage]) -> Vec<i64> {
        let mut ids = Vec::new();
        for message in messages.iter().rev() {
            self.note_message_custom_emoji(message, &mut ids);
        }
        crate::emoji::dedup_in_order(&mut ids);
        ids
    }

    /// The thumbnails of `messages`, and their whole files that download by
    /// themselves in `chat`; as in an open chat, never a video or a GIF.
    pub(crate) fn preview_files(
        &self,
        chat: ChatId,
        messages: &[HistoryMessage],
    ) -> (Vec<FileId>, Vec<FileId>) {
        let (mut thumbs, mut whole) = (Vec::new(), Vec::new());
        for message in messages.iter().rev() {
            self.row_thumb_files(message, &mut thumbs);
            for (kind, file) in super::session_files::auto_download_targets(&message.content) {
                if !matches!(kind, AutoDownloadKind::Video | AutoDownloadKind::Gif)
                    && self.auto_download_file_allowed(chat, kind, file)
                    && self.should_download(file)
                {
                    whole.push(file);
                }
            }
        }
        (thumbs, whole)
    }
}

#[cfg(test)]
#[path = "session_chat_preview_tests.rs"]
mod tests;
