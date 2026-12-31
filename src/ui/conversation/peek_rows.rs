//! The messages of a mini chat (a long press on a chat,
//! `message_actions::chat_peek`) as the history draws them, in a list of
//! their own. Nothing in it opens, plays or marks anything read.
#![deny(clippy::indexing_slicing)]

use super::chat_palette::{ChatPalette, row_is_outgoing, with_palette};
use super::row_build::{RowBuild, RowSeed};
use super::row_chrome::ChromeInputs;
use super::*;
use crate::ui::event_log::EventLogRows;
use crate::ui::history_row::HistoryRow;
use gpui_kit::component::menu::ContextMenuExt as _;
use qiro::bubble_layout::HistoryWidth;
use qiro::go_to_message::{MessageListContext, go_to_message_offered};
use std::collections::HashMap;
use std::rc::Rc;

/// Pages come by themselves until this many messages fill the panel.
const FILL: usize = 30;
/// How far back the first unread message is looked for by itself.
const UNREAD_REACH: usize = 200;

/// Where the mini chat stands when it opens.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Landing {
    /// The first unread message is not among the pages yet.
    Waiting,
    /// It was scrolled to, there is none, or the reader scrolled.
    Placed,
}

/// The rows of an open mini chat and where it is scrolled.
pub(in crate::ui) struct PeekList {
    scroll: EventLogRows,
    rows: Rc<Vec<HistoryRow>>,
    /// The session's revision and the media the rows were built for.
    stamp: Option<(u64, (u64, usize))>,
    landing: Landing,
}

impl PeekList {
    pub(in crate::ui) fn new() -> Self {
        Self {
            scroll: EventLogRows::new(),
            rows: Rc::default(),
            stamp: None,
            landing: Landing::Waiting,
        }
    }

    pub(in crate::ui) fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// How far the end is below what shows.
    pub(in crate::ui) fn below(&self) -> Pixels {
        self.scroll
            .list()
            .estimated_distance_to_edges()
            .map_or(px(0.), |(_, below, _)| below)
    }

    pub(in crate::ui) fn scroll_to_end(&self) {
        self.scroll.list().scroll_to_end();
    }

    #[cfg(test)]
    #[cfg(feature = "demo-capture")]
    pub(in crate::ui) fn row_count(&self) -> usize {
        self.rows.len()
    }
}

/// The last message of a row: what the list knows the row by.
fn row_key(row: &HistoryRow) -> i64 {
    row.message_ids().last().map_or(0, |id| id.0)
}

impl QiroApp {
    /// Keep the open mini chat in step with the session: its rows, the
    /// files they show and the page they still need.
    pub(in crate::ui) fn chat_peek_upkeep(&mut self, cx: &mut Context<Self>) {
        let Some((chat_id, before, landing)) = self
            .message_ui
            .menu
            .peek()
            .map(|peek| (peek.chat_id, peek.list.stamp, peek.list.landing))
        else {
            return;
        };
        let media = self.history_media_signature();
        let Some(session) = self.session() else {
            return;
        };
        let stamp = (session.revision_without_file_progress(), media);
        if before == Some(stamp) && self.chrome_follows_revision() {
            return;
        }
        // shortcut: every change rebuilds all the rows; splice them as the
        // open chat does if long scrolls back get slow.
        let messages = session.chat_preview_messages(chat_id);
        let count = messages.len();
        let failed = session
            .chat_list
            .chat_preview_fetch
            .get(&chat_id)
            .is_some_and(|fetch| fetch.error().is_some());
        let chat = session.chats.get(&chat_id.0);
        let read = chat
            .filter(|chat| chat.unread_count > 0)
            .map(|chat| chat.last_read_inbox_message_id);
        // As in Telegram Desktop, the bar needs a read message above it.
        let anchor = read.filter(|read| messages.iter().any(|message| message.id.0 <= read.0));
        let roots = self.media_display_roots();
        let title = chat.map(|chat| chat.title.clone()).unwrap_or_default();
        let chrome = ChromeInputs {
            session: Some(session),
            chat,
            sender_name: &title,
            media_roots: &roots,
            wide: false,
            every_author: false,
        };
        let build = RowBuild {
            chrome: &chrome,
            epoch: 0,
            highlight: None,
            unread_anchor: anchor,
            is_secret: chat.is_some_and(|chat| matches!(chat.kind, ChatKind::Secret { .. })),
        };
        let (mut rows, _) = self.build_rows(messages.clone(), RowSeed::default(), None, &build);
        let keys: Vec<i64> = rows.iter().map(row_key).collect();
        for row in &mut rows {
            for id in row.message_ids() {
                // Its own id, as in `shot_rows`: what the history keeps by
                // message stays with the row in the history.
                if let Some(message) = row.message_mut(id) {
                    message.id = MessageId(id.0.saturating_neg());
                }
            }
        }
        let divider = rows.iter().position(HistoryRow::unread_divider);
        let older = !failed
            && (count < FILL
                || (landing == Landing::Waiting
                    && read.is_some()
                    && anchor.is_none()
                    && count < UNREAD_REACH));
        if let Some(live) = self.live.as_mut() {
            let _ = live.driver.fetch_chat_preview_media(chat_id, &messages);
            if older {
                let _ = live.driver.fetch_chat_preview_older(chat_id);
            }
        }
        let waits = older
            && self
                .session()
                .and_then(|session| session.chat_list.chat_preview_fetch.get(&chat_id))
                .is_some_and(|fetch| fetch.is_loading());
        let Some(peek) = self.message_ui.menu.peek_mut() else {
            return;
        };
        let list = &mut peek.list;
        list.scroll.sync(keys);
        let old: HashMap<i64, &HistoryRow> = list.rows.iter().map(|r| (row_key(r), r)).collect();
        for (ix, row) in rows.iter().enumerate() {
            if old
                .get(&row_key(row))
                .is_some_and(|old| !old.renders_like(row))
            {
                list.scroll.list().remeasure_items(ix..ix.saturating_add(1));
            }
        }
        if before.is_some_and(|(_, shown)| shown != media) {
            list.scroll.list().remeasure();
        }
        if landing == Landing::Waiting && count > 0 {
            if let Some(item_ix) = divider {
                list.scroll.list().scroll_to(ListOffset {
                    item_ix,
                    offset_in_item: px(0.),
                });
            }
            if divider.is_some() || !waits {
                list.landing = Landing::Placed;
            }
        }
        list.rows = Rc::new(rows);
        list.stamp = Some(stamp);
        cx.notify();
    }

    /// The opened mini chat's list asks for older messages at its top.
    pub(in crate::ui) fn hook_chat_peek_scroll(&mut self, cx: &mut Context<Self>) {
        let Some(peek) = self.message_ui.menu.peek() else {
            return;
        };
        let app = cx.weak_entity();
        let screen = self.screen_epoch();
        let chat_id = peek.chat_id;
        // Runs while the list holds its own state: what follows waits until
        // the scroll event is done.
        peek.list
            .scroll
            .list()
            .set_scroll_handler(move |event, _, cx| {
                let at_top = event.visible_range.start == 0;
                let app = app.clone();
                // window-scope: `in_screen_scope`, the peek is the main window's.
                cx.defer(move |cx| {
                    app.update(cx, |this, cx| {
                        this.in_screen_scope(screen, cx, |this, cx| {
                            this.chat_peek_scrolled(chat_id, at_top, cx);
                        });
                    })
                    .ok();
                });
            });
    }

    fn chat_peek_scrolled(&mut self, chat_id: ChatId, at_top: bool, cx: &mut Context<Self>) {
        let Some(peek) = self.message_ui.menu.peek_mut() else {
            return;
        };
        if peek.chat_id != chat_id {
            return;
        }
        peek.list.landing = Landing::Placed;
        let failed = self
            .session()
            .and_then(|session| session.chat_list.chat_preview_fetch.get(&chat_id))
            .is_some_and(|fetch| fetch.error().is_some());
        // A refused page waits for its Retry.
        if at_top && !failed {
            self.load_older_chat_peek(chat_id, cx);
        }
    }

    pub(in crate::ui) fn load_older_chat_peek(&mut self, chat_id: ChatId, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            let _ = live.driver.fetch_chat_preview_older(chat_id);
        }
        cx.notify();
    }

    /// The scrolling messages of the mini chat, `width` wide.
    pub(in crate::ui) fn chat_peek_rows(
        &self,
        chat_id: ChatId,
        peek: &PeekList,
        width: f32,
        cx: &mut Context<Self>,
    ) -> List {
        let chat_look = self.chat_look(Some(chat_id.0), cx);
        let palette = self.chat_palette_of(Some(chat_id), &chat_look, cx);
        let look = BubbleLook {
            wide: false,
            history: HistoryWidth::new(width),
            out_fill: chat_look.outgoing,
            ..self.bubble_look(cx)
        };
        let rows = Rc::clone(&peek.rows);
        let app = cx.weak_entity();
        list(peek.scroll.list().clone(), move |ix, _, cx| {
            rows.get(ix)
                .and_then(|row| {
                    app.update(cx, |this, cx| {
                        this.chat_peek_row(chat_id, row, look, palette, cx)
                    })
                    .ok()
                })
                .unwrap_or_else(|| div().into_any_element())
        })
        .size_full()
    }

    fn chat_peek_row(
        &self,
        chat_id: ChatId,
        row: &HistoryRow,
        look: BubbleLook,
        palette: Option<ChatPalette>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let body = with_palette(palette, row_is_outgoing(row), || {
            self.render_history_row_body(row, crate::ui::history::CornerActions::Absent, look, cx)
        });
        let day = row.day_label().map(|label| {
            with_palette(palette, false, || {
                day_separator(label, cx).into_any_element()
            })
        });
        let bar = row.unread_divider().then(|| {
            with_palette(palette, false, || {
                unread_divider(false, false, Rc::default(), self.chrome_metrics(), cx)
                    .into_any_element()
            })
        });
        div()
            .w_full()
            .px(px(crate::ui::chat_wide_ui::ROW_INSET))
            .pb(px(self.density().message_gap))
            .children(day)
            .children(bar)
            .child(div().relative().child(body).child(self.chat_peek_cover(
                chat_id,
                row_key(row).saturating_neg(),
                cx,
            )))
            .into_any_element()
    }

    /// What lies over a message of the mini chat: it takes every press, so
    /// the message only shows, and offers "Go to Message".
    fn chat_peek_cover(&self, chat_id: ChatId, id: i64, cx: &mut Context<Self>) -> AnyElement {
        let message_id = MessageId(id);
        let cover = div()
            .id(("chat-preview-row", id as u64))
            .debug_selector(|| "chat-preview-row".into())
            .absolute()
            .inset_0()
            .block_mouse_except_scroll();
        if !go_to_message_offered(MessageListContext::ChatPreview, message_id, false) {
            return cover.into_any_element();
        }
        let owner = cx.entity().downgrade();
        cover
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if event.click_count() == 2 {
                    this.go_to_message_in(chat_id, message_id, window, cx);
                }
            }))
            .context_menu(move |menu, _, _| {
                let owner = owner.clone();
                menu.item(
                    gpui_kit::component::menu::PopupMenuItem::new(tr(keys::Q_CHAT_GO_TO_MESSAGE))
                        .icon(IconName::MessageSquare)
                        .on_click(move |_, window, cx| {
                            let _ = owner.update(cx, |this, cx| {
                                this.go_to_message_in(chat_id, message_id, window, cx);
                            });
                        }),
                )
            })
            .into_any_element()
    }
}
