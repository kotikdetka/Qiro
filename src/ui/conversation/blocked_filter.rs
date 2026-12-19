//! Qiro Settings → Chats → «Скрывать сообщения заблокированных» (mokaGram
//! `filters.hide_blocked`): a group row from someone you blocked draws
//! nothing.

use crate::ui::app::QiroApp;
use crate::ui::history_row::HistoryRow;
use qiro::telegram::envelope::MessageSender;

impl QiroApp {
    pub(super) fn sent_by_blocked_in_group(&self, row: &HistoryRow) -> bool {
        if !qiro::extras::hides_blocked() {
            return false;
        }
        let Some(message) = row.first_message() else {
            return false;
        };
        let peer = match message.sender {
            Some(MessageSender::User { user_id }) => user_id,
            Some(MessageSender::Chat { chat_id }) => chat_id,
            None => return false,
        };
        // In a private chat the sender is the chat: blocking there keeps
        // the chat readable.
        peer != message.chat_id.0
            && self
                .session()
                .and_then(|s| s.chats.get(&peer))
                .is_some_and(|chat| chat.blocked)
    }
}
