//! Connect driver: a removal whose undo time is up goes to Telegram
//! (`state/undo.rs`).
#![deny(clippy::indexing_slicing)]
use super::*;
use crate::ids::{ChatId, MessageId, RequestId};
use crate::selection_pin::BATCH;
use crate::state::{ChatExit, Removal, RequestPurpose};
use crate::telegram::requests::delete_messages;

impl<S: JsonSender> ConnectDriver<S> {
    /// The undo time of removal `id` is up: send it. It stays hidden until
    /// it is answered. `false` when it could not be sent: it shows again.
    pub fn commit_removal(&mut self, id: u64) -> bool {
        let Some(removal) = self.session.withheld.take(id) else {
            return true;
        };
        // Another device deleted them meanwhile: nothing is left to do.
        if let Removal::Messages { chat, ids } = &removal
            && ids
                .iter()
                .all(|id| self.session.message_deleted(*chat, *id))
        {
            return true;
        }
        let sent = self.send_removal(&removal);
        let any = !sent.is_empty();
        if any {
            self.session.withheld.going(removal, sent);
        }
        any
    }

    fn send_removal(&mut self, removal: &Removal) -> Vec<RequestId> {
        match removal {
            Removal::Messages { chat, ids } => self.send_held_messages(*chat, ids),
            Removal::History { chat, revoke, .. } => one(self.clear_chat_history(*chat, *revoke)),
            Removal::Days { chat, days, revoke } => {
                one(self.delete_chat_days(*chat, *days, *revoke))
            }
            Removal::Chats(chats) => chats
                .iter()
                .flat_map(|(chat, exit)| self.send_chat_exit(*chat, *exit))
                .collect(),
            Removal::Topic { chat, topic } => one(self.delete_forum_topic(*chat, *topic)),
            Removal::Sublist { topic } => one(self.delete_saved_topic_history(*topic)),
        }
    }

    /// Not `delete_selected`: the history may have let go of the messages
    /// meanwhile, and what the user deleted was checked when it was held.
    fn send_held_messages(&mut self, chat: ChatId, ids: &[MessageId]) -> Vec<RequestId> {
        if !self.chats_path_active() {
            return Vec::new();
        }
        let left: Vec<MessageId> = ids
            .iter()
            .copied()
            .filter(|id| !self.session.message_deleted(chat, *id))
            .collect();
        let mut sent = Vec::new();
        for batch in left.chunks(BATCH) {
            let extra = self
                .session
                .request(RequestPurpose::DeleteMessages, Some(chat));
            let json = delete_messages(extra, chat, batch, false);
            sent.extend(self.send_json_request(extra, &json));
        }
        sent
    }

    fn send_chat_exit(&mut self, chat: ChatId, exit: ChatExit) -> Vec<RequestId> {
        match exit {
            ChatExit::Delete => one(self.delete_chat(chat)),
            ChatExit::Leave => self.leave_channel(chat).into_iter().collect(),
            ChatExit::LeaveBasicGroup => one(self.delete_and_leave_basic_group(chat)),
            ChatExit::Remove { revoke, block_bot } => {
                let mut sent = one(self.remove_chat_from_list_revoking(chat, revoke));
                if block_bot {
                    sent.extend(one(self.set_chat_user_blocked(chat, true)));
                }
                sent
            }
        }
    }
}

fn one(sent: Result<Option<RequestId>, ConnectSendError>) -> Vec<RequestId> {
    sent.ok().flatten().into_iter().collect()
}
