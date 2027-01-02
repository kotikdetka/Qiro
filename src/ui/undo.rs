//! "Undo" after a removal (tdesktop `window/window_undo_toast.h`). What
//! Telegram cannot give back (deleted messages, chats, topics) is held for
//! the time the toast shows and sent when it is up (`qiro::state::Withheld`);
//! what it can (archive, unpin, ban) is applied at once and turned back.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::dialogs::GroupConfirmAction;
use super::on_screen::Farewell;
use super::status_note::{NoteClick, StatusNote, UNDO_TIME};
use super::vanish::Deletion;
use gpui_kit::*;
use qiro::ids::{ChatId, MessageId};
use qiro::lang::{keys, tr, trn};
use qiro::state::{ChatExit, Removal};
use qiro::telegram::envelope::{ChatKind, MemberRestriction};

/// What the toast's "Undo" turns back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Undo {
    /// The held removal with this id: it is never sent.
    Held(u64),
    Archived(Vec<ChatId>),
    Unpinned {
        chat: ChatId,
        ids: Vec<MessageId>,
    },
    /// `previous` is the restriction the member had before.
    Restricted {
        chat: ChatId,
        user: i64,
        ban: bool,
        previous: Option<MemberRestriction>,
    },
}

/// The removal that waits for its undo or its send.
#[derive(Default)]
pub(in crate::ui) enum UndoUi {
    #[default]
    None,
    Held {
        id: u64,
        timer: Task<()>,
    },
}

/// The account leaves the screen: what it removed goes out now.
impl Farewell for UndoUi {
    fn farewell(app: &mut QiroApp, _: &mut Window, _: &mut Context<QiroApp>) {
        app.commit_held_removal();
    }
}

fn undo_note(text: impl Into<String>, undo: Undo) -> StatusNote {
    StatusNote::info(text).with_click(NoteClick::Undo(undo))
}

pub(in crate::ui) fn archived_note(chats: Vec<ChatId>) -> StatusNote {
    let text = match chats.as_slice() {
        [_, _, ..] => trn(keys::UNDO_ARCHIVED_MANY, chats.len()),
        _ => tr(keys::UNDO_ARCHIVED).to_string(),
    };
    undo_note(text, Undo::Archived(chats))
}

pub(in crate::ui) fn unpinned_note(chat: ChatId, ids: Vec<MessageId>) -> StatusNote {
    let text = match ids.as_slice() {
        [_, _, ..] => trn(keys::UNDO_UNPINNED_MANY, ids.len()),
        _ => tr(keys::UNDO_UNPINNED).to_string(),
    };
    undo_note(text, Undo::Unpinned { chat, ids })
}

pub(in crate::ui) fn restricted_note(
    chat: ChatId,
    user: i64,
    ban: bool,
    previous: Option<MemberRestriction>,
) -> StatusNote {
    let text = tr(if ban {
        keys::UNDO_BAN
    } else {
        keys::UNDO_RESTRICTIONS
    });
    undo_note(
        text,
        Undo::Restricted {
            chat,
            user,
            ban,
            previous,
        },
    )
}

impl QiroApp {
    /// Hide `removal` now and send it when the toast's time is up. The one
    /// held before goes out at once: only the last can be undone.
    pub(in crate::ui) fn hold_removal(
        &mut self,
        removal: Removal,
        text: String,
        cx: &mut Context<Self>,
    ) {
        self.commit_held_removal();
        match &removal {
            Removal::Messages { chat, .. } | Removal::Days { chat, .. } => {
                let ids = self.loaded_ids(*chat, |m| removal.hides_message(*chat, m.id, m.date));
                self.begin_vanish(*chat, &ids, Deletion::Local);
            }
            Removal::History { chat, .. } => {
                self.begin_black_hole(*chat, Deletion::Local);
            }
            Removal::Chats(chats) => {
                for (chat, _) in chats {
                    self.close_group_edit_box_for(*chat, cx);
                }
                let gone: Vec<ChatId> = chats.iter().map(|(chat, _)| *chat).collect();
                self.defer_in_main_window(cx, move |this, window, cx| {
                    if this
                        .session()
                        .and_then(|session| session.open_chat_id())
                        .is_some_and(|open| gone.contains(&open))
                    {
                        this.leave_open_chat(window, cx);
                    }
                });
            }
            Removal::Topic { .. } | Removal::Sublist { .. } => {}
        }
        let Some(session) = self.session_mut() else {
            return;
        };
        let id = session.withheld.hold(removal);
        // window-scope: a removal is the account's; only the offline demo
        // edits the chat on screen here, and it has one window.
        let timer = self.spawn_screen(cx, async move |this, cx| {
            cx.background_executor().timer(UNDO_TIME).await;
            let _ = this.update(cx, |this, cx| this.undo_time_is_up(id, cx));
        });
        self.screen.undo = UndoUi::Held { id, timer };
        self.set_note(undo_note(text, Undo::Held(id)));
        cx.notify();
    }

    /// Messages deleted for the user only, in a chat where TDLib keeps the
    /// other side's copy: they can be undone. `false` when these cannot, and
    /// the caller deletes them at once.
    pub(in crate::ui) fn hold_messages(
        &mut self,
        chat: ChatId,
        ids: &[MessageId],
        revoke: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let fits = !revoke
            && !ids.is_empty()
            && self.session().is_some_and(|session| {
                !session.is_saved_messages(chat)
                    && session.chats.get(&chat.0).is_some_and(|summary| {
                        matches!(
                            summary.kind,
                            ChatKind::Private { .. } | ChatKind::BasicGroup { .. }
                        )
                    })
                    && session.histories.get(&chat.0).is_some_and(|history| {
                        ids.iter().all(|id| history.messages.contains_key(&id.0))
                    })
            });
        if fits {
            let text = trn(keys::UNDO_MESSAGES_DELETED, ids.len());
            let ids = ids.to_vec();
            self.hold_removal(Removal::Messages { chat, ids }, text, cx);
        }
        fits
    }

    /// Clear what the chat holds now.
    pub(in crate::ui) fn hold_history(
        &mut self,
        chat: ChatId,
        revoke: bool,
        cx: &mut Context<Self>,
    ) {
        let last = self
            .loaded_ids(chat, |_| true)
            .into_iter()
            .chain(
                self.session()
                    .and_then(|session| Some(session.chats.get(&chat.0)?.last_message()?.id)),
            )
            .max_by_key(|id| id.0)
            .unwrap_or(MessageId(0));
        self.hold_removal(
            Removal::History { chat, last, revoke },
            tr(keys::UNDO_HISTORY_CLEARED).to_string(),
            cx,
        );
    }

    /// The removal a confirmed box asks for and its toast, when it has one.
    pub(in crate::ui) fn undoable_exit(
        &self,
        action: &GroupConfirmAction,
        revoke: bool,
        block_bot: bool,
    ) -> Option<(Removal, String)> {
        let session = self.session()?;
        let summary = |chat: &ChatId| session.chats.get(&chat.0);
        let by_kind = |chat: &ChatId, channel, group| {
            tr(if summary(chat).is_some_and(|chat| chat.is_channel()) {
                channel
            } else {
                group
            })
        };
        let (removal, text) = match action {
            GroupConfirmAction::DeleteChat { chat_id } => (
                Removal::Chats(vec![(*chat_id, ChatExit::Delete)]),
                by_kind(
                    chat_id,
                    keys::UNDO_CHANNEL_DELETED,
                    keys::UNDO_GROUP_DELETED,
                ),
            ),
            GroupConfirmAction::LeaveChat { chat_id } => (
                Removal::Chats(vec![(*chat_id, ChatExit::Leave)]),
                by_kind(chat_id, keys::UNDO_CHANNEL_LEFT, keys::UNDO_GROUP_LEFT),
            ),
            GroupConfirmAction::RemoveFromList { chat_id }
                if summary(chat_id)
                    .is_some_and(|chat| matches!(chat.kind, ChatKind::BasicGroup { .. })) =>
            {
                (
                    Removal::Chats(vec![(*chat_id, ChatExit::LeaveBasicGroup)]),
                    tr(keys::UNDO_GROUP_LEFT),
                )
            }
            GroupConfirmAction::RemoveFromList { chat_id } => (
                Removal::Chats(vec![(*chat_id, ChatExit::Remove { revoke, block_bot })]),
                tr(keys::UNDO_CHAT_DELETED),
            ),
            GroupConfirmAction::RemoveSelectedChats { ids } => {
                let exit = ChatExit::Remove {
                    revoke: false,
                    block_bot: false,
                };
                return Some((
                    Removal::Chats(ids.iter().map(|id| (*id, exit)).collect()),
                    trn(keys::UNDO_CHATS_DELETED, ids.len()),
                ));
            }
            GroupConfirmAction::DeleteForumTopic {
                chat_id,
                forum_topic_id,
            } => (
                Removal::Topic {
                    chat: *chat_id,
                    topic: *forum_topic_id,
                },
                tr(keys::UNDO_TOPIC_DELETED),
            ),
            GroupConfirmAction::DeleteSavedSublist { topic_id } => (
                Removal::Sublist { topic: *topic_id },
                tr(keys::UNDO_SUBLIST_DELETED),
            ),
            _ => return None,
        };
        Some((removal, text.to_string()))
    }

    fn loaded_ids(
        &self,
        chat: ChatId,
        wanted: impl Fn(&qiro::state::HistoryMessage) -> bool,
    ) -> Vec<MessageId> {
        self.session()
            .and_then(|session| session.histories.get(&chat.0))
            .map(|history| {
                history
                    .messages
                    .values()
                    .filter(|message| wanted(message))
                    .map(|message| message.id)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn undo_time_is_up(&mut self, id: u64, cx: &mut Context<Self>) {
        match std::mem::take(&mut self.screen.undo) {
            UndoUi::Held { id: held, timer } if held == id => {
                // This task is the one running this call: detach lets it end.
                timer.detach();
                self.send_held_removal(id);
                cx.notify();
            }
            other => self.screen.undo = other,
        }
    }

    /// Send what is held now: another removal, the account leaving the
    /// screen or the quit does not wait for the toast.
    pub(in crate::ui) fn commit_held_removal(&mut self) {
        if let UndoUi::Held { id, .. } = std::mem::take(&mut self.screen.undo) {
            self.send_held_removal(id);
        }
    }

    fn send_held_removal(&mut self, id: u64) {
        if let Some(live) = self.live.as_mut() {
            if !live.driver.commit_removal(id) {
                self.set_note(StatusNote::error(tr(keys::Q_PEOPLE_ACTION_FAILED)));
            }
            return;
        }
        // The offline demo: what TDLib would answer.
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        let Some(removal) = session.withheld.take(id) else {
            return;
        };
        match &removal {
            Removal::Messages { chat, .. }
            | Removal::Days { chat, .. }
            | Removal::History { chat, .. } => {
                let chat = *chat;
                if matches!(removal, Removal::History { .. }) {
                    qiro::kept_history::note_own_clear(chat.0);
                }
                for id in self.loaded_ids(chat, |m| removal.hides_message(chat, m.id, m.date)) {
                    self.apply_demo_delete(chat, id);
                }
            }
            Removal::Chats(_) | Removal::Topic { .. } | Removal::Sublist { .. } => {
                session.withheld.hold(removal);
            }
        }
    }

    /// Sent removals that were answered: a refused one is back, with why.
    pub(in crate::ui) fn settle_removals(&mut self, cx: &mut Context<Self>) {
        let Some(live) = self.live.as_mut() else {
            return;
        };
        let session = &mut live.driver.session;
        let settled = session.withheld.settle(&session.requests);
        if let Some(reason) = settled.refused {
            self.set_note(StatusNote::error(reason));
        }
        if settled.changed {
            cx.notify();
        }
    }

    /// Ctrl+Z while the toast shows is a click on it.
    pub(in crate::ui) fn undo_by_key(&mut self, cx: &mut Context<Self>) -> bool {
        let shows = self
            .connection
            .toasts
            .visible()
            .is_some_and(|note| note.click().is_undo());
        if shows {
            self.dismiss_status_toast(cx);
        }
        shows
    }

    pub(in crate::ui) fn undo(&mut self, undo: Undo, cx: &mut Context<Self>) {
        cx.notify();
        if let Undo::Held(id) = undo {
            if matches!(self.screen.undo, UndoUi::Held { id: held, .. } if held == id) {
                self.screen.undo = UndoUi::None;
            }
            self.end_withheld_vanish();
            if let Some(session) = self.session_mut() {
                session.withheld.take(id);
            }
            return;
        }
        let Some(live) = self.live.as_mut() else {
            match undo {
                Undo::Archived(chats) => {
                    for chat in chats {
                        self.apply_demo_archive(chat, false);
                    }
                }
                Undo::Unpinned { chat, ids } => {
                    for id in ids {
                        self.apply_demo_pin_toggle(chat, id);
                    }
                }
                Undo::Held(_) | Undo::Restricted { .. } => {}
            }
            return;
        };
        let driver = &mut live.driver;
        let mut failed = false;
        let mut reason = keys::Q_CORE_NOT_CONNECTED;
        match undo {
            Undo::Held(_) => {}
            Undo::Archived(chats) => {
                for chat in chats {
                    failed |= driver.unarchive_chat(chat).is_err();
                }
            }
            Undo::Unpinned { chat, ids } => {
                // Oldest first, so the newest is the one on the bar again.
                for id in ids.iter().rev() {
                    failed |= driver.pin_chat_message(chat, *id, true).is_err();
                }
            }
            Undo::Restricted {
                chat,
                user,
                ban,
                previous,
            } => {
                let sent = match previous {
                    _ if ban => driver.remove_from_banned(chat, user),
                    Some(had) => {
                        driver.restrict_chat_member(chat, user, had.until_date, &had.permissions)
                    }
                    None => driver.unban_chat_member(chat, user),
                };
                failed = !matches!(sent, Ok(Some(_)));
                reason = keys::UNDO_RESTRICTIONS_CHANGED;
            }
        }
        if failed {
            self.set_note(StatusNote::error(tr(reason)));
        }
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "undo_tests.rs"]
mod tests;
