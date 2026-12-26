//! Session side of Qiro's "Deleted" (`crate::kept_history`): a message
//! someone else deletes stays in the chat and is copied, also when its chat
//! was not loaded or Qiro was closed; its row comes back whenever the
//! history around it loads. The text a message had before an edit is kept.

use super::Session;
use super::session_chat_search::history_message;
use crate::ids::{ChatId, MessageId};
use crate::kept_history::{self, KeptCopy};
use crate::state::history_types::HistoryMessage;
use crate::telegram::MessageContent;
use crate::telegram::envelope::{MessageSender, ParsedMessage, parse_message};

pub fn full_text(content: &MessageContent) -> String {
    match content {
        MessageContent::Text(text) => text.text.clone(),
        other => other.preview(),
    }
}

fn now() -> i32 {
    i32::try_from(crate::local_time::now_unix()).unwrap_or(i32::MAX)
}

/// The row a kept copy is shown as once the message itself is gone.
/// shortcut: text only, a photo shows as its label; keep the message's
/// media by remote file id if pictures must come back too.
fn row_of(copy: &KeptCopy) -> Option<HistoryMessage> {
    let sender = match copy.sender {
        Some(MessageSender::User { user_id }) => {
            serde_json::json!({"@type": "messageSenderUser", "user_id": user_id})
        }
        Some(MessageSender::Chat { chat_id }) => {
            serde_json::json!({"@type": "messageSenderChat", "chat_id": chat_id})
        }
        None => serde_json::Value::Null,
    };
    parse_message(&serde_json::json!({
        "@type": "message",
        "id": copy.message_id,
        "chat_id": copy.chat_id,
        "sender_id": sender,
        "date": copy.date,
        "content": {
            "@type": "messageText",
            "text": {"@type": "formattedText", "text": copy.text, "entities": []},
        },
    }))
    .ok()
    .map(|message| history_message(message, false))
}

impl Session {
    /// `copy` with the names its writer and chat have now.
    fn named(&self, copy: KeptCopy) -> KeptCopy {
        KeptCopy {
            sender_name: copy
                .sender
                .map(|sender| self.sender_label(sender))
                .unwrap_or_default(),
            chat_title: self
                .chats
                .get(&copy.chat_id)
                .map(|chat| chat.title.clone())
                .unwrap_or_default(),
            at: now(),
            ..copy
        }
    }

    fn kept_copy(&self, chat_id: i64, message: &HistoryMessage) -> KeptCopy {
        self.named(KeptCopy {
            chat_id,
            message_id: message.id.0,
            sender: message.sender,
            date: message.date,
            text: full_text(&message.content),
            ..KeptCopy::default()
        })
    }

    /// The kept deleted message, as stored or as its row still shows it.
    pub(crate) fn ghost_copy(&self, chat_id: ChatId, message_id: MessageId) -> Option<KeptCopy> {
        kept_history::deleted_in(chat_id.0)
            .into_iter()
            .find(|copy| copy.message_id == message_id.0)
            .map(|copy| self.named(copy))
            .or_else(|| {
                self.reply_target(chat_id, message_id)
                    .map(|message| self.kept_copy(chat_id.0, message))
            })
    }

    /// Of the `ids` TDLib deleted, the ones to drop from the views: a
    /// message someone else wrote is kept as a copy and stays.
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
        let mut kept = Vec::new();
        for id in ids {
            let row = self
                .histories
                .get(&chat_id.0)
                .and_then(|history| history.messages.get(&id.0));
            let outgoing = row.is_some_and(|message| message.is_outgoing);
            let copy = match row {
                Some(message) => Some(self.kept_copy(chat_id.0, message)),
                None => crate::seen_messages::find(chat_id.0, id.0).map(|copy| self.named(copy)),
            };
            match copy.filter(|copy| kept_history::should_keep(copy, outgoing)) {
                Some(copy) => kept.push(copy),
                None => gone.push(id),
            }
        }
        if !kept.is_empty() {
            kept_history::keep_deleted(kept);
            self.restore_kept_rows(chat_id);
        }
        gone
    }

    /// Remember a message someone else wrote, in case it is deleted while
    /// its chat is not loaded.
    pub(crate) fn note_seen_message(&self, message: &ParsedMessage) {
        if !kept_history::saves_deleted()
            || message.is_outgoing
            || message.scheduling_state.is_some()
            || message.self_destruct.is_some()
            || kept_history::is_secret(message.chat_id.0)
            || matches!(message.content, MessageContent::Action(_))
        {
            return;
        }
        crate::seen_messages::note(KeptCopy {
            chat_id: message.chat_id.0,
            message_id: message.id.0,
            sender: message.sender,
            date: message.date,
            text: full_text(&message.content),
            ..KeptCopy::default()
        });
    }

    /// Put the kept deleted messages of `chat_id` that belong in its loaded
    /// window back into it (call after a page lands).
    pub(crate) fn restore_kept_rows(&mut self, chat_id: ChatId) {
        if kept_history::saves_deleted() {
            self.insert_kept_rows(chat_id, kept_history::deleted_in(chat_id.0));
        }
    }

    fn insert_kept_rows(&mut self, chat_id: ChatId, copies: Vec<KeptCopy>) {
        let has_newer = self.history_has_newer(chat_id);
        let Some(history) = self.histories.get_mut(&chat_id.0) else {
            return;
        };
        let (Some(oldest), Some(newest)) = (history.oldest_id(), history.newest_id()) else {
            return;
        };
        let whole = history.loaded_complete();
        for copy in copies {
            let id = copy.message_id;
            if (id < oldest.0 && !whole)
                || (id > newest.0 && has_newer)
                || history.contains(MessageId(id))
            {
                continue;
            }
            if let Some(row) = row_of(&copy) {
                kept_history::mark_ghost(copy.chat_id, id);
                history.upsert(row);
            }
        }
    }

    /// The user forgot a kept message: its row leaves the chat.
    pub fn drop_kept_row(&mut self, chat_id: ChatId, message_id: MessageId) {
        if let Some(history) = self.histories.get_mut(&chat_id.0) {
            history.remove(message_id, true);
        }
    }

    /// Before `new` replaces a loaded message's content: keep the old text.
    pub(crate) fn keep_edited_text(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        new: &MessageContent,
    ) {
        if kept_history::saves_deleted()
            && let Some(seen) = crate::seen_messages::find(chat_id.0, message_id.0)
        {
            crate::seen_messages::note(KeptCopy {
                text: full_text(new),
                ..seen
            });
        }
        if !kept_history::saves_edited() {
            return;
        }
        let copy = self
            .histories
            .get(&chat_id.0)
            .and_then(|history| history.messages.get(&message_id.0))
            .filter(|message| full_text(&message.content) != full_text(new))
            .map(|message| self.kept_copy(chat_id.0, message));
        if let Some(copy) = copy {
            kept_history::keep_edit(copy);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::common::session;

    fn copy(message_id: i64) -> KeptCopy {
        KeptCopy {
            chat_id: -7001,
            message_id,
            sender: Some(MessageSender::Chat { chat_id: -7001 }),
            date: 1_700_000_000,
            text: "gone".into(),
            ..KeptCopy::default()
        }
    }

    #[test]
    fn kept_rows_return_only_inside_the_loaded_window() {
        let (mut session, _sink) = session();
        let chat = ChatId(-7001);
        for id in [100, 200] {
            let row = row_of(&copy(id)).expect("row");
            session.history_entry(chat).upsert(row);
        }
        let ids = |session: &Session| -> Vec<i64> {
            session.histories[&chat.0]
                .messages
                .keys()
                .copied()
                .collect()
        };
        // Older than the window waits for its page; newer than a window at
        // the latest message goes to its end.
        session.insert_kept_rows(chat, vec![copy(50), copy(150), copy(250)]);
        assert_eq!(ids(&session), [100, 150, 200, 250]);
        assert!(kept_history::is_ghost(chat.0, 150));
        let row = &session.histories[&chat.0].messages[&150];
        assert_eq!(full_text(&row.content), "gone");
        assert_eq!(row.sender, copy(150).sender);

        session.history_entry(chat).set_loaded_complete(true);
        session.insert_kept_rows(chat, vec![copy(50)]);
        assert_eq!(ids(&session), [50, 100, 150, 200, 250]);
    }
}
