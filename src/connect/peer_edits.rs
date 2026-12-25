//! Connect driver: small edits whose new value comes back by an update
//! (`RequestPurpose::PeerEdit`).
#![deny(clippy::indexing_slicing)]
use super::*;
use crate::ids::{ChatId, MessageId, RequestId};
use crate::paid_reaction::PaidSender;
use crate::state::{RequestPurpose, UnreadJumpKind};
use crate::telegram::requests::{
    read_all_direct_topic_reactions, read_all_forum_topic_poll_votes,
    set_paid_message_reaction_type, set_pinned_saved_messages_topics,
    unpin_all_direct_topic_messages,
};

type Sent = Result<RequestId, ConnectSendError>;

impl<S: JsonSender> ConnectDriver<S> {
    fn send_peer_edit(
        &mut self,
        chat_id: Option<ChatId>,
        build: impl FnOnce(RequestId) -> String,
    ) -> Sent {
        if !self.chats_path_active() {
            return Err(ConnectSendError::InvalidRequest);
        }
        let extra = self.session.request(RequestPurpose::PeerEdit, chat_id);
        let json = build(extra);
        self.send_json_request(extra, &json)
    }

    /// The open topic's marks of one kind, or `None` when a whole chat is
    /// open (Telegram Desktop's corner buttons read the open thread).
    pub(super) fn read_all_topic_markers(
        &mut self,
        chat_id: ChatId,
        kind: UnreadJumpKind,
    ) -> Option<Result<(), ConnectSendError>> {
        if let Some(topic) = self.session.open_forum_topic() {
            return Some(match kind {
                UnreadJumpKind::Mention => {
                    self.read_all_forum_topic_mentions(chat_id, topic).map(drop)
                }
                UnreadJumpKind::Reaction => self
                    .read_all_forum_topic_reactions(chat_id, topic)
                    .map(drop),
                UnreadJumpKind::PollVote => self
                    .send_peer_edit(Some(chat_id), |extra| {
                        read_all_forum_topic_poll_votes(extra, chat_id, topic)
                    })
                    .map(drop),
            });
        }
        let topic = self.session.open_direct_topic(chat_id)?;
        (kind == UnreadJumpKind::Reaction).then(|| {
            self.send_peer_edit(Some(chat_id), |extra| {
                read_all_direct_topic_reactions(extra, chat_id, topic)
            })
            .map(drop)
        })
    }

    /// "Unpin all": the open topic's messages, or the whole chat's.
    pub fn unpin_all_shown_messages(&mut self, chat_id: ChatId) -> Result<(), ConnectSendError> {
        if self.session.open_chat_id() == Some(chat_id) {
            if let Some(topic) = self.session.open_forum_topic() {
                return self
                    .unpin_all_forum_topic_messages(chat_id, topic)
                    .map(drop);
            }
            if let Some(topic) = self.session.open_direct_topic(chat_id) {
                return self
                    .send_peer_edit(Some(chat_id), |extra| {
                        unpin_all_direct_topic_messages(extra, chat_id, topic)
                    })
                    .map(drop);
            }
        }
        self.unpin_all_chat_messages(chat_id).map(drop)
    }

    /// The pinned chats of Saved Messages in their new order.
    pub fn reorder_pinned_saved_topics(&mut self, topic_ids: &[i64]) -> Sent {
        self.send_peer_edit(None, |extra| {
            set_pinned_saved_messages_topics(extra, topic_ids)
        })
    }

    /// Who the Stars already sent to a message show as.
    pub fn set_paid_reaction_sender(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        sender: PaidSender,
    ) -> Sent {
        self.send_peer_edit(Some(chat_id), |extra| {
            set_paid_message_reaction_type(extra, chat_id, message_id, sender)
        })
    }
}
