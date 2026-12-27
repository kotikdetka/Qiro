//! Methods moved out of `search_ui.rs` to keep files under 1000 lines.

use super::*;
use crate::ui::chat_list_keys::SearchRow;
use crate::ui::menu_states::ChatMenuState;
use qiro::lang::{keys, tr, tr_with};

impl QiroApp {
    pub(in crate::ui) fn search_results(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // The keys walk the results in the order this frame draws them.
        self.chat_list.keys.begin_search_rows();
        let session = self.session();
        let status = session
            .map(|s| s.search.search.status())
            .unwrap_or(SearchStateView::Closed);
        let recents = session.is_some_and(|s| s.search.search.is_recents());
        let query = session
            .map(|s| s.search.search.query.clone())
            .unwrap_or_default();
        let chat_ids: Vec<ChatId> = session
            .map(|s| s.search.search.merged_chat_ids())
            .unwrap_or_default();
        let tab = session.map_or(SearchTab::Chats, |s| {
            SearchTab::of(&s.search.search.filters)
        });
        let public_scope = session.is_some_and(|s| {
            s.search.search.filters.scope() == SearchScope::PublicPosts && !recents
        });
        let apps_scope = tab == SearchTab::Apps;
        // The Channels tab lists its channels until a query is typed; the
        // media tabs list their kind of message from every chat.
        let channels_idle = tab == SearchTab::Channels && query.trim().is_empty();
        // Photos, Videos and Voice list everything whatever is typed.
        let browsing_media = tab.is_media() && (query.trim().is_empty() || !tab.takes_query());
        let show_chats = matches!(tab, SearchTab::Chats | SearchTab::Channels) && !channels_idle;
        let show_messages = !matches!(tab, SearchTab::Apps | SearchTab::Downloads)
            && !channels_idle
            && !(tab == SearchTab::Posts && query.trim().is_empty());
        let limits_exceeded = session.is_some_and(|s| s.search.search.public_limits_exceeded());
        let messages: Vec<(ChatId, MessageId, String, String, i32)> = session
            .map(|s| {
                s.search
                    .search
                    .messages
                    .iter()
                    .map(|hit| {
                        let title = s
                            .chats
                            .get(&hit.chat_id.0)
                            .map(|c| c.title.clone())
                            .unwrap_or_else(|| {
                                tr_with(
                                    keys::Q_CORE_CHAT,
                                    &[("chat_id", &hit.chat_id.0.to_string())],
                                )
                            });
                        (
                            hit.chat_id,
                            hit.message_id,
                            title,
                            hit.preview.clone(),
                            hit.date,
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let chats: Vec<(ChatId, String, String)> = session
            .map(|s| {
                chat_ids
                    .into_iter()
                    .map(|id| {
                        s.chats
                            .get(&id.0)
                            .map(|chat| (chat.id, chat.title.clone(), chat.sidebar_preview()))
                            .unwrap_or_else(|| {
                                (
                                    id,
                                    tr_with(keys::Q_CORE_CHAT_3, &[("id", &id.0.to_string())]),
                                    String::new(),
                                )
                            })
                    })
                    .collect()
            })
            .unwrap_or_default();
        // Phase 7.2: `searchPublicChats` hits (public username/title lookup).
        // TDLib excludes known chats from these results, so they are shown
        // as their own section rather than merged into `Chats`.
        let public_chats: Vec<(ChatId, String, String)> = session
            .map(|s| {
                s.search
                    .search
                    .public_only_chat_ids()
                    .iter()
                    .map(|id| {
                        s.chats
                            .get(&id.0)
                            .map(|chat| {
                                let line =
                                    public_line(s, chat).unwrap_or_else(|| chat.sidebar_preview());
                                (chat.id, chat.title.clone(), line)
                            })
                            .unwrap_or_else(|| {
                                (
                                    *id,
                                    tr_with(keys::Q_CORE_CHAT_3, &[("id", &id.0.to_string())]),
                                    String::new(),
                                )
                            })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let only_channels = |rows: Vec<(ChatId, String, String)>| -> Vec<(ChatId, String, String)> {
            if tab != SearchTab::Channels {
                return rows;
            }
            rows.into_iter()
                .filter(|(id, ..)| {
                    session
                        .and_then(|s| s.chats.get(&id.0))
                        .is_some_and(|chat| chat.is_channel())
                })
                .collect()
        };
        let chats = only_channels(chats);
        let public_chats = only_channels(public_chats);
        let ads: Vec<qiro::state::SponsoredChat> = session
            .filter(|_| tab == SearchTab::Chats)
            .map(|s| {
                s.search
                    .search
                    .shown_sponsored()
                    .into_iter()
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let has_results = !chats.is_empty()
            || !ads.is_empty()
            || !public_chats.is_empty()
            || !messages.is_empty();
        // Only states the results don't already show: still loading with
        // nothing yet, nothing found, failure.
        let mut waiting = false;
        let hint = match status {
            _ if apps_scope || channels_idle || tab == SearchTab::Downloads => String::new(),
            _ if tab == SearchTab::Posts && query.trim().is_empty() => tab.idle_hint().to_string(),
            SearchStateView::Idle if tab != SearchTab::Chats => tab.idle_hint().to_string(),
            SearchStateView::Idle if recents && has_results => String::new(),
            SearchStateView::Idle if query.trim().is_empty() => tab.idle_hint().to_string(),
            // Typed, waiting for the debounce: the search is on its way.
            SearchStateView::Idle if has_results => String::new(),
            SearchStateView::Idle => {
                tr_with(keys::Q_CHAT_SEARCHING_3, &[("query", &query.to_string())])
            }
            SearchStateView::Searching if has_results => String::new(),
            SearchStateView::Searching if recents || browsing_media => {
                waiting = true;
                String::new()
            }
            SearchStateView::Searching => {
                tr_with(keys::Q_CHAT_SEARCHING_3, &[("query", &query.to_string())])
            }
            SearchStateView::Empty if browsing_media => tab.idle_hint().to_string(),
            SearchStateView::Empty if tab == SearchTab::Channels => tr_with(
                keys::Q_CHAT_NO_CHANNELS_MATCH,
                &[("query", &query.to_string())],
            ),
            SearchStateView::Empty if tab.is_media() => tr_with(
                keys::Q_CHAT_NOTHING_MATCHES,
                &[("query", &query.to_string())],
            ),
            SearchStateView::Ready => String::new(),
            SearchStateView::Empty if public_scope && limits_exceeded => {
                tr(keys::Q_CHAT_THE_FREE_DAILY_LIMIT_FOR).to_string()
            }
            SearchStateView::Empty if public_scope => tr_with(
                keys::Q_CHAT_NO_PUBLIC_POSTS_MATCH,
                &[("query", &query.to_string())],
            ),
            SearchStateView::Empty => tr_with(
                keys::Q_CHAT_NO_CHATS_OR_MESSAGES_MATCH,
                &[("query", &query.to_string())],
            ),
            SearchStateView::Failed => tr(keys::Q_CHAT_SEARCH_FAILED).to_string(),
            SearchStateView::Closed => String::new(),
        };
        let chat_heading = if recents {
            tr(keys::Q_CHAT_RECENT)
        } else {
            tr(keys::RECENT_CHATS)
        };
        let message_heading = if public_scope {
            tr(keys::SEARCH_TAB_PUBLIC_POSTS)
        } else {
            tr(keys::Q_CHAT_MESSAGES)
        };
        let confirm = session.and_then(|s| s.search.search.confirm.clone());
        let messages_empty = messages.is_empty();
        // A new query, tab or filter starts the list from its top.
        if let Some(search) = session.map(|s| &s.search.search) {
            if self.search_ui.seen_epoch.get() != search.epoch {
                self.search_ui.seen_epoch.set(search.epoch);
                self.search_ui
                    .results_scroll
                    .set_offset(point(px(0.), px(0.)));
            }
            // Infinite scroll: look again once this frame is laid out, so a
            // page that left the list short of the viewport asks for more.
            let tabs = &search.tabs;
            if tabs.has_more() && !tabs.loading_more() && !tabs.more_failed() {
                self.defer_screen(cx, move |this, cx| {
                    this.maybe_load_more_search(cx);
                });
            }
        }
        let bar = self.search_filter_bar(cx);
        let body = div()
            .id("search-results-body")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.search_ui.results_scroll)
            .on_scroll(cx.listener(|this, _, _, cx| {
                if this
                    .session()
                    .is_some_and(|s| s.search.search.tabs.has_more())
                {
                    this.notify_sidebar(cx);
                }
            }))
            .when(tab == SearchTab::Posts, |this| {
                this.children(self.posts_quota_line(cx))
                    .children(self.posts_paid_block(cx))
            })
            .when(tab == SearchTab::Downloads, |this| {
                this.child(self.search_downloads_block(&query, cx))
            })
            .when(channels_idle, |this| {
                this.children(self.channels_tab_block(cx))
            })
            .when(apps_scope, |this| {
                this.child(self.apps_tab_block(&query, cx))
            })
            .when_some(
                (recents && tab == SearchTab::Chats)
                    .then(|| self.frequent_contacts(cx))
                    .flatten(),
                |this, strip| this.child(strip),
            )
            .when_some(confirm, |this, confirm| {
                this.child(self.search_confirm_row(confirm, cx))
            })
            .when(waiting, |this| {
                this.child(crate::ui::scroll_load::waiting_block("search-waiting"))
            })
            .when(!hint.is_empty(), |this| {
                // Centred with air around it, so a long query wraps as a
                // note instead of running edge to edge of the column.
                this.child(
                    div()
                        .px(px(8.))
                        .py(px(12.))
                        .text_center()
                        .text_size(px(13.))
                        .text_color(cx.theme().muted_foreground)
                        .child(hint),
                )
            })
            .when(!chats.is_empty() && show_chats, |this| {
                let keys: Vec<SearchRow> =
                    chats.iter().map(|(id, ..)| SearchRow::Chat(*id)).collect();
                let mut block = div()
                    .on_children_prepainted(self.chat_list.keys.section_bounds_recorder(keys))
                    .id("search-chats")
                    .flex()
                    .flex_col()
                    .mx(-px(self.density().sidebar_inset_x))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(search_section_heading(chat_heading, cx))
                            // Slice CL2: "Clear" on the Recent heading —
                            // `clearRecentlyFoundChats` (TGX
                            // `SearchManager.clearRecentlyFoundChats`).
                            .when(recents, |this| {
                                this.child(
                                    search_section_link(
                                        "clear-search-recents",
                                        tr(keys::Q_CHAT_CLEAR),
                                        cx,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.set_search_prompt(
                                                Some(SearchConfirm::ClearRecents),
                                                cx,
                                            );
                                        },
                                    )),
                                )
                            }),
                    );
                for (id, title, preview) in chats {
                    let row = if recents {
                        // tdesktop: the entry menu instead of a chat's own.
                        self.search_chat_peer_row(("search-chat", id.0 as u64), id, title, cx)
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                                    this.message_ui
                                        .menu
                                        .open_row(ChatMenuState::recent(id, event.position));
                                    cx.notify();
                                }),
                            )
                    } else {
                        let photo = self.chat_photo_for_row(id);
                        let badge = self.list_qiro_badge(id, cx);
                        search_hit_row(
                            ("search-chat", id.0 as u64),
                            title,
                            preview,
                            None,
                            &query,
                            photo,
                            badge,
                            self.row_density(),
                            cx,
                            move |this, window, cx| {
                                this.select_search_chat(id, window, cx);
                                this.focus_clicked_chat(id, window, cx);
                            },
                        )
                    };
                    block = block.child(self.chat_search_nav_row(row, SearchRow::Chat(id), cx));
                }
                this.child(block)
            })
            .when_some(self.story_search_section(&query, cx), |this, section| {
                this.child(section)
            })
            .when(
                (!public_chats.is_empty() || !ads.is_empty()) && show_chats,
                |this| {
                    let keys: Vec<SearchRow> = ads
                        .iter()
                        .map(|ad| ad.chat_id)
                        .chain(public_chats.iter().map(|(id, ..)| *id))
                        .map(SearchRow::PublicChat)
                        .collect();
                    let mut block = div()
                        .on_children_prepainted(self.chat_list.keys.section_bounds_recorder(keys))
                        .id("search-public-chats")
                        .flex()
                        .flex_col()
                        .mx(-px(self.density().sidebar_inset_x))
                        .child(search_section_heading(tr(keys::Q_CHAT_PUBLIC_CHATS), cx));
                    // Telegram puts the ads first among the public chats.
                    for ad in ads {
                        let row = SearchRow::PublicChat(ad.chat_id);
                        let hit = self.sponsored_chat_row(ad, &query, cx);
                        block = block.child(self.chat_search_nav_row(hit, row, cx));
                    }
                    for (id, title, preview) in public_chats {
                        let photo = self.chat_photo_for_row(id);
                        let badge = self.list_qiro_badge(id, cx);
                        let row = search_hit_row(
                            ("search-public-chat", id.0 as u64),
                            title,
                            preview,
                            None,
                            &query,
                            photo,
                            badge,
                            self.row_density(),
                            cx,
                            move |this, window, cx| {
                                this.select_search_chat(id, window, cx);
                                this.focus_clicked_chat(id, window, cx);
                            },
                        );
                        block = block.child(self.chat_search_nav_row(
                            row,
                            SearchRow::PublicChat(id),
                            cx,
                        ));
                    }
                    this.child(block)
                },
            )
            .when(!messages.is_empty() && show_messages, |this| {
                if let Some(media) = tab.media_tab() {
                    return this.children(self.search_media_block(media, cx));
                }
                let keys: Vec<SearchRow> = messages
                    .iter()
                    .map(|(chat_id, message_id, ..)| SearchRow::Message(*chat_id, *message_id))
                    .collect();
                let mut block = div()
                    .on_children_prepainted(self.chat_list.keys.section_bounds_recorder(keys))
                    .id("search-messages")
                    .flex()
                    .flex_col()
                    .mx(-px(self.density().sidebar_inset_x))
                    .child(search_section_heading(message_heading, cx));
                for (chat_id, message_id, title, preview, date) in messages {
                    let photo = self.chat_photo_for_row(chat_id);
                    let badge = self.list_qiro_badge(chat_id, cx);
                    let row = search_hit_row(
                        super::search_hit_id("search-msg", chat_id, message_id),
                        title,
                        preview,
                        Some(date),
                        &query,
                        photo,
                        badge,
                        self.row_density(),
                        cx,
                        move |this, window, cx| {
                            this.select_search_message(chat_id, message_id, window, cx);
                            this.focus_clicked_chat(chat_id, window, cx);
                        },
                    );
                    block = block.child(self.chat_search_nav_row(
                        row,
                        SearchRow::Message(chat_id, message_id),
                        cx,
                    ));
                }
                this.child(block)
            })
            .when(!messages_empty && show_messages, |this| {
                this.children(self.search_load_more_row(cx))
            });
        div()
            .id("search-results")
            .role(gpui_kit::Role::Group)
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .on_mouse_move(cx.listener(|this, _, _, cx| this.chat_list_mouse_moved(cx)))
            .children(bar)
            .child(body)
    }
}
