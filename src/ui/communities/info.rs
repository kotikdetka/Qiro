//! The community info panel's TDLib 1.8.70 part (tdesktop
//! `SetupCommunityContent`, `SetupCommunityEditChatsList`): "Show as One
//! Chat", the pending requests row, the chats in three sections, and
//! "Add a Chat to Community".
#![deny(clippy::indexing_slicing)]

use super::*;
use crate::ui::chat_row::RowPlace;
use crate::ui::pressable::action_row;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::switch_row::SwitchRowExt as _;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use qiro::telegram::envelope::ParsedCommunityChat;

/// Which section a community chat sits in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChatSection {
    /// "Chats you are in".
    Joined,
    /// "Chats you can view".
    Viewable,
    /// "Hidden chats": not joined and not viewable, and bots not joined.
    Requestable,
}

/// `CommunityChatJoined` / `IsCommunityChatViewable`.
pub(crate) fn chat_section(chat: &ParsedCommunityChat, joined: bool, bot: bool) -> ChatSection {
    if joined {
        ChatSection::Joined
    } else if !bot && chat.can_view_history {
        ChatSection::Viewable
    } else {
        ChatSection::Requestable
    }
}

impl QiroApp {
    fn community_chat_joined(&self, chat_id: i64) -> bool {
        self.session()
            .and_then(|s| s.chats.get(&chat_id))
            .is_some_and(|chat| chat.in_main_list() || chat.in_archive())
    }

    /// A row of a section: open what can be opened, else the join
    /// question or why the chat can't be joined
    /// (`OpenCommunityLinkedPeer`).
    fn open_community_member_chat(
        &mut self,
        chat: ParsedCommunityChat,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let kind = self.community_chat_kind(chat.chat_id);
        let section = chat_section(
            &chat,
            self.community_chat_joined(chat.chat_id),
            kind == CommunityChatKind::Bot,
        );
        if section != ChatSection::Requestable
            || (kind == CommunityChatKind::Bot && !chat.is_hidden)
        {
            self.dismiss_profile_modal();
            self.select_listed_chat(qiro::ids::ChatId(chat.chat_id), window, cx);
            return;
        }
        let owner = self
            .session()
            .is_some_and(|s| s.chat_is_owner(qiro::ids::ChatId(chat.chat_id)));
        if kind == CommunityChatKind::Bot || (chat.is_hidden && !owner) {
            self.set_note(StatusNote::info(by_kind(
                kind,
                keys::COMMUNITY_HIDDEN_NOT_ACCESSIBLE,
                keys::COMMUNITY_HIDDEN_NOT_ACCESSIBLE_CHANNEL,
                keys::COMMUNITY_HIDDEN_NOT_ACCESSIBLE_BOT,
            )));
            cx.notify();
            return;
        }
        self.show_community_box(
            CommunityBox::ConfirmJoin {
                chat_id: chat.chat_id,
            },
            cx,
        );
    }

    pub(super) fn confirm_join_community_chat(&mut self, cx: &mut Context<Self>) {
        let Some(CommunityBox::ConfirmJoin { chat_id, .. }) = self.admin.community.flow.open.take()
        else {
            return;
        };
        if let Some(live) = self.live.as_mut()
            && let Err(err) = live.driver.join_channel(qiro::ids::ChatId(chat_id))
        {
            self.set_note(StatusNote::error(user_error(&err)));
        }
        cx.notify();
    }

    fn community_section_row(
        &self,
        community_id: i64,
        chat: ParsedCommunityChat,
        can_edit: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let chat_id = chat.chat_id;
        let title = self.community_chat_title(chat_id);
        let kind = self.community_chat_kind(chat_id);
        let status = if chat.is_hidden {
            Some(tr(keys::COMMUNITY_HIDDEN_STATUS).to_string())
        } else {
            self.session()
                .and_then(|s| s.chats.get(&chat_id).and_then(|c| s.group_member_counts(c)))
                .map(|(members, _)| members)
                .filter(|count| *count > 0)
                .map(|count| member_status(kind, count))
        };
        div()
            .id(("community-info-chat", chat_id as u64))
            .flex()
            .items_center()
            .gap(px(16.))
            .w_full()
            .px_2()
            .py_1()
            .rounded(px(16.))
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(title.clone())
            .hover(|row| row.bg(cx.theme().list_hover))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_community_member_chat(chat.clone(), window, cx);
            }))
            .child(self.community_chat_avatar(chat_id, &title, 42.))
            .child(crate::ui::chrome::person_row::person_lines(
                title,
                status.unwrap_or_default(),
                false,
                cx,
            ))
            .when(can_edit, |row| {
                row.child(self.remove_from_community_button(community_id, chat_id, kind, cx))
            })
            .into_any_element()
    }

    /// A joined or viewable chat of the box: its chat-list row, whose clicks
    /// are the box's own (it closes and opens the chat).
    fn community_chat_row(
        &self,
        community_id: i64,
        chat: ParsedCommunityChat,
        can_edit: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let chat_id = chat.chat_id;
        let id = qiro::ids::ChatId(chat_id);
        let Some(session) = self.session().filter(|s| s.chats.contains_key(&chat_id)) else {
            return div()
                .px(px(SIDE - 8.))
                .child(self.community_section_row(community_id, chat, can_edit, cx))
                .into_any_element();
        };
        let m = self.row_density();
        let height = crate::ui::chat_row::chat_row_height(
            false,
            session.chat_row_lines(id, self.appearance.preview_lines),
            m,
        );
        let inset = m.row_inset;
        let title = self.community_chat_title(chat_id);
        let kind = self.community_chat_kind(chat_id);
        div()
            .id(("community-info-row", chat_id as u64))
            .flex()
            .items_center()
            .pl(px(SIDE - inset))
            .pr(px(if can_edit {
                SIDE
            } else {
                (SIDE - 4. - inset).max(0.)
            }))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .child(self.chat_row_element(id, false, height, RowPlace::CommunityBox, cx))
                    .child(
                        // click-through-ok: the row's own click target, not a dismiss layer
                        div()
                            .id(("community-info-chat", chat_id as u64))
                            .absolute()
                            .inset_0()
                            .role(Role::Button)
                            .aria_label(title)
                            // The row under it keeps only its hover.
                            .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
                            .on_mouse_up(MouseButton::Middle, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.open_community_member_chat(chat.clone(), window, cx);
                            })),
                    ),
            )
            .when(can_edit, |row| {
                row.child(self.remove_from_community_button(community_id, chat_id, kind, cx))
            })
            .into_any_element()
    }

    fn remove_from_community_button(
        &self,
        community_id: i64,
        chat_id: i64,
        kind: CommunityChatKind,
        cx: &mut Context<Self>,
    ) -> Button {
        Button::new(("community-info-chat-remove", chat_id as u64))
            .icon(IconName::CircleMinus)
            .ghost()
            .small()
            .rounded_full()
            .tooltip(by_kind(
                kind,
                keys::COMMUNITY_CHAT_REMOVE_GROUP,
                keys::COMMUNITY_CHAT_REMOVE_CHANNEL,
                keys::COMMUNITY_CHAT_REMOVE_BOT,
            ))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.ask_remove_from_community(community_id, chat_id, cx);
            }))
    }

    /// The box's Search: the chat list turns to the community and the search
    /// opens over it, kept to its chats.
    pub(in crate::ui) fn search_in_community(
        &mut self,
        community_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dismiss_profile_modal();
        if self.session().is_some_and(|s| s.search.search.is_open()) {
            self.close_search_ui(window, cx);
        }
        self.enter_community_chat_list_mode(community_id, cx);
        self.open_search_ui(window, cx);
    }

    /// The box under its cover: "Show as One Chat", the requests, the chats.
    pub(in crate::ui) fn community_info_sections(
        &self,
        community_id: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(session) = self.session() else {
            return div().into_any_element();
        };
        let Some(community) = session.groups.communities.get(&community_id) else {
            return div().into_any_element();
        };
        let can_edit = community.can_edit_chat_list;
        let collapsed = session.community_chats_collapsed(community_id);
        let toggling = session.community_collapse_in_flight(community_id);
        let infos = &session.groups.community_full_infos;
        let info = infos.get(&community_id);
        let failed = infos
            .fetch(community_id)
            .is_some_and(|fetch| fetch.error().is_some());
        let requests = info.map_or(0, |info| info.add_chat_request_count);
        let muted = cx.theme().muted_foreground;
        let mut body = div()
            .flex()
            .flex_col()
            .w_full()
            .child(switch_line(
                tr(keys::COMMUNITY_SHOW_AS_ONE),
                Switch::new(("community-show-as-one", community_id as u64))
                    .checked(collapsed)
                    .disabled(toggling)
                    .accessibility_label(tr(keys::COMMUNITY_SHOW_AS_ONE))
                    .on_click(cx.listener(move |this, &on, _, cx| {
                        this.set_community_collapsed(community_id, on, cx);
                    })),
            ))
            .child(note(tr(keys::COMMUNITY_SHOW_AS_ONE_ABOUT), cx));
        if can_edit && requests > 0 {
            body = body.child(
                div().pt_2().px(px(ACTION_SIDE)).child(
                    action_row(
                        "community-info-requests",
                        Some(IconName::UserPlus),
                        tr(keys::COMMUNITY_REQUESTS_TITLE),
                        false,
                        cx,
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .child(requests.to_string()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_community_requests(community_id, cx);
                    })),
                ),
            );
        }
        let Some(info) = info else {
            return body
                .when(!failed, |body| {
                    body.child(
                        div()
                            .pt_3()
                            .px(px(SIDE))
                            .children(crate::ui::chrome::person_row::waiting_people(3)),
                    )
                })
                .into_any_element();
        };
        for (section, title) in [
            (ChatSection::Joined, keys::COMMUNITY_CHATS_JOINED),
            (ChatSection::Viewable, keys::COMMUNITY_CHATS_VIEWABLE),
            (ChatSection::Requestable, keys::COMMUNITY_CHATS_REQUESTABLE),
        ] {
            let chats: Vec<ParsedCommunityChat> = info
                .chats
                .iter()
                .filter(|chat| {
                    let bot = self.community_chat_kind(chat.chat_id) == CommunityChatKind::Bot;
                    chat_section(chat, self.community_chat_joined(chat.chat_id), bot) == section
                })
                .cloned()
                .collect();
            if chats.is_empty() {
                continue;
            }
            body = body.child(div().px(px(SIDE - 16.)).pt_4().pb_1().child(
                crate::ui::settings_window::rows::section_heading(tr(title), cx),
            ));
            for chat in chats {
                body = body.child(if section == ChatSection::Requestable {
                    div()
                        .px(px(SIDE - 8.))
                        .child(self.community_section_row(community_id, chat, can_edit, cx))
                        .into_any_element()
                } else {
                    self.community_chat_row(community_id, chat, can_edit, cx)
                });
            }
        }
        body.into_any_element()
    }

    /// What an admin manages, at the box's end: a chat to add, the members'
    /// permission (not optimistic, the switch follows `updateCommunity`),
    /// the name, and deleting it (its owner).
    pub(in crate::ui) fn community_manage_rows(
        &self,
        community_id: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(session) = self.session() else {
            return div().into_any_element();
        };
        let Some(community) = session.groups.communities.get(&community_id) else {
            return div().into_any_element();
        };
        let info = session
            .groups
            .community_full_infos
            .get(&community_id)
            .filter(|_| community.is_owner || community.can_edit_chat_list);
        let actions = || div().px(px(ACTION_SIDE));
        div()
            .flex()
            .flex_col()
            .w_full()
            .when(community.can_edit_chat_list, |body| {
                body.child(
                    div().px(px(SIDE)).pb_2().child(
                        Button::new(("community-info-add-chat", community_id as u64))
                            .label(tr(keys::COMMUNITY_ADD_CHAT))
                            .icon(IconName::Plus)
                            .primary()
                            .rounded_full()
                            .w_full()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_choose_community_chat(community_id, window, cx);
                            })),
                    ),
                )
            })
            .when(community.can_ban_members, |body| {
                body.child(switch_line(
                    tr(keys::Q_OPS_MEMBERS_CAN_EDIT_THE_CHAT),
                    Switch::new(format!("community-members-edit-chats-{community_id}"))
                        .checked(community.members_can_edit_chat_list)
                        .accessibility_label(tr(keys::Q_OPS_MEMBERS_CAN_EDIT_THE_CHAT))
                        .on_click(cx.listener(move |this, &on, _, cx| {
                            this.set_community_members_can_edit_chat_list(community_id, on, cx);
                        })),
                ))
                .child(note(tr(keys::Q_OPS_LET_MEMBERS_ADD_AND_REMOVE), cx))
            })
            .when_some(info, |body, info| {
                let stats = tr_with(
                    keys::Q_OPS_ADMINS_BANNED_PENDING_REQUESTS,
                    &[
                        ("administrator_count", &info.administrator_count.to_string()),
                        ("banned_count", &info.banned_count.to_string()),
                        (
                            "add_chat_request_count",
                            &info.add_chat_request_count.to_string(),
                        ),
                    ],
                );
                body.child(div().pt_2().child(note(&stats, cx)))
            })
            .when(community.can_change_info, |body| {
                body.child(
                    actions().pt_2().child(
                        action_row(
                            format!("g10-info-edit-name-{community_id}"),
                            Some(IconName::Pencil),
                            tr(keys::STORIES_ALBUM_EDIT),
                            false,
                            cx,
                        )
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.open_community_name_dialog(community_id, window, cx);
                            },
                        )),
                    ),
                )
            })
            .when(community.is_owner, |body| {
                body.child(
                    actions().child(
                        action_row(
                            format!("community-delete-{community_id}"),
                            Some(IconName::Trash),
                            tr(keys::COMMUNITY_DELETE),
                            true,
                            cx,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_group_confirm(
                                GroupConfirmAction::DeleteCommunity { community_id },
                                cx,
                            );
                        })),
                    ),
                )
            })
            .into_any_element()
    }
}

/// The box's text and photos start here (Qiro `infoProfileCover` side).
const SIDE: f32 = 22.;
/// Side of the action rows, whose own padding brings the icon to [`SIDE`].
const ACTION_SIDE: f32 = 12.;

/// A label with its switch at the right.
fn switch_line(label: &'static str, switch: Switch) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .pl(px(SIDE))
        .pr(px(SIDE - 4.))
        .py_1()
        .child(div().flex_1().min_w_0().text_size(px(15.)).child(label))
        .child(div().flex_none().child(switch))
        .switch_row()
}

/// The muted note under a line.
fn note(text: &str, cx: &App) -> Div {
    div()
        .px(px(SIDE))
        .text_size(px(13.))
        .text_color(cx.theme().muted_foreground)
        .child(text.to_string())
}
