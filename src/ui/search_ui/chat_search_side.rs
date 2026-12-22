//! In-chat search in the chat-list column, as Qiro shows it: the
//! sidebar's field searches the open chat, "Search scope" rows under it
//! say where (this chat or all chats) and what (message type), and the
//! hits fill the column. The chat itself stays uncovered.

use super::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use qiro::lang::{keys, tr, tr_with};

/// Qiro's "Search scope" rows: 40 high, the icon slot 24.
const SCOPE_ROW: f32 = 40.;
const SCOPE_ICON: f32 = 24.;

/// The message types the type row offers, in Qiro's order.
const TYPE_KINDS: [SearchMediaKind; 7] = [
    SearchMediaKind::All,
    SearchMediaKind::Photos,
    SearchMediaKind::Videos,
    SearchMediaKind::Files,
    SearchMediaKind::Music,
    SearchMediaKind::Voice,
    SearchMediaKind::Links,
];

fn type_label(kind: SearchMediaKind) -> &'static str {
    match kind {
        SearchMediaKind::All => tr(keys::Q_SEARCH_ALL_TYPES),
        other => other.label(),
    }
}

impl QiroApp {
    /// The column shows the open chat's search: the main window, with its
    /// sidebar on screen, searching the chat it has open. Elsewhere the
    /// search keeps its bar over the chat.
    pub(in crate::ui) fn sidebar_hosts_chat_search(&self) -> bool {
        self.windows.scope.is_none()
            && !self.frame.sidebar.hidden()
            && self.session().is_some_and(|s| {
                s.search.chat_search.is_open() && s.search.chat_search.chat_id() == s.open_chat_id()
            })
    }

    /// The same words over every chat (Qiro "My chats").
    fn chat_search_in_my_chats(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self
            .session()
            .map(|s| s.search.chat_search.query().to_owned())
            .unwrap_or_default();
        self.close_chat_search_ui(window, cx);
        self.open_search_ui(window, cx);
        self.search_ui
            .input
            .update(cx, |input, cx| input.set_value(&query, window, cx));
        self.sync_search_query(&query, cx);
    }

    pub(in crate::ui) fn chat_search_side(&self, cx: &mut Context<Self>) -> AnyElement {
        let session = self.session();
        let chat_id = session.and_then(|s| s.search.chat_search.chat_id());
        let query = session
            .map(|s| s.search.chat_search.query().to_owned())
            .unwrap_or_default();
        let media = session
            .map(|s| s.search.chat_search.media())
            .unwrap_or_default();
        let status = session
            .map(|s| s.search.chat_search.status())
            .unwrap_or(SearchStateView::Closed);
        let position = session
            .map(|s| s.search.chat_search.position_label())
            .unwrap_or_default();
        let picker = session.and_then(|s| s.search.chat_search.from_picker().cloned());
        let picker_open = picker.is_some();
        let can_pick = session.is_some_and(|s| s.chat_search_can_pick_sender());
        let sender = session.and_then(|s| {
            s.search
                .chat_search
                .sender()
                .map(|sender| (sender, s.sender_label(sender)))
        });
        let more_failed = session.is_some_and(|s| s.search.chat_search.more_failed());
        let hits: Vec<(MessageId, String, i32, bool)> = session
            .map(|s| {
                let search = &s.search.chat_search;
                search
                    .hits()
                    .iter()
                    .enumerate()
                    .map(|(i, hit)| {
                        (
                            hit.message_id,
                            hit.preview.clone(),
                            hit.date,
                            search.selected() == Some(i),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let (chat_title, chat_photo) = chat_id.map_or_else(
            || (String::new(), None),
            |id| {
                let title = session
                    .and_then(|s| s.chats.get(&id.0))
                    .map(|c| c.title.clone())
                    .unwrap_or_default();
                (title, self.chat_photo_for_row(id))
            },
        );
        let muted = cx.theme().muted_foreground;
        let owner = cx.entity().downgrade();

        // The field: the sidebar's pill, searching this chat (or its
        // members while "From" picks one); "from" and calendar inside it.
        let icon_button = |id: &'static str, icon: IconName, label: &'static str| {
            Button::new(id)
                .icon(icon)
                .ghost()
                .xsmall()
                .tooltip(label)
                .accessibility_label(label)
        };
        let field = div().id("chat-search-side-field").flex_1().min_w_0().child(
            crate::ui::chrome::list_parts::search_field(
                div()
                    // square: search_field rounds it.
                    .h(px(self.row_density().search_field))
                    .flex()
                    .items_center()
                    .pl(px(12.))
                    .pr(px(6.))
                    .bg(cx.theme().secondary)
                    .child(Icon::new(IconName::Search).size(px(16.)).text_color(muted))
                    .child(
                        div().flex_1().min_w_0().ml(px(-8.)).child(
                            Textarea::new(if picker_open {
                                &self.search_ui.member_input
                            } else {
                                &self.search_ui.chat_input
                            })
                            .aria_label(if picker_open {
                                tr(keys::Q_CHAT_SEARCH_MEMBERS)
                            } else {
                                tr(keys::Q_CHAT_SEARCH_THIS_CONVERSATION)
                            })
                            .focus_bordered(false)
                            .bg(gpui_kit::transparent_black())
                            .border_0()
                            .pl_0()
                            .h(px(self.row_density().search_field)),
                        ),
                    )
                    .when(can_pick, |this| {
                        this.child(
                            icon_button(
                                "chat-search-side-from",
                                IconName::User,
                                tr(keys::Q_CHAT_FROM),
                            )
                            .selected(picker_open || sender.is_some())
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.toggle_chat_search_picker(window, cx);
                                },
                            )),
                        )
                    })
                    .child(
                        icon_button(
                            "chat-search-side-calendar",
                            IconName::Calendar,
                            tr(keys::Q_CHAT_JUMP_TO_DATE),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.open_jump_date_ui(cx))),
                    ),
                self.chrome_metrics(),
            ),
        );
        let top = div()
            .flex()
            .items_center()
            .gap_2()
            .w_full()
            .min_w_0()
            .child(div().flex_none().child(self.main_navigation_menu(cx)))
            .child(field);

        // One "Search scope" row: icon, a menu button, and a cross.
        let close_x = |id: &'static str| {
            Button::new(id)
                .icon(IconName::X)
                .ghost()
                .xsmall()
                .text_color(muted)
        };
        let scope_row = |icon: AnyElement, menu: AnyElement, cross: Button| {
            div()
                .flex()
                .items_center()
                .h(px(SCOPE_ROW))
                .pl(px(10.))
                .pr(px(10.))
                .gap(px(10.))
                .child(
                    div()
                        .flex_none()
                        .size(px(SCOPE_ICON))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon),
                )
                .child(div().flex().flex_1().min_w_0().child(menu))
                .child(cross)
        };
        let menu_label = |text: String| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .text_size(px(13.))
                .font_semibold()
                .child(div().truncate().child(text))
                .child(Icon::new(IconName::ChevronDown).size(px(16.)))
        };
        let this_chat = tr(keys::SEARCH_TAB_THIS_CHAT);
        let chat_row = scope_row(
            crate::ui::chat_row::chat_avatar(&chat_title, chat_photo.as_deref(), SCOPE_ICON)
                .into_any_element(),
            {
                let owner = owner.clone();
                Button::new("chat-search-side-scope")
                    .ghost()
                    .xsmall()
                    .child(menu_label(this_chat.to_string()))
                    .dropdown_menu(move |menu: PopupMenu, _, _| {
                        let owner = owner.clone();
                        menu.item(PopupMenuItem::new(tr(keys::SEARCH_TAB_THIS_CHAT)).checked(true))
                            .item(
                                PopupMenuItem::new(tr(keys::Q_SEARCH_MY_CHATS))
                                    .icon(IconName::MessageSquare)
                                    .on_click(move |_, window, cx| {
                                        let _ = owner.update(cx, |this, cx| {
                                            this.chat_search_in_my_chats(window, cx);
                                        });
                                    }),
                            )
                    })
                    .into_any_element()
            },
            close_x("chat-search-side-close")
                .tooltip(tr(keys::Q_CHAT_CLOSE_SEARCH))
                .accessibility_label(tr(keys::Q_CHAT_CLOSE_SEARCH))
                .on_click(cx.listener(|this, _, window, cx| this.close_chat_search_ui(window, cx))),
        );
        let type_row = scope_row(
            crate::ui::pressable::row_icon(IconName::LayoutDashboard)
                .text_color(muted)
                .into_any_element(),
            {
                let owner = owner.clone();
                Button::new("chat-search-side-type")
                    .ghost()
                    .xsmall()
                    .child(menu_label(type_label(media).to_string()))
                    .dropdown_menu(move |mut menu: PopupMenu, _, _| {
                        for kind in TYPE_KINDS {
                            let owner = owner.clone();
                            menu = menu.item(
                                PopupMenuItem::new(type_label(kind))
                                    .checked(media == kind)
                                    .on_click(move |_, _, cx| {
                                        let _ = owner.update(cx, |this, cx| {
                                            this.chat_search_pick_media(kind, cx);
                                        });
                                    }),
                            );
                        }
                        menu
                    })
                    .into_any_element()
            },
            close_x("chat-search-side-type-reset")
                .tooltip(tr(keys::Q_SEARCH_ALL_TYPES))
                .accessibility_label(tr(keys::Q_SEARCH_ALL_TYPES))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.chat_search_pick_media(SearchMediaKind::All, cx);
                })),
        );
        let sender_row = sender.map(|(who, name)| {
            let photo = match who {
                MessageSender::User { user_id } => self.chat_photo_for_row(ChatId(user_id)),
                MessageSender::Chat { chat_id } => self.chat_photo_for_row(ChatId(chat_id)),
            };
            scope_row(
                crate::ui::chat_row::chat_avatar(&name, photo.as_deref(), SCOPE_ICON)
                    .into_any_element(),
                div()
                    .text_size(px(13.))
                    .font_semibold()
                    .truncate()
                    .child(tr_with(
                        keys::DLG_SEARCH_FROM,
                        &[("user", &name.to_string())],
                    ))
                    .into_any_element(),
                close_x("chat-search-side-from-reset")
                    .accessibility_label(tr(keys::Q_CHAT_FROM))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.chat_search_pick_sender(None, window, cx);
                    })),
            )
        });
        let scope = div()
            .flex()
            .flex_col()
            .border_b_1()
            .border_color(cx.theme().border)
            .pb_1()
            .child(
                div()
                    .px(px(14.))
                    .pt(px(10.))
                    .pb(px(4.))
                    .text_size(px(13.))
                    .text_color(muted)
                    .child(tr(keys::Q_SEARCH_SCOPE)),
            )
            .child(chat_row)
            .child(type_row)
            .children(sender_row);

        // Below: the member picker, the hits, or the resting hint.
        let body = if let Some(picker) = picker {
            div()
                .px_2()
                .pt_2()
                .child(self.chat_search_picker(&picker, cx))
                .into_any_element()
        } else if !hits.is_empty() {
            let mut list = div()
                .id("chat-search-side-hits")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .px_1()
                .gap_0p5();
            for (message_id, preview, date, selected) in hits {
                list = list.child(chat_search_hit_row(
                    message_id, preview, date, &query, selected, cx,
                ));
            }
            if more_failed {
                list = list.child(
                    Button::new("chat-search-side-retry")
                        .label(tr(keys::Q_CHAT_RETRY))
                        .secondary()
                        .small()
                        .rounded_full()
                        .on_click(cx.listener(|this, _, _, cx| this.chat_search_retry_more(cx))),
                );
            }
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .px(px(14.))
                        .py_1()
                        .gap_1()
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(12.))
                                .text_color(muted)
                                .child(position),
                        )
                        .child(
                            Button::new("chat-search-side-older")
                                .icon(IconName::ChevronUp)
                                .ghost()
                                .xsmall()
                                .tooltip(tr(keys::Q_CHAT_OLDER_MATCH))
                                .accessibility_label(tr(keys::Q_CHAT_OLDER_MATCH))
                                .on_click(cx.listener(|this, _, _, cx| this.chat_search_older(cx))),
                        )
                        .child(
                            Button::new("chat-search-side-newer")
                                .icon(IconName::ChevronDown)
                                .ghost()
                                .xsmall()
                                .tooltip(tr(keys::Q_CHAT_NEWER_MATCH))
                                .accessibility_label(tr(keys::Q_CHAT_NEWER_MATCH))
                                .on_click(cx.listener(|this, _, _, cx| this.chat_search_newer(cx))),
                        ),
                )
                .child(list)
                .into_any_element()
        } else {
            let text = match status {
                SearchStateView::Searching => tr(keys::Q_CHAT_SEARCHING_2).to_string(),
                SearchStateView::Empty => {
                    tr_with(keys::Q_CHAT_NO_MESSAGES_MATCH, &[("subject", &query)])
                }
                SearchStateView::Failed => tr(keys::Q_CHAT_SEARCH_IN_CHAT_FAILED).to_string(),
                _ => tr(keys::Q_SEARCH_MESSAGES_HINT).to_string(),
            };
            div()
                .flex()
                .flex_col()
                .items_center()
                .pt(px(72.))
                .px(px(24.))
                .gap(px(16.))
                .child(Icon::new(IconName::Search).size(px(64.)).text_color(muted))
                .child(
                    div()
                        .text_size(px(14.))
                        .text_color(muted)
                        .text_center()
                        .child(text),
                )
                .into_any_element()
        };
        div()
            .id("chat-search-side")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(top)
            .child(scope)
            .child(body)
            .into_any_element()
    }
}
