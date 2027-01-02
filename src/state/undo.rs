//! Removals Qiro holds back for the few seconds their "Undo" shows
//! (tdesktop `window/window_undo_toast.h`): what was deleted is out of sight
//! at once and the request leaves only when the time is up. Undo drops the
//! entry, and everything is back where it was, since nothing was sent.
#![deny(clippy::indexing_slicing)]

use super::{RequestRegistry, Submit, SubmitView};
use crate::ids::{ChatId, MessageId, RequestId};

/// How a chat goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChatExit {
    /// `deleteChat`: gone for everyone.
    Delete,
    /// `leaveChat`.
    Leave,
    /// Left first, then its history goes.
    LeaveBasicGroup,
    /// Out of the list with its history.
    Remove { revoke: bool, block_bot: bool },
}

/// One thing the user removed.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Removal {
    Messages {
        chat: ChatId,
        ids: Vec<MessageId>,
    },
    /// Everything up to `last`; what arrives meanwhile shows.
    History {
        chat: ChatId,
        last: MessageId,
        revoke: bool,
    },
    /// Local day numbers, both included.
    Days {
        chat: ChatId,
        days: (i64, i64),
        revoke: bool,
    },
    Chats(Vec<(ChatId, ChatExit)>),
    Topic {
        chat: ChatId,
        topic: i32,
    },
    Sublist {
        topic: i64,
    },
}

impl Removal {
    pub fn hides_message(&self, chat_id: ChatId, id: MessageId, date: i32) -> bool {
        match self {
            Self::Messages { chat, ids } => *chat == chat_id && ids.contains(&id),
            Self::History { chat, last, .. } => *chat == chat_id && id.0 <= last.0,
            Self::Days {
                chat,
                days: (first, end),
                ..
            } => {
                let (from, to) = crate::search_filters::days_dates(*first, *end);
                *chat == chat_id && (from..=to).contains(&date)
            }
            Self::Chats(_) | Self::Topic { .. } | Self::Sublist { .. } => false,
        }
    }
}

/// Where a removal is.
#[derive(Debug)]
enum Stage {
    /// The Undo shows; nothing was sent.
    Held,
    /// Sent: hidden until the answers, when TDLib's own updates took over
    /// (done) or the thing is still there (refused).
    Going(Submit),
}

#[derive(Debug)]
struct Entry {
    id: u64,
    removal: Removal,
    stage: Stage,
}

/// The removals of one account that are held back or on their way.
#[derive(Debug, Default)]
pub struct Withheld {
    entries: Vec<Entry>,
    last_id: u64,
}

impl Withheld {
    /// Hide `removal` and wait for its Undo or its send.
    pub fn hold(&mut self, removal: Removal) -> u64 {
        self.last_id = self.last_id.wrapping_add(1);
        self.entries.push(Entry {
            id: self.last_id,
            removal,
            stage: Stage::Held,
        });
        self.last_id
    }

    /// The removal `id` stops waiting: undone, or about to be sent
    /// ([`Self::going`]). `None` when it was sent or undone already.
    pub fn take(&mut self, id: u64) -> Option<Removal> {
        let at = self
            .entries
            .iter()
            .position(|entry| entry.id == id && matches!(entry.stage, Stage::Held))?;
        Some(self.entries.remove(at).removal)
    }

    /// `removal` was sent as `requests`: hidden until they are answered.
    pub fn going(&mut self, removal: Removal, requests: Vec<RequestId>) {
        self.last_id = self.last_id.wrapping_add(1);
        self.entries.push(Entry {
            id: self.last_id,
            removal,
            stage: Stage::Going(Submit::sent(requests)),
        });
    }

    /// Let go of the sent removals that were answered. The reason of a
    /// refused one: what it hid shows again.
    pub fn settle(&mut self, requests: &RequestRegistry) -> Settled {
        let before = self.entries.len();
        let mut refused = None;
        self.entries.retain(|entry| match &entry.stage {
            Stage::Held => true,
            Stage::Going(submit) => match submit.view(Some(requests)) {
                SubmitView::Sending | SubmitView::Editing => true,
                SubmitView::Done => false,
                SubmitView::Failed(reason) => {
                    refused = Some(reason);
                    false
                }
            },
        });
        Settled {
            changed: self.entries.len() != before,
            refused,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn any(&self, hides: impl Fn(&Removal) -> bool) -> bool {
        self.entries.iter().any(|entry| hides(&entry.removal))
    }

    pub fn hides_message(&self, chat: ChatId, id: MessageId, date: i32) -> bool {
        self.any(|removal| removal.hides_message(chat, id, date))
    }

    pub fn hides_chat(&self, chat: ChatId) -> bool {
        self.any(|removal| {
            matches!(removal, Removal::Chats(chats) if chats.iter().any(|(id, _)| *id == chat))
        })
    }

    pub fn hides_topic(&self, chat_id: ChatId, id: i32) -> bool {
        self.any(|removal| {
            *removal
                == Removal::Topic {
                    chat: chat_id,
                    topic: id,
                }
        })
    }

    pub fn hides_sublist(&self, id: i64) -> bool {
        self.any(|removal| *removal == Removal::Sublist { topic: id })
    }

    /// Part of the history rows' key: changes with what is hidden. `None`
    /// while nothing is.
    pub fn rows_hash(&self) -> Option<u64> {
        use std::hash::{Hash, Hasher};
        if self.entries.is_empty() {
            return None;
        }
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for entry in &self.entries {
            entry.removal.hash(&mut hasher);
        }
        Some(hasher.finish())
    }
}

/// What [`Withheld::settle`] found.
#[derive(Debug, PartialEq, Eq)]
pub struct Settled {
    pub changed: bool,
    pub refused: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::AccountGeneration;
    use crate::state::RequestPurpose;

    const CHAT: ChatId = ChatId(7);

    fn messages(ids: &[i64]) -> Removal {
        Removal::Messages {
            chat: CHAT,
            ids: ids.iter().copied().map(MessageId).collect(),
        }
    }

    #[test]
    fn undo_brings_back_and_a_second_one_finds_nothing() {
        let mut withheld = Withheld::default();
        let id = withheld.hold(messages(&[1, 2]));
        assert!(withheld.hides_message(CHAT, MessageId(2), 0));
        assert!(!withheld.hides_message(ChatId(8), MessageId(2), 0));
        assert_eq!(withheld.take(id), Some(messages(&[1, 2])));
        assert!(!withheld.hides_message(CHAT, MessageId(2), 0));
        assert_eq!(withheld.take(id), None);
        assert_eq!(withheld.rows_hash(), None);
    }

    #[test]
    fn a_cleared_history_hides_nothing_that_came_after() {
        let mut withheld = Withheld::default();
        withheld.hold(Removal::History {
            chat: CHAT,
            last: MessageId(5),
            revoke: false,
        });
        assert!(withheld.hides_message(CHAT, MessageId(5), 0));
        assert!(!withheld.hides_message(CHAT, MessageId(6), 0));
    }

    #[test]
    fn a_sent_removal_stays_hidden_until_answered_and_a_refusal_says_why() {
        let mut requests = RequestRegistry::default();
        let sent = requests.register(
            AccountGeneration(1),
            RequestPurpose::DeleteMessages,
            Some(CHAT),
            None,
        );
        let mut withheld = Withheld::default();
        withheld.going(messages(&[1]), vec![sent]);
        assert!(!withheld.settle(&requests).changed);
        assert!(withheld.hides_message(CHAT, MessageId(1), 0));
        requests.take(sent);
        requests.record_failure(sent, "NO".into());
        assert_eq!(
            withheld.settle(&requests),
            Settled {
                changed: true,
                refused: Some("NO".into())
            }
        );
        assert!(withheld.is_empty());
    }
}
