//! Session side of Qiro's "Deleted" (`crate::kept_history`): a message
//! someone else deletes stays in the chat and is copied, also when its chat
//! was not loaded or Qiro was closed; its row comes back whenever the
//! history around it loads. The text a message had before an edit is kept.

use super::Session;
use super::session_chat_search::history_message;
use crate::event_log_lines::caption;
use crate::ids::{ChatId, MessageId};
use crate::kept_history::{self, KeptCopy};
use crate::state::history_types::HistoryMessage;
use crate::telegram::MessageContent;
use crate::telegram::envelope::{MessageSender, ParsedMessage, parse_message};
use std::collections::BTreeMap;

pub fn full_text(content: &MessageContent) -> String {
    match content {
        MessageContent::Text(text) => text.text.clone(),
        MessageContent::RichMessage(rich) if !rich.copy_text().is_empty() => rich.copy_text(),
        other => match caption(other) {
            Some((text, _)) if !text.is_empty() => text.to_owned(),
            _ => other.preview(),
        },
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

/// Whether a copy kept before accounts were noted can be of a message in
/// `rows`: another account's number lands among messages sent at another
/// time. Above the newest row nothing tells, so it waits for one.
fn in_its_place(copy: &KeptCopy, rows: &BTreeMap<i64, HistoryMessage>) -> bool {
    if copy.account != 0 || kept_history::shares_numbers(copy.chat_id) {
        return true;
    }
    let id = copy.message_id;
    let before = rows.range(..id).next_back();
    let after = rows.range(id..).next();
    before.is_none_or(|(_, row)| row.date <= copy.date)
        && after.is_some_and(|(_, row)| copy.date <= row.date)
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

    /// Whose numbers the messages of `chat_id` carry (`KeptCopy::account`).
    fn numbers_of(&self, chat_id: i64) -> i64 {
        if kept_history::shares_numbers(chat_id) {
            0
        } else {
            self.my_user_id.unwrap_or(0)
        }
    }

    /// Whether `copy` is of a message this account has in its chat.
    pub fn owns_copy(&self, copy: &KeptCopy) -> bool {
        copy.is_of(self.numbers_of(copy.chat_id))
    }

    fn seen(&self, chat_id: ChatId, message_id: MessageId) -> Option<KeptCopy> {
        crate::seen_messages::find(self.numbers_of(chat_id.0), chat_id.0, message_id.0)
    }

    /// The kept deleted messages of `chat_id` this account had.
    fn deleted_copies_in(&self, chat_id: ChatId) -> Vec<KeptCopy> {
        let mut copies = kept_history::deleted_in(chat_id.0);
        copies.retain(|copy| self.owns_copy(copy));
        copies
    }

    /// The texts a loaded message had before its edits, oldest first.
    pub fn earlier_versions(&self, chat_id: ChatId, message_id: MessageId) -> Vec<KeptCopy> {
        self.loaded_message(chat_id, message_id)
            .map(|message| kept_history::edits_of(chat_id.0, message_id.0, message.date))
            .unwrap_or_default()
    }

    fn kept_copy(&self, chat_id: i64, message: &HistoryMessage) -> KeptCopy {
        self.named(KeptCopy {
            account: self.numbers_of(chat_id),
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
        self.deleted_copies_in(chat_id)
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
                None => self.seen(chat_id, id).map(|copy| self.named(copy)),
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

    /// Remember a message someone else wrote, in case it is deleted or
    /// edited while its chat is not loaded. One that comes back with an
    /// edit made while Qiro was closed has its earlier text kept.
    pub(crate) fn note_seen_message(&self, message: &ParsedMessage) {
        if !(kept_history::saves_deleted() || kept_history::saves_edited())
            || message.is_outgoing
            || message.scheduling_state.is_some()
            || message.self_destruct.is_some()
            || kept_history::is_secret(message.chat_id.0)
            || matches!(message.content, MessageContent::Action(_))
        {
            return;
        }
        let text = full_text(&message.content);
        if kept_history::saves_edited()
            && message.extras.edit_date > 0
            && let Some(seen) = self.seen(message.chat_id, message.id)
            && seen.text != text
        {
            kept_history::keep_edit(self.named(seen));
        }
        crate::seen_messages::note(KeptCopy {
            account: self.numbers_of(message.chat_id.0),
            chat_id: message.chat_id.0,
            message_id: message.id.0,
            sender: message.sender,
            date: message.date,
            text,
            ..KeptCopy::default()
        });
    }

    /// Put the kept deleted messages of `chat_id` that belong in its loaded
    /// window back into it (call after a page lands).
    pub(crate) fn restore_kept_rows(&mut self, chat_id: ChatId) {
        if kept_history::saves_deleted() {
            self.insert_kept_rows(chat_id, self.deleted_copies_in(chat_id));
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
                || !in_its_place(&copy, &history.messages)
            {
                continue;
            }
            if let Some(row) = row_of(&copy) {
                kept_history::mark_ghost(&copy);
                history.upsert(row);
            }
        }
    }

    /// The user forgot a kept message: its row leaves the chat.
    pub fn drop_kept_row(&mut self, copy: &KeptCopy) {
        let id = MessageId(copy.message_id);
        if let Some(history) = self.histories.get_mut(&copy.chat_id)
            && (history.messages.get(&id.0)).is_some_and(|row| row.date == copy.date)
        {
            history.remove(id, true);
        }
    }

    /// Before `new` replaces a message's content: keep the old text, from
    /// its row wherever it is loaded or from what was seen of it.
    pub(crate) fn keep_edited_text(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        new: &MessageContent,
    ) {
        if !(kept_history::saves_deleted() || kept_history::saves_edited()) {
            return;
        }
        let text = full_text(new);
        let seen = self.seen(chat_id, message_id);
        if kept_history::saves_edited()
            && let Some(before) = self.before_edit(chat_id, message_id, seen.as_ref(), &text)
        {
            kept_history::keep_edit(before);
        }
        if let Some(seen) = seen {
            crate::seen_messages::note(KeptCopy { text, ..seen });
        }
    }

    /// The message as it was before its text became `text`, if that changed.
    fn before_edit(
        &self,
        chat_id: ChatId,
        message_id: MessageId,
        seen: Option<&KeptCopy>,
        text: &str,
    ) -> Option<KeptCopy> {
        match self.loaded_message(chat_id, message_id) {
            Some(message) => Some(self.kept_copy(chat_id.0, message)),
            None => seen.cloned().map(|copy| self.named(copy)),
        }
        .filter(|copy| copy.text != text)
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
        let mine = |id| KeptCopy {
            account: 1,
            ..copy(id)
        };
        session.insert_kept_rows(chat, vec![mine(50), mine(150), mine(250)]);
        assert_eq!(ids(&session), [100, 150, 200, 250]);
        assert!(kept_history::is_ghost(chat.0, 150, copy(150).date));
        let row = &session.histories[&chat.0].messages[&150];
        assert_eq!(full_text(&row.content), "gone");
        assert_eq!(row.sender, copy(150).sender);

        session.history_entry(chat).set_loaded_complete(true);
        session.insert_kept_rows(chat, vec![copy(50)]);
        assert_eq!(ids(&session), [50, 100, 150, 200, 250]);
    }

    /// Each account numbers a private chat's messages itself: what one
    /// account lost does not show in the other's chat, and an old copy with
    /// no account only where its time agrees with its neighbours.
    #[test]
    fn another_accounts_kept_rows_stay_out_of_the_chat() {
        let (mut session, _sink) = session();
        session.my_user_id = Some(1);
        let chat = ChatId(7004);
        let at = |account, message_id, date| KeptCopy {
            account,
            chat_id: chat.0,
            date,
            ..copy(message_id)
        };
        assert!(session.owns_copy(&at(1, 5, 0)) && session.owns_copy(&at(0, 5, 0)));
        assert!(!session.owns_copy(&at(2, 5, 0)));
        for (id, date) in [(100, 1000), (200, 2000)] {
            let row = row_of(&at(1, id, date)).expect("row");
            session.history_entry(chat).upsert(row);
        }
        let old = [(140, 900), (150, 1500), (160, 2500), (250, 3000)];
        let old = old.map(|(id, date)| at(0, id, date));
        session.insert_kept_rows(chat, old.to_vec());
        let ids: Vec<i64> = session.histories[&chat.0]
            .messages
            .keys()
            .copied()
            .collect();
        assert_eq!(ids, [100, 150, 200]);
        // Forgetting another account's copy leaves this account's message.
        session.drop_kept_row(&at(2, 100, 5));
        assert!(session.histories[&chat.0].contains(MessageId(100)));
    }

    #[test]
    fn a_long_caption_is_kept_whole() {
        let long = "ж".repeat(2000);
        let message = parse_message(&serde_json::json!({
            "@type": "message", "id": 1, "chat_id": -7003, "date": 1,
            "content": {
                "@type": "messagePhoto",
                "photo": {"@type": "photo", "sizes": []},
                "caption": {"@type": "formattedText", "text": long, "entities": []},
            },
        }))
        .unwrap();
        assert_eq!(full_text(&message.content), long);
    }

    #[test]
    fn an_edit_outside_the_loaded_chat_keeps_the_seen_text() {
        let (mut session, _sink) = session();
        let chat = ChatId(-7002);
        let id = MessageId(5);
        let seen = copy(5);
        let before = |session: &Session, seen: Option<&KeptCopy>, text: &str| {
            session
                .before_edit(chat, id, seen, text)
                .map(|copy| copy.text)
        };
        assert_eq!(before(&session, None, "new"), None);
        assert_eq!(before(&session, Some(&seen), "gone"), None, "no change");
        assert_eq!(
            before(&session, Some(&seen), "new").as_deref(),
            Some("gone")
        );
        // A loaded row knows the latest text.
        let row = row_of(&KeptCopy {
            text: "loaded".into(),
            ..copy(5)
        });
        session.history_entry(chat).upsert(row.expect("row"));
        assert_eq!(
            before(&session, Some(&seen), "new").as_deref(),
            Some("loaded")
        );
    }
}
