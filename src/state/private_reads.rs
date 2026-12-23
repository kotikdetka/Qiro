//! Ghost: what this account read here without telling anyone. The server
//! still counts those messages as unread, so every server count passes
//! through here before it is shown (tdesktop's `Histories` keeps its own
//! read position the same way when the request is held back).
use super::*;
use crate::telegram::envelope::ForumTopic;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

const FILE: &str = "private_reads.json";

/// The entry of the chat itself, not of one of its forum topics.
const WHOLE_CHAT: i32 = 0;

/// One chat's or topic's read position and unread counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct UnreadState {
    pub last_read: i64,
    pub messages: i32,
    pub mentions: i32,
    pub reactions: i32,
}

/// What was read privately past the server's position.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct PrivateRead {
    till: i64,
    messages: i32,
    mentions: i32,
    reactions: i32,
}

impl PrivateRead {
    fn is_spent(&self) -> bool {
        self.till == 0 && self.messages == 0 && self.mentions == 0 && self.reactions == 0
    }
}

/// `server` less what is hidden. The server's count was `shown + hidden`
/// before; when it falls, the oldest messages went first, and those are the
/// hidden ones.
fn shown_of(hidden: &mut i32, shown: i32, server: i32) -> i32 {
    let fell = (shown.max(0) + *hidden - server).max(0);
    *hidden = (*hidden - fell).max(0);
    server - *hidden
}

#[derive(Debug, Clone, Default)]
pub struct PrivateReads {
    reads: BTreeMap<i64, BTreeMap<i32, PrivateRead>>,
    /// Changed since the last save.
    unsaved: bool,
}

impl PrivateReads {
    pub fn load(account_root: &Path) -> Self {
        let reads = crate::settings::read_with_pending(&account_root.join(FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            reads,
            unsaved: false,
        }
    }

    pub fn save(&mut self, account_root: &Path) {
        if std::mem::take(&mut self.unsaved) {
            crate::settings::write_json_deferred(&account_root.join(FILE), &self.reads);
        }
    }

    pub fn saved(account_root: &Path) -> bool {
        crate::settings::read_with_pending(&account_root.join(FILE))
            .ok()
            .and_then(|bytes| {
                serde_json::from_slice::<BTreeMap<i64, BTreeMap<i32, PrivateRead>>>(&bytes).ok()
            })
            .is_some_and(|reads| !reads.is_empty())
    }

    /// The empty list goes through the write queue, behind any older one.
    pub fn forget(account_root: &Path) {
        if Self::saved(account_root) {
            let mut none = Self {
                unsaved: true,
                ..Self::default()
            };
            none.save(account_root);
        }
    }

    fn change<R>(
        &mut self,
        chat_id: i64,
        topic: i32,
        change: impl FnOnce(&mut PrivateRead) -> R,
    ) -> R {
        let topics = self.reads.entry(chat_id).or_default();
        let entry = topics.entry(topic).or_default();
        let before = *entry;
        let result = change(entry);
        self.unsaved |= *entry != before;
        if entry.is_spent() {
            topics.remove(&topic);
        }
        if topics.is_empty() {
            self.reads.remove(&chat_id);
        }
        result
    }

    /// What to show for the server's `server` while `shown` is on screen.
    fn overlay(
        &mut self,
        chat_id: i64,
        topic: i32,
        shown: UnreadState,
        server: UnreadState,
    ) -> UnreadState {
        if !self
            .reads
            .get(&chat_id)
            .is_some_and(|topics| topics.contains_key(&topic))
        {
            return server;
        }
        self.change(chat_id, topic, |read| {
            if server.last_read >= read.till {
                read.till = 0;
                read.messages = 0;
            }
            UnreadState {
                last_read: server.last_read.max(read.till),
                messages: shown_of(&mut read.messages, shown.messages, server.messages),
                mentions: shown_of(&mut read.mentions, shown.mentions, server.mentions),
                reactions: shown_of(&mut read.reactions, shown.reactions, server.reactions),
            }
        })
    }

    pub(crate) fn chat(
        &mut self,
        chat_id: ChatId,
        shown: UnreadState,
        server: UnreadState,
    ) -> UnreadState {
        // A chat can arrive before its counts are known: nothing was read.
        if server == UnreadState::default() {
            return server;
        }
        self.overlay(chat_id.0, WHOLE_CHAT, shown, server)
    }

    /// [`Self::chat`] for an update carrying the read position and the
    /// message count only.
    pub(crate) fn chat_read(
        &mut self,
        chat: &mut ChatSummary,
        last_read: MessageId,
        messages: i32,
    ) {
        let shown = chat_unread(chat);
        let hidden = self
            .reads
            .get(&chat.id.0)
            .and_then(|topics| topics.get(&WHOLE_CHAT))
            .copied()
            .unwrap_or_default();
        let server = UnreadState {
            last_read: last_read.0,
            messages,
            mentions: shown.mentions + hidden.mentions,
            reactions: shown.reactions + hidden.reactions,
        };
        set_chat_unread(chat, self.overlay(chat.id.0, WHOLE_CHAT, shown, server));
    }

    /// The mention badge for the server's `server` while `shown` is on
    /// screen; `topic` 0 is the chat itself.
    pub(crate) fn mentions(&mut self, chat_id: i64, topic: i32, shown: i32, server: i32) -> i32 {
        self.change(chat_id, topic, |read| {
            shown_of(&mut read.mentions, shown, server)
        })
    }

    /// [`Self::mentions`] for the reaction badge.
    pub(crate) fn reactions(&mut self, chat_id: i64, topic: i32, shown: i32, server: i32) -> i32 {
        self.change(chat_id, topic, |read| {
            shown_of(&mut read.reactions, shown, server)
        })
    }

    /// `topic` as the server sent it becomes `topic` as shown.
    pub(crate) fn topic(
        &mut self,
        chat_id: ChatId,
        shown: Option<&ForumTopic>,
        topic: &mut ForumTopic,
    ) {
        let shown = shown.map(topic_unread).unwrap_or_default();
        let next = self.overlay(chat_id.0, topic.forum_topic_id, shown, topic_unread(topic));
        set_topic_unread(topic, next);
    }

    /// Read `now` to `next` here only.
    fn read(&mut self, chat_id: ChatId, topic: i32, now: UnreadState, next: UnreadState) {
        self.change(chat_id.0, topic, |read| {
            if next.last_read > now.last_read {
                read.till = next.last_read;
            }
            read.messages += now.messages - next.messages;
            read.mentions += now.mentions - next.mentions;
            read.reactions += now.reactions - next.reactions;
        });
    }
}

pub(crate) fn chat_unread(chat: &ChatSummary) -> UnreadState {
    UnreadState {
        last_read: chat.last_read_inbox_message_id.0,
        messages: chat.unread_count,
        mentions: chat.unread_mention_count,
        reactions: chat.unread_reaction_count,
    }
}

pub(crate) fn set_chat_unread(chat: &mut ChatSummary, unread: UnreadState) {
    chat.last_read_inbox_message_id = MessageId(unread.last_read);
    chat.unread_count = unread.messages;
    chat.unread_mention_count = unread.mentions;
    chat.unread_reaction_count = unread.reactions;
}

pub(crate) fn topic_unread(topic: &ForumTopic) -> UnreadState {
    UnreadState {
        last_read: topic.last_read_inbox_message_id,
        messages: topic.unread_count,
        mentions: topic.unread_mention_count,
        reactions: topic.unread_reaction_count,
    }
}

pub(crate) fn set_topic_unread(topic: &mut ForumTopic, unread: UnreadState) {
    topic.last_read_inbox_message_id = unread.last_read;
    topic.unread_count = unread.messages;
    topic.unread_mention_count = unread.mentions;
    topic.unread_reaction_count = unread.reactions;
}

/// `now` once everything up to `till` is read; `rows` are the loaded ones.
/// shortcut: a read that stops short of the last message counts loaded rows
/// only and leaves the mention and reaction badges until the end is seen,
/// upgrade when a partly read chat shows a wrong number.
fn after_reading(
    now: UnreadState,
    till: i64,
    last_message: i64,
    rows: Option<&HistoryMessages>,
) -> UnreadState {
    if till.max(now.last_read) >= last_message {
        return UnreadState {
            last_read: now.last_read.max(till),
            ..UnreadState::default()
        };
    }
    if till <= now.last_read {
        return now;
    }
    let read = rows.map_or(0, |rows| {
        rows.values()
            .filter(|m| !m.is_outgoing && !m.pending() && m.id.0 > now.last_read && m.id.0 <= till)
            .count()
    });
    UnreadState {
        last_read: till,
        messages: (now.messages - i32::try_from(read).unwrap_or(i32::MAX)).max(0),
        ..now
    }
}

impl Session {
    /// The rows `ids` of `chat_id` were seen under Ghost: they are read
    /// here and stay so, while the server is told nothing.
    pub fn read_privately(&mut self, chat_id: ChatId, ids: &[MessageId]) {
        let Some(till) = ids.iter().map(|id| id.0).max().filter(|till| *till > 0) else {
            return;
        };
        // A comment thread moves its own position (`thread_read_till`); its
        // rows say nothing about the group they live in.
        // shortcut: a channel's direct-message topics keep their badge.
        if self.thread_for_chat(chat_id).is_some() || self.open_direct_topic(chat_id).is_some() {
            return;
        }
        let topic = self
            .open_forum_topic()
            .filter(|_| self.open_chat_id() == Some(chat_id));
        if let Some(topic_id) = topic {
            let rows = self
                .threads
                .topic_histories
                .get(&(chat_id.0, topic_id))
                .map(|history| &history.messages);
            let moved = self
                .threads
                .forum_topics
                .update_topic(chat_id.0, topic_id, |topic| {
                    let now = topic_unread(topic);
                    let next = after_reading(now, till, topic.last_message_id, rows);
                    set_topic_unread(topic, next);
                    (now, next)
                });
            if let Some((now, next)) = moved.filter(|(now, next)| now != next) {
                self.private_reads.read(chat_id, topic_id, now, next);
                self.touch_unread();
            }
            return;
        }
        let Some(chat) = self.chats.get_mut(&chat_id.0) else {
            return;
        };
        let now = chat_unread(chat);
        let last = chat.last_message().map_or(i64::MAX, |last| last.id.0);
        let rows = self.histories.get(&chat_id.0).map(|h| &h.messages);
        let next = after_reading(now, till, last, rows);
        if now == next {
            return;
        }
        set_chat_unread(chat, next);
        self.private_reads.read(chat_id, WHOLE_CHAT, now, next);
        if next.messages == 0 {
            self.clear_chat_notifications(chat_id);
        }
        self.touch_unread();
    }

    /// The server's totals count privately read messages: what to take off
    /// the messages and the chats of a list holding the chats `in_list`.
    fn privately_read_in(
        &self,
        in_list: impl Fn(&ChatSummary) -> bool,
    ) -> (UnreadPair, UnreadPair) {
        let (mut messages, mut chats) = (UnreadPair::default(), UnreadPair::default());
        for (chat_id, topics) in &self.private_reads.reads {
            let Some((read, chat)) = topics
                .get(&WHOLE_CHAT)
                .filter(|read| read.messages > 0)
                .zip(self.chats.get(chat_id).filter(|chat| in_list(chat)))
            else {
                continue;
            };
            let gone = i32::from(chat.unread_count == 0 && !chat.is_marked_as_unread);
            messages.all += read.messages;
            chats.all += gone;
            if !self.effective_muted(chat) {
                messages.unmuted += read.messages;
                chats.unmuted += gone;
            }
        }
        (messages, chats)
    }

    /// The main list's or the archive's unread totals as shown.
    pub fn shown_unread_totals(&self, archive: bool) -> ListUnreadTotals {
        let (totals, (messages, chats)) = if archive {
            (
                self.chat_list.unread_totals.archive,
                self.privately_read_in(ChatSummary::in_archive),
            )
        } else {
            (
                self.chat_list.unread_totals.main,
                self.privately_read_in(ChatSummary::in_main_list),
            )
        };
        ListUnreadTotals {
            messages: totals.messages.map(|pair| pair.less(messages)),
            chats: totals.chats.map(|pair| pair.less(chats)),
        }
    }

    /// A folder's unread chats as shown.
    pub fn shown_folder_unread(&self, folder: i32) -> Option<UnreadPair> {
        let pair = self.chat_list.folder_unread_chats.get(&folder)?;
        let (_, chats) = self.privately_read_in(|chat| chat.folder_positions.contains_key(&folder));
        Some(pair.less(chats))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(last_read: i64, messages: i32) -> UnreadState {
        UnreadState {
            last_read,
            messages,
            ..UnreadState::default()
        }
    }

    #[test]
    fn a_private_read_outlives_server_counts_until_the_server_catches_up() {
        let chat = ChatId(7);
        let mut reads = PrivateReads::default();
        reads.read(chat, WHOLE_CHAT, state(5, 4), state(20, 0));
        // The same counts again, then one new message, then a part read
        // on another device.
        let mut shown = reads.chat(chat, state(20, 0), state(5, 4));
        assert_eq!(shown, state(20, 0));
        shown = reads.chat(chat, shown, state(5, 5));
        assert_eq!(shown, state(20, 1));
        shown = reads.chat(chat, shown, state(9, 3));
        assert_eq!(shown, state(20, 1));
        // The server passes our position: nothing is kept.
        shown = reads.chat(chat, shown, state(21, 0));
        assert_eq!(shown, state(21, 0));
        assert!(reads.reads.is_empty());
    }

    #[test]
    fn reading_the_end_clears_every_badge_and_a_part_read_counts_rows() {
        let now = UnreadState {
            last_read: 5,
            messages: 4,
            mentions: 1,
            reactions: 2,
        };
        assert_eq!(after_reading(now, 20, 20, None), state(20, 0));
        assert_eq!(after_reading(now, 4, 20, None), now);
        let part = after_reading(now, 10, 20, None);
        assert_eq!((part.last_read, part.messages, part.mentions), (10, 4, 1));
    }

    #[test]
    fn private_reads_survive_a_restart() {
        let mut reads = PrivateReads::default();
        reads.read(ChatId(-100), 3, state(5, 4), state(20, 0));
        let json = serde_json::to_vec(&reads.reads).unwrap();
        let back: BTreeMap<i64, BTreeMap<i32, PrivateRead>> =
            serde_json::from_slice(&json).unwrap();
        assert_eq!(back, reads.reads);
    }
}
