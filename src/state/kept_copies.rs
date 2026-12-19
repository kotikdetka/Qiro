//! Session side of Qiro's "Deleted" (`crate::kept_history`): a message
//! someone else deletes stays in the loaded chat and is copied, and the
//! text a message had before an edit is kept.

use super::Session;
use crate::ids::{ChatId, MessageId};
use crate::kept_history::{self, KeptCopy};
use crate::state::history_types::HistoryMessage;
use crate::telegram::MessageContent;

fn full_text(content: &MessageContent) -> String {
    match content {
        MessageContent::Text(text) => text.text.clone(),
        other => other.preview(),
    }
}

fn now() -> i32 {
    i32::try_from(crate::local_time::now_unix()).unwrap_or(i32::MAX)
}

impl Session {
    fn kept_copy(&self, chat_id: i64, message: &HistoryMessage, text: String) -> KeptCopy {
        KeptCopy {
            chat_id,
            message_id: message.id.0,
            sender_name: message
                .sender
                .map(|sender| self.sender_label(sender))
                .unwrap_or_default(),
            chat_title: self
                .chats
                .get(&chat_id)
                .map(|chat| chat.title.clone())
                .unwrap_or_default(),
            date: message.date,
            text,
            at: now(),
        }
    }

    /// Of the `ids` TDLib deleted, the ones to drop from the views: a
    /// loaded message someone else wrote is kept as a copy and stays.
    pub(crate) fn keep_deleted_rows(
        &mut self,
        chat_id: ChatId,
        ids: Vec<MessageId>,
        permanent: bool,
    ) -> Vec<MessageId> {
        if !permanent || !kept_history::saves_deleted() {
            return ids;
        }
        let mut gone = Vec::with_capacity(ids.len());
        for id in ids {
            let copy = self
                .histories
                .get(&chat_id.0)
                .and_then(|history| history.messages.get(&id.0))
                .filter(|message| kept_history::should_keep(chat_id.0, id.0, message.is_outgoing))
                .map(|message| self.kept_copy(chat_id.0, message, full_text(&message.content)));
            match copy {
                Some(copy) => kept_history::keep_deleted(copy),
                None => gone.push(id),
            }
        }
        gone
    }

    /// Before `new` replaces a loaded message's content: keep the old text.
    pub(crate) fn keep_edited_text(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        new: &MessageContent,
    ) {
        if !kept_history::saves_edited() {
            return;
        }
        let copy = self
            .histories
            .get(&chat_id.0)
            .and_then(|history| history.messages.get(&message_id.0))
            .filter(|message| full_text(&message.content) != full_text(new))
            .map(|message| self.kept_copy(chat_id.0, message, full_text(&message.content)));
        if let Some(copy) = copy {
            kept_history::keep_edit(copy);
        }
    }
}
