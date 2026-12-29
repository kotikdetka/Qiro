//! The pinned-messages page (Telegram Desktop's `PinnedWidget`): the
//! chat's pinned messages as real bubbles in the chat's place, under a
//! header with a way back, over one button that unpins them all (or, for
//! readers, hides the pinned bar).
#![deny(clippy::indexing_slicing)]

use super::rows_cache::{HistoryRowsKey, RowsInput, RowsSource, hash_of};
use super::*;
use qiro::ids::AccountChat;
use qiro::lang::trn;

/// The page's place in the history key. Negative, so it never names a
/// reply thread, and apart from the Saved Messages scopes
/// (`saved_view_scope`), which are hashes.
pub(in crate::ui) const PINNED_SCOPE: i64 = i64::MIN;

/// The open pinned page: the chat it lists and what the chat showed when
/// it opened.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct PinnedPage {
    pub(in crate::ui) chat: AccountChat,
    under: ViewUnder,
}

/// What lies under the page. A jump, a search, a thread, a topic, a reply
/// or an edit changes it, and the page gives way: the chat itself is where
/// all of those happen.
#[derive(Clone, Debug, PartialEq)]
struct ViewUnder {
    jumps: u64,
    searching: bool,
    topic: Option<i32>,
    thread: Option<i64>,
    saved: Option<i64>,
    tagged: bool,
    reply: Option<MessageId>,
    editing: bool,
}

impl QiroApp {
    fn view_under(&self) -> Option<ViewUnder> {
        let session = self.session()?;
        let saved = &session.threads.saved;
        Some(ViewUnder {
            jumps: session.search.chat_search.jump_serial,
            searching: session.search.chat_search.is_open(),
            topic: session.open_forum_topic(),
            thread: session
                .open_chat_id()
                .and_then(|chat| session.thread_for_chat(chat))
                .map(|thread| thread.thread_id),
            saved: saved.sublist.as_ref().map(|view| view.topic_id),
            tagged: saved.tag_search.is_some(),
            reply: self.chat_ui.reply().map(|reply| reply.message_id),
            editing: self.chat_ui.is_editing(),
        })
    }

    /// The chat whose pinned page stands in the conversation's place.
    pub(in crate::ui) fn pinned_page(&self) -> Option<ChatId> {
        self.session()?
            .open_chat_id()
            .filter(|chat| self.pinned_list_open_for(*chat))
    }

    /// Whether `chat_id`'s pinned page shows: opened for this chat and
    /// account, nothing opened over it since, and something is pinned.
    pub(in crate::ui) fn pinned_list_open_for(&self, chat_id: ChatId) -> bool {
        self.history.pinned_list_open.as_ref().is_some_and(|page| {
            Some(&page.chat) == self.pinned_key(chat_id).as_ref()
                && Some(&page.under) == self.view_under().as_ref()
        }) && self
            .session()
            .is_some_and(|session| !session.pinned_list(chat_id).is_empty())
    }

    /// Open or close `chat_id`'s pinned page. Closing it for a chat that
    /// is not the one open leaves the other's alone.
    pub(in crate::ui) fn set_pinned_list_open(&mut self, chat_id: ChatId, open: bool) {
        let key = self.pinned_key(chat_id);
        if !open {
            if self
                .history
                .pinned_list_open
                .as_ref()
                .map(|page| &page.chat)
                == key.as_ref()
            {
                self.history.pinned_list_open = None;
            }
            return;
        }
        // A jump that landed is over: coming back returns to where the
        // reader was, not to the old target.
        if let Some(session) = self.session_mut()
            && !session.search.chat_search.is_open()
            && matches!(
                session.search.chat_search.jump,
                ChatSearchJump::Ready { .. }
            )
        {
            session.search.chat_search.jump = ChatSearchJump::None;
        }
        // The page opens at the pin the bar shows, not where it was left.
        let topic = self.viewed_topic();
        self.history
            .scroll_memory
            .forget((chat_id.0, topic, PINNED_SCOPE));
        self.history.pinned_list_open = key
            .zip(self.view_under())
            .map(|(chat, under)| PinnedPage { chat, under });
    }

    /// Back from the page to the chat; false when it is not open.
    pub(in crate::ui) fn leave_pinned_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(chat_id) = self.pinned_page() else {
            return false;
        };
        self.set_pinned_list_open(chat_id, false);
        self.focus_opened_chat(window, cx);
        cx.notify();
        true
    }

    /// "Go to Message" on a pin: the chat at that message, the bar on it.
    pub(in crate::ui) fn go_to_pinned(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        cx: &mut Context<Self>,
    ) {
        let index = self.session().and_then(|session| {
            session
                .pinned_list(chat_id)
                .iter()
                .position(|message| message.id == message_id)
        });
        if let Some((key, index)) = self.pinned_key(chat_id).zip(index) {
            self.history.pinned_cursor.insert(key, index);
        }
        self.set_pinned_list_open(chat_id, false);
        self.jump_to_pinned_message(message_id, cx);
    }

    /// Frame upkeep: a page the reader has left (another chat or account,
    /// a jump, the last pin gone) is closed for good.
    pub(in crate::ui) fn close_left_pinned_page(&mut self) {
        if self.history.pinned_list_open.is_some() && self.pinned_page().is_none() {
            self.history.pinned_list_open = None;
        }
    }

    /// The page's header: back, then how many messages are pinned.
    pub(super) fn pinned_page_header(&self, chat_id: ChatId, cx: &mut Context<Self>) -> AnyElement {
        let count = self
            .session()
            .map_or(0, |session| session.pinned_list(chat_id).len());
        let back = Button::new("pinned-back")
            .icon(IconName::ChevronLeft)
            .ghost()
            .tooltip(tr(keys::CREATE_GROUP_BACK))
            .accessibility_label(tr(keys::CREATE_GROUP_BACK))
            .on_click(cx.listener(|this, _, window, cx| {
                this.leave_pinned_page(window, cx);
            }));
        let identity = self.conversation_identity(
            header_view::HeaderIdentity {
                avatar: None,
                title: trn(keys::Q_CORE_PINNED_MESSAGES_COUNT, count),
                verify_icon: None,
                badges: Vec::new(),
                status_owner: chat_id.0,
                // Not connected: said here too, as in the chat's own header.
                status_line: self
                    .connection_shown()
                    .map(|state| state.label().to_string()),
                status_accent: false,
                status_indicator: None,
                info_target: None,
            },
            cx,
        );
        let toggle = (self.shell_layout().drawer() || self.frame.sidebar.hidden())
            .then(|| self.sidebar_toggle_button(cx))
            .flatten();
        let header = div()
            .id("conversation-header")
            .px(px(self.density().header_inset_x))
            .h(px(header_view::HEADER_HEIGHT))
            .flex_none()
            .map(|this| self.header_frame(this, cx))
            .flex()
            .items_center()
            .gap_1()
            .min_w_0()
            .children(toggle)
            .child(back)
            .child(identity);
        self.with_selection_bar(chat_id, header, cx)
    }

    /// The one button in the composer's place: unpin all, or for readers
    /// hide the pinned bar. Both ask first.
    pub(super) fn pinned_page_bar(
        &self,
        chat_id: ChatId,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let session = self.session()?;
        let list = session.pinned_list(chat_id);
        let newest = list.first()?.id;
        let can_pin = session
            .chats
            .get(&chat_id.0)
            .is_some_and(|chat| chat.can_pin_messages());
        let label = if can_pin {
            trn(keys::PINNED_UNPIN_ALL, list.len())
        } else {
            tr(keys::PINNED_HIDE_ALL).to_owned()
        };
        Some(
            div()
                .id("pinned-page-bar")
                .p_3()
                .map(|this| self.footer_bar_frame(this, cx))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    self.footer_action(Button::new("pinned-page-action").label(label), cx)
                        .rounded(crate::ui::chrome::bars::action_rounding(
                            self.chrome_metrics(),
                        ))
                        .w_full()
                        .max_w(px(360.))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let app = this.scoped_app(cx);
                            if can_pin {
                                crate::ui::message_actions::confirm_unpin_all(
                                    window, cx, app, chat_id,
                                );
                            } else {
                                crate::ui::message_actions::confirm_hide_pinned(
                                    window, cx, app, chat_id, newest,
                                );
                            }
                        })),
                )
                .into_any_element(),
        )
    }

    /// The page's rows: every pinned message, oldest first. Two stores feed
    /// them (`Session::pinned_list`), so any change builds them again.
    pub(super) fn pinned_rows_input(&self, chat: ChatId) -> Option<(HistoryRowsKey, RowsInput)> {
        let session = self.session()?;
        let list = session.pinned_list(chat);
        let ids: Vec<i64> = list.iter().map(|message| message.id.0).collect();
        let revision = |messages: Option<&qiro::state::HistoryMessages>| {
            messages.map_or((0, 0), |m| (m.instance(), m.revision()))
        };
        let source = RowsSource {
            list: "pinned-history",
            chat: Some(chat),
            scope: 0,
            messages: None,
            extra: hash_of((
                revision(session.messages.pinned_data(chat.0)),
                revision(session.histories.get(&chat.0).map(|h| &h.messages)),
                ids,
            )),
            window_epoch: 0,
            unread_anchor: None,
            translated: Some(chat),
            tail: Some(0),
        };
        Some(self.history_rows_input(source, None, || {
            let mut rows: Vec<HistoryMessage> = list.into_iter().rev().cloned().collect();
            self.apply_chat_translation(chat, &mut rows);
            rows
        }))
    }

    /// `chat` as the page draws it: nothing in it is unread.
    pub(super) fn pinned_page_chat(chat: Option<&ChatSummary>) -> Option<ChatSummary> {
        let mut chat = chat?.clone();
        chat.unread_count = 0;
        chat.unread_mention_count = 0;
        chat.unread_reaction_count = 0;
        chat.unread_poll_vote_count = 0;
        Some(chat)
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "pinned_page_tests.rs"]
mod tests;
