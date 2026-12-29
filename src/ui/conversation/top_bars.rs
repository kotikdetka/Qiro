//! The header and the bars above a chat's history: one list, so the
//! stacked history and the Header slice (Floating) show the same bars in
//! the same order (docs/decisions/floating-layout.md).

use super::*;
use qiro::lang::{keys, tr};

impl QiroApp {
    /// The history shows a reply thread's list (`history_body`).
    fn thread_shown(&self) -> bool {
        let Some(session) = self.session() else {
            return false;
        };
        !session.thread_unavailable()
            && session.open_chat_id().is_some_and(|id| {
                session.thread_for_chat(id).is_some_and(|thread| {
                    !matches!(thread.status, qiro::state::ThreadStatus::Failed(_))
                })
            })
    }

    /// The header slice's content when the bars float: one card with the
    /// header on top and every bar over the history under it, an inset
    /// hairline apart (the player, call and capture bars first, then the
    /// chat's own). With no bars it is the header pill. It blocks clicks
    /// to the rows under it.
    #[inline(never)]
    pub(super) fn floating_bars(&mut self, mode: PaneMode, cx: &mut Context<Self>) -> AnyElement {
        let (header, bars) = match mode {
            // No chat: no header, unless it holds the only way back to a
            // hidden sidebar.
            PaneMode::Ready
                if self.session().and_then(|s| s.open_chat_id()).is_none()
                    && !self.shell_layout().drawer()
                    && !self.frame.sidebar.hidden() =>
            {
                (None, Vec::new())
            }
            PaneMode::Ready => {
                let (header, bars) = self.history_bars(cx);
                (Some(header), bars)
            }
            PaneMode::Synthetic | PaneMode::Connecting => (None, Vec::new()),
        };
        let rows: Vec<AnyElement> = header
            .into_iter()
            .chain(self.call_rows(cx))
            .chain(bars)
            .collect();
        if rows.is_empty() {
            return Empty.into_any_element();
        }
        let inset = px(self.density().header_inset_x);
        let mut card = div()
            .id("conversation-bars-card")
            .flex()
            .flex_col()
            .block_mouse_except_scroll()
            .map(|this| self.stack_card(this, cx))
            .map(crate::ui::chrome::frames::card_clip);
        for (ix, row) in rows.into_iter().enumerate() {
            if ix > 0 {
                card = card.child(crate::ui::chrome::bars::card_divider(inset, cx.theme()));
            }
            card = card.child(row);
        }
        card.into_any_element()
    }

    /// The pane holds a list of chats (topics, saved chats), the one body
    /// that does not stand on the chat's wallpaper (`history_body`).
    pub(super) fn chats_list_in_pane(&self, forum_on_screen: bool) -> bool {
        let Some(session) = self.session() else {
            return false;
        };
        let Some(chat_id) = session.open_chat_id() else {
            return false;
        };
        if self.pinned_list_open_for(chat_id) {
            return false;
        }
        self.saved_mode() == Some(crate::ui::saved_sublists::SavedMode::Sublists)
            || (!forum_on_screen
                && session
                    .chats
                    .get(&chat_id.0)
                    .is_some_and(|chat| chat.is_forum_chat())
                && session.open_forum_topic().is_none()
                && session.thread_for_chat(chat_id).is_none()
                && !session.subsection_tabs_used_for(chat_id)
                && session.chat_views_as_topics(chat_id))
    }

    /// A reply thread's root bar and, when shown, its info card.
    pub(super) fn thread_bars(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let card = self
            .chat_ui
            .info_card
            .thread()
            .then(|| self.thread_info_card(cx))
            .flatten();
        self.thread_root_bar(cx).into_iter().chain(card).collect()
    }

    /// The header, and every other bar above the history's body, top to
    /// bottom.
    #[inline(never)]
    pub(super) fn history_bars(&mut self, cx: &mut Context<Self>) -> (AnyElement, Vec<AnyElement>) {
        if let Some(chat) = self.pinned_page() {
            let header = self.pinned_page_header(chat, cx);
            return (self.with_island(header, cx), Vec::new());
        }
        let session = self.session();
        let open = session.and_then(|s| s.open_chat_id());
        let chat = open.and_then(|id| session.and_then(|s| s.chats.get(&id.0)));
        let title = chat
            .map(|c| c.title.clone())
            .unwrap_or_else(|| tr(keys::Q_CHAT_NO_CHAT_SELECTED).into());
        let chat_actions = chat.and_then(|chat| {
            chat.supported().then_some((
                chat.id,
                session.is_some_and(|s| s.effective_muted(chat)),
                chat.notification_settings.is_muted_forever(),
                chat.in_archive(),
            ))
        });
        let peer_typing = chat.is_some_and(|c| c.is_peer_typing());
        let tabs_used =
            open.is_some_and(|id| session.is_some_and(|s| s.subsection_tabs_used_for(id)));
        let topic_info = open.and_then(|id| session.and_then(|s| s.open_topic_info(id)));
        let chat_search_open = session.is_some_and(|s| s.search.chat_search.is_open());
        // No open chat: no header card at all (Qiro shows the bare wallpaper).
        let header = if open.is_some() {
            self.conversation_header(&title, chat_actions, peer_typing, cx)
                .into_any_element()
        } else {
            div().into_any_element()
        };
        let mut bars = Vec::new();
        if let Some(info) = topic_info.clone().filter(|_| !tabs_used) {
            bars.push(self.forum_topic_strip(&info, cx).into_any_element());
        }
        if let Some(info) = topic_info.filter(|_| self.chat_ui.info_card.topic()) {
            bars.push(self.topic_info_card(&info, cx));
        }
        bars.extend(self.subsection_tabs_strip(SubsectionTabsMode::Top, cx));
        bars.extend(self.saved_tags_bar(cx));
        bars.extend(self.bot_info_panel(cx));
        if let Some(chat_id) = open {
            bars.extend(self.chat_top_bars(chat_id, cx));
            bars.extend(self.pinned_message_banner(chat_id, cx));
        }
        bars.extend(self.pending_bot_reply(cx));
        if chat_search_open && !self.sidebar_hosts_chat_search() {
            bars.push(self.chat_search_bar(cx).into_any_element());
        }
        if self.thread_shown() {
            bars.extend(self.thread_bars(cx));
        }
        let header = self.with_island(header, cx);
        (header, bars)
    }
}
