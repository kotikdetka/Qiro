//! Methods moved out of `groups.rs` to keep files under 1000 lines.

use super::*;
use crate::ui::status_note::StatusNote;
use qiro::lang::{keys, tr, tr_with};

/// The width of each side of the channel bar around its action.
const CHANNEL_BAR_SIDE: f32 = 96.;

/// Qiro's confirm box (measured on its "Delete chat" box): 320 wide,
/// a 48 avatar 12 before a 16 semibold title, 14 text.
const CONFIRM_WIDTH: f32 = 320.;
const CONFIRM_AVATAR: f32 = 48.;

/// The checkbox a confirm box offers (tdesktop `DeleteMessagesBox`).
pub(super) enum ConfirmExtra {
    /// "Also delete for {user}": the private chat's history goes for both.
    AlsoFor(String),
    /// "Stop and block bot".
    StopBot,
}

impl QiroApp {
    /// The checkbox `action`'s box shows, if any.
    pub(in crate::ui) fn confirm_extra(&self, action: &GroupConfirmAction) -> Option<ConfirmExtra> {
        let GroupConfirmAction::RemoveFromList { chat_id } = *action else {
            return None;
        };
        let session = self.session()?;
        if session.is_saved_messages(chat_id) {
            return None;
        }
        if session.bot_user_id_for_chat(chat_id).is_some() {
            return Some(ConfirmExtra::StopBot);
        }
        let chat = session.chats.get(&chat_id.0)?;
        let ChatKind::Private { user_id } = chat.kind else {
            return None;
        };
        chat.can_be_deleted_for_all_users.then(|| {
            ConfirmExtra::AlsoFor(
                session
                    .user(user_id.0)
                    .map_or_else(|| chat.title.clone(), |u| u.first_name.clone()),
            )
        })
    }

    /// The chat's avatar for the box's header (tdesktop puts the peer's
    /// userpic beside the title of a delete or leave box).
    fn confirm_avatar(&self, chat_id: ChatId) -> Option<AnyElement> {
        let session = self.session()?;
        if session.is_saved_messages(chat_id) {
            return Some(crate::ui::chat_row::saved_messages_avatar(CONFIRM_AVATAR));
        }
        let chat = session.chats.get(&chat_id.0)?;
        let roots = self.media_display_roots();
        let photo = session
            .chat_photo_path(chat_id)
            .and_then(|path| qiro::local_path::sandboxed_display_path(path, &roots));
        Some(
            crate::ui::chat_row::chat_avatar(&chat.title, photo.as_deref(), CONFIRM_AVATAR)
                .into_any_element(),
        )
    }

    /// kit Phase 2 (redo): group confirm hosted in a kit `Dialog` via
    /// `window.open_dialog`. Esc / backdrop / ✕ clear state via `on_close`.
    pub(in crate::ui) fn build_group_confirm_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::GroupConfirm, |this, _, cx| {
                this.close_group_confirm(cx);
            });
        app.update(cx, |this, cx| {
            let dialog = dialog.overlay(true);
            let Some(dialog_state) = this.admin.group_confirm_dialog.as_ref() else {
                return dialog
                    .title(crate::ui::shell::dialog_title(tr(
                        keys::SETTINGS_CLOUD_LOGIN_EMAIL_CONFIRM,
                    )))
                    .on_close(on_close);
            };
            let (title, message, confirm_label): (String, String, String) =
                match dialog_state.action {
                    GroupConfirmAction::DeleteChat { chat_id } => {
                        let is_channel = this
                            .session()
                            .and_then(|session| session.chats.get(&chat_id.0))
                            .is_some_and(|chat| chat.is_channel());
                        (
                            if is_channel {
                                tr(keys::PROFILE_DELETE_CHANNEL)
                            } else {
                                tr(keys::PROFILE_DELETE_GROUP)
                            }
                            .to_string(),
                            if is_channel {
                                tr(keys::SURE_DELETE_CHANNEL)
                            } else {
                                tr(keys::SURE_DELETE_GROUP)
                            }
                            .to_string(),
                            tr(keys::BOX_DELETE).to_string(),
                        )
                    }
                    GroupConfirmAction::RemoveFromList { chat_id } => {
                        let group = this
                            .session()
                            .and_then(|session| session.chats.get(&chat_id.0))
                            .filter(|chat| {
                                matches!(
                                    chat.kind,
                                    qiro::telegram::envelope::ChatKind::BasicGroup { .. }
                                )
                            })
                            .map(|chat| chat.title.clone());
                        let session = this.session();
                        let saved = session.is_some_and(|s| s.is_saved_messages(chat_id));
                        let contact = session
                            .and_then(|s| s.chats.get(&chat_id.0))
                            .filter(|chat| {
                                matches!(
                                    chat.kind,
                                    ChatKind::Private { .. } | ChatKind::Secret { .. }
                                )
                            })
                            .map(|chat| chat.title.clone());
                        match group {
                            Some(group) => (
                                tr(keys::PROFILE_CLEAR_AND_EXIT).to_string(),
                                tr_with(keys::SURE_DELETE_AND_EXIT, &[("group", group.as_str())]),
                                tr(keys::GROUP_INVITE_CONTEXT_DELETE).to_string(),
                            ),
                            // Qiro words a private chat's box as
                            // tdesktop does: whose history, and that it
                            // cannot be undone.
                            None if saved => (
                                tr(keys::Q_PEOPLE_DELETE_CHAT).to_string(),
                                tr(keys::SURE_DELETE_SAVED_MESSAGES).to_string(),
                                tr(keys::GROUP_INVITE_CONTEXT_DELETE).to_string(),
                            ),
                            None if contact.is_some() => (
                                tr(keys::Q_PEOPLE_DELETE_CHAT).to_string(),
                                tr_with(
                                    keys::SURE_DELETE_HISTORY,
                                    &[("contact", contact.as_deref().unwrap_or_default())],
                                ),
                                tr(keys::GROUP_INVITE_CONTEXT_DELETE).to_string(),
                            ),
                            None => (
                                tr(keys::Q_PEOPLE_DELETE_CHAT).to_string(),
                                tr(keys::Q_PEOPLE_DELETE_THIS_CHAT_AND_ITS).to_string(),
                                tr(keys::GROUP_INVITE_CONTEXT_DELETE).to_string(),
                            ),
                        }
                    }
                    GroupConfirmAction::BlockUser { block, .. } => {
                        if block {
                            (
                                tr(keys::PROFILE_BLOCK_USER).to_string(),
                                tr(keys::Q_PEOPLE_BLOCK_THIS_USER_THEY_WONT).to_string(),
                                tr(keys::BLOCKED_LIST_CONFIRM_OK).to_string(),
                            )
                        } else {
                            (
                                tr(keys::PROFILE_UNBLOCK_USER).to_string(),
                                tr(keys::Q_PEOPLE_UNBLOCK_THIS_USER).to_string(),
                                tr(keys::Q_PEOPLE_UNBLOCK).to_string(),
                            )
                        }
                    }
                    GroupConfirmAction::RemoveSelectedChats { .. } => (
                        tr(keys::Q_PEOPLE_DELETE_CHATS).to_string(),
                        tr(keys::Q_PEOPLE_DELETE_THE_SELECTED_CHATS_AND).to_string(),
                        tr(keys::GROUP_INVITE_CONTEXT_DELETE).to_string(),
                    ),
                    // Qiro: the chat's name heads the box, with
                    // tdesktop's question for a channel or a group.
                    GroupConfirmAction::LeaveChat { chat_id } => {
                        let chat = this.session().and_then(|s| s.chats.get(&chat_id.0));
                        match chat {
                            Some(chat) => (
                                chat.title.clone(),
                                if chat.is_channel() {
                                    tr(keys::SURE_LEAVE_CHANNEL)
                                } else {
                                    tr(keys::SURE_LEAVE_GROUP)
                                }
                                .to_string(),
                                tr(keys::BOX_LEAVE).to_string(),
                            ),
                            None => (
                                tr(keys::Q_PEOPLE_LEAVE_CHAT).to_string(),
                                tr(keys::Q_PEOPLE_LEAVE_THIS_CHAT_YOU_CAN).to_string(),
                                tr(keys::Q_PEOPLE_LEAVE).to_string(),
                            ),
                        }
                    }
                    GroupConfirmAction::BroadcastIntro { .. } => (
                        tr(keys::Q_PEOPLE_BROADCAST_GROUPS).to_string(),
                        qiro::admin_extras::broadcast_features_text(),
                        tr(keys::Q_PEOPLE_CONVERT).to_string(),
                    ),
                    GroupConfirmAction::BroadcastUpgrade { .. } => (
                        tr(keys::Q_PEOPLE_ARE_YOU_SURE).to_string(),
                        qiro::admin_extras::BROADCAST_WARNING.to_string(),
                        tr(keys::Q_PEOPLE_CONVERT).to_string(),
                    ),
                    GroupConfirmAction::RestartBot { .. } => (
                        tr(keys::Q_PEOPLE_RESTART_BOT).to_string(),
                        tr(keys::Q_PEOPLE_CLEAR_THIS_BOTS_CHAT_HISTORY).to_string(),
                        tr(keys::Q_PEOPLE_RESTART).to_string(),
                    ),
                    GroupConfirmAction::BlockContact { user_id, block } => {
                        let name = this.contact_display_name(user_id);
                        if block {
                            (
                                tr(keys::PROFILE_BLOCK_USER).to_string(),
                                tr_with(
                                    keys::Q_PEOPLE_ARE_YOU_SURE_YOU_WANT_2,
                                    &[("name", &name.to_string())],
                                ),
                                tr(keys::BLOCKED_LIST_CONFIRM_OK).to_string(),
                            )
                        } else {
                            (
                                tr(keys::PROFILE_UNBLOCK_USER).to_string(),
                                tr_with(keys::Q_PEOPLE_UNBLOCK_2, &[("name", &name.to_string())]),
                                tr(keys::Q_PEOPLE_UNBLOCK).to_string(),
                            )
                        }
                    }
                    GroupConfirmAction::DeleteContact { user_id } => {
                        let name = this.contact_display_name(user_id);
                        (
                            tr(keys::INFO_DELETE_CONTACT).to_string(),
                            tr_with(
                                keys::Q_PEOPLE_DELETE_FROM_CONTACTS,
                                &[("name", &name.to_string())],
                            ),
                            tr(keys::GROUP_INVITE_CONTEXT_DELETE).to_string(),
                        )
                    }
                    GroupConfirmAction::DeleteSyncedContacts => (
                        tr(keys::Q_PEOPLE_DELETE_SYNCED_CONTACTS).to_string(),
                        tr(keys::Q_PEOPLE_THIS_WILL_REMOVE_YOUR_CONTACTS).to_string(),
                        tr(keys::GROUP_INVITE_CONTEXT_DELETE).to_string(),
                    ),
                    GroupConfirmAction::DeleteForumTopic {
                        chat_id,
                        forum_topic_id,
                    } => {
                        let name = this
                            .session()
                            .and_then(|s| {
                                s.threads.forum_topics.get(&chat_id.0).and_then(|topics| {
                                    topics
                                        .iter()
                                        .find(|t| t.forum_topic_id == forum_topic_id)
                                        .map(|t| t.name.clone())
                                })
                            })
                            .unwrap_or_else(|| tr(keys::Q_PEOPLE_THIS_TOPIC).to_string());
                        (
                            tr(keys::Q_PEOPLE_DELETE_TOPIC).to_string(),
                            tr_with(
                                keys::Q_PEOPLE_DELETE_AND_ALL_ITS_MESSAGES,
                                &[("name", &name.to_string())],
                            ),
                            tr(keys::GROUP_INVITE_CONTEXT_DELETE).to_string(),
                        )
                    }
                    GroupConfirmAction::DeleteSavedSublist { topic_id } => {
                        let name = this
                            .session()
                            .and_then(|s| {
                                s.threads
                                    .saved
                                    .topics
                                    .get(&topic_id)
                                    .map(|topic| s.saved_topic_title(topic))
                            })
                            .unwrap_or_else(|| tr(keys::Q_PEOPLE_THIS_CHAT).to_string());
                        (
                            tr(keys::Q_PEOPLE_DELETE_CHAT).to_string(),
                            tr_with(
                                keys::Q_LEFTOVERS_DELETE_SAVED_FROM_SURE,
                                &[("name", &name.to_string())],
                            ),
                            tr(keys::GROUP_INVITE_CONTEXT_DELETE).to_string(),
                        )
                    }
                    GroupConfirmAction::RemoveSavedGif { .. } => (
                        tr(keys::Q_PEOPLE_REMOVE_SAVED_GIF).to_string(),
                        tr(keys::Q_PEOPLE_REMOVE_THIS_GIF_FROM_YOUR).to_string(),
                        tr(keys::BOX_REMOVE).to_string(),
                    ),
                    GroupConfirmAction::RemoveEmojiSet { .. } => (
                        tr(keys::Q_PEOPLE_REMOVE_EMOJI_PACK).to_string(),
                        tr(keys::Q_PEOPLE_REMOVE_THIS_EMOJI_PACK_YOU).to_string(),
                        tr(keys::BOX_REMOVE).to_string(),
                    ),
                    GroupConfirmAction::RemoveMember { chat_id, user_id } => {
                        let name = this.contact_display_name(user_id);
                        let key = if this.group_flavor(chat_id)
                            == Some(qiro::moderation::GroupFlavor::Channel)
                        {
                            keys::Q_PEOPLE_REMOVE_FROM_THE_CHANNEL
                        } else {
                            keys::Q_PEOPLE_REMOVE_FROM_THE_GROUP
                        };
                        (
                            tr(keys::Q_PEOPLE_REMOVE_MEMBER).to_string(),
                            tr_with(key, &[("name", &name.to_string())]),
                            tr(keys::BOX_REMOVE).to_string(),
                        )
                    }
                    GroupConfirmAction::ClearPaymentInfo => (
                        tr(keys::Q_PEOPLE_CLEAR_SAVED_PAYMENT_INFO).to_string(),
                        tr(keys::Q_PEOPLE_DELETE_THE_SHIPPING_INFO_AND).to_string(),
                        tr(keys::Q_PEOPLE_CLEAR).to_string(),
                    ),
                    GroupConfirmAction::DeleteCommunity { community_id } => {
                        let name = this
                            .session()
                            .and_then(|s| s.groups.communities.get(&community_id))
                            .map(|c| c.name.clone())
                            .unwrap_or_else(|| tr(keys::Q_PEOPLE_THIS_COMMUNITY).to_string());
                        (
                            tr(keys::Q_PEOPLE_DELETE_COMMUNITY).to_string(),
                            tr_with(
                                keys::Q_LEFTOVERS_DELETE_COMMUNITY_SURE,
                                &[("name", &name.to_string())],
                            ),
                            tr(keys::GROUP_INVITE_CONTEXT_DELETE).to_string(),
                        )
                    }
                };
            let destructive = matches!(
                dialog_state.action,
                GroupConfirmAction::DeleteContact { .. }
                    | GroupConfirmAction::BlockUser { block: true, .. }
                    | GroupConfirmAction::BlockContact { block: true, .. }
                    | GroupConfirmAction::DeleteSyncedContacts
                    | GroupConfirmAction::ClearPaymentInfo
                    | GroupConfirmAction::RemoveSavedGif { .. }
                    | GroupConfirmAction::DeleteForumTopic { .. }
                    | GroupConfirmAction::DeleteSavedSublist { .. }
                    | GroupConfirmAction::RemoveEmojiSet { .. }
                    | GroupConfirmAction::DeleteCommunity { .. }
                    | GroupConfirmAction::RemoveMember { .. }
                    | GroupConfirmAction::RemoveFromList { .. }
                    | GroupConfirmAction::DeleteChat { .. }
                    | GroupConfirmAction::LeaveChat { .. }
            );
            // Qiro: a box about one chat shows its avatar by the title.
            let avatar = match dialog_state.action {
                GroupConfirmAction::RemoveFromList { chat_id }
                | GroupConfirmAction::DeleteChat { chat_id }
                | GroupConfirmAction::LeaveChat { chat_id } => this.confirm_avatar(chat_id),
                _ => None,
            };
            let ticked = dialog_state.ticked;
            let extra = this
                .confirm_extra(&dialog_state.action)
                .map(|extra| match extra {
                    ConfirmExtra::AlsoFor(name) => {
                        tr_with(keys::DELETE_FOR_OTHER_CHECK, &[("user", name.as_str())])
                    }
                    ConfirmExtra::StopBot => tr(keys::PROFILE_BLOCK_BOT).to_string(),
                });
            let heading = crate::ui::shell::dialog_heading(title.clone())
                .text_size(px(16.))
                .font_semibold()
                .line_height(px(22.));
            let header = div()
                .flex()
                .items_center()
                .gap(px(12.))
                .children(avatar)
                .child(heading);
            let body = div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .text_size(px(14.))
                .line_height(px(22.))
                .child(header)
                .child(div().whitespace_normal().child(message))
                .when_some(extra, |body, label| {
                    body.child(
                        gpui_kit::component::checkbox::Checkbox::new("g1-confirm-extra")
                            .label(label)
                            .checked(ticked)
                            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                if let Some(box_state) = this.admin.group_confirm_dialog.as_mut() {
                                    box_state.ticked = *checked;
                                }
                                cx.notify();
                            })),
                    )
                })
                .into_any_element();
            // Qiro box buttons (layers.style `defaultBoxButton`,
            // `attentionBoxButton`): text buttons, 34 high, semibold 14,
            // accent for Cancel and red for a destructive answer.
            let box_button = |id: &'static str, label: String, danger: bool| {
                Button::new(id)
                    .label(label)
                    .ghost()
                    .h(px(34.))
                    .px(px(14.))
                    .rounded_full()
                    .font_semibold()
                    .text_size(px(14.))
                    .text_color(if danger {
                        crate::ui::chat_theme::danger()
                    } else {
                        crate::ui::chat_theme::accent()
                    })
            };
            let footer = div()
                .flex()
                .justify_end()
                .gap_1()
                .child(
                    box_button("g1-confirm-cancel", tr(keys::CANCEL).to_string(), false).on_click(
                        cx.listener(|this, _, window, cx| {
                            this.close_group_confirm(cx);
                            this.close_kit_dialog_if_done(DialogKind::GroupConfirm, window, cx);
                        }),
                    ),
                )
                .child(
                    box_button("g1-confirm-submit", confirm_label, destructive).on_click(
                        cx.listener(|this, _, window, cx| {
                            this.submit_group_confirm(cx);
                            this.close_kit_dialog_if_done(DialogKind::GroupConfirm, window, cx);
                        }),
                    ),
                );
            dialog
                .w(px(CONFIRM_WIDTH))
                .centered()
                .close_button(false)
                .content(crate::ui::shell::one_shot_dialog_content(body))
                .footer(footer)
                .on_close(on_close)
        })
    }

    /// Join/leave footer for an open broadcast channel (Phase 2.3). Admins
    /// with posting rights see the composer; the footer keeps the leave
    /// affordance and notes the posting state. Non-admins keep the 2.2
    /// behavior (composer hidden).
    pub(in crate::ui) fn channel_footer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let session = self.session()?;
        if !session.chats.get(&session.open_chat_id()?.0)?.is_channel() {
            return None;
        }
        self.channel_footer_body(cx)
    }

    /// `channel_footer` past its cheap check. A debug build reserves this
    /// builder's whole frame on entry, so frames that show nothing skip
    /// it (docs/decisions/main-thread-stack.md).
    /// The outer function repeats this body's first check; keep the two in step.
    #[inline(never)]
    fn channel_footer_body(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let session = self.session()?;
        let open = session.open_chat_id()?;
        let chat = session.chats.get(&open.0)?;
        if !chat.is_channel() {
            return None;
        }
        let status = chat.member_status();
        let muted = chat.is_muted();
        let m = self.density();
        let footer = div()
            .px_3()
            .py(px(m.composer_inset_y))
            .map(|this| self.footer_bar_frame(this, cx))
            .flex()
            .items_center()
            .justify_center()
            .gap_3();
        // tdesktop's channel bar: the action fills the bar between the
        // direct messages button on its left edge and Discuss on its right
        // (`HistoryWidget::setupDirectMessageButton`). The two sides are as
        // wide, so the action stays centred.
        let direct = session.chat_direct_messages_chat(open).map(|direct| {
            Button::new("channel-direct-messages")
                .icon(gpui_kit::assets::IconName::MessagesSquare)
                .ghost()
                .tooltip(tr(keys::PROFILE_DIRECT_MESSAGES))
                .accessibility_label(tr(keys::PROFILE_DIRECT_MESSAGES))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.select_listed_chat(direct, window, cx);
                }))
        });
        let bar = |action: AnyElement, right: Option<Button>| {
            let side = || div().w(px(CHANNEL_BAR_SIDE)).h_full().flex().items_center();
            div()
                .h(px(m.channel_bar))
                .map(|this| self.footer_bar_frame(this, cx))
                .flex()
                .items_center()
                .child(side().pl_2().children(direct))
                .child(
                    div()
                        .flex_1()
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(action),
                )
                .child(side().justify_end().pr_2().children(right))
        };
        match status {
            None => Some(
                footer
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(tr(keys::Q_PEOPLE_CHECKING_CHANNEL_MEMBERSHIP)),
                    )
                    .into_any_element(),
            ),
            // Not subscribed: one clear action.
            Some(ChannelMemberStatus::Left) => Some(
                bar(
                    self.footer_action(
                        Button::new("channel-join").label(tr(keys::PROFILE_JOIN_CHANNEL)),
                        cx,
                    )
                    .rounded(crate::ui::chrome::bars::action_rounding(
                        self.chrome_metrics(),
                    ))
                    .w_full()
                    .max_w(px(360.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.join_channel(open, cx);
                    }))
                    .into_any_element(),
                    None,
                )
                .into_any_element(),
            ),
            // Subscribers can't post: the bar mutes / unmutes the channel.
            // Leaving lives in the info panel (with confirmation).
            Some(ChannelMemberStatus::Member) => {
                let discuss = session.discussion_chat_id(open).map(|discussion| {
                    Button::new("channel-discuss")
                        .label(tr(keys::Q_PEOPLE_DISCUSS))
                        .ghost()
                        .tooltip(tr(keys::Q_PEOPLE_OPEN_THE_DISCUSSION_GROUP))
                        .accessibility_label(tr(keys::Q_PEOPLE_DISCUSS))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.select_listed_chat(ChatId(discussion), window, cx);
                        }))
                });
                let mute = Button::new("channel-mute-toggle")
                    .label(qiro::chat_bottom_bar::BottomBar::MuteUnmute { muted }.label())
                    .ghost()
                    .when(self.look() == qiro::layout_style::Look::Lines, |b| {
                        b.text_color(cx.theme().primary)
                    })
                    .size_full()
                    // The hover fill follows the bar's round ends, not a square.
                    .rounded(crate::ui::chrome::bars::action_rounding(
                        self.chrome_metrics(),
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.apply_chat_mute(
                            open,
                            if muted {
                                0
                            } else {
                                qiro::telegram::envelope::MUTE_FOREVER
                            },
                            cx,
                        );
                    }));
                Some(bar(mute.into_any_element(), discuss).into_any_element())
            }
            Some(ChannelMemberStatus::Administrator) => {
                let can_post = chat.channel_admin_can_post();
                let note = if can_post {
                    tr_with(
                        keys::Q_PEOPLE_POSTING_AS,
                        &[("title", &chat.title.to_string())],
                    )
                } else {
                    tr(keys::Q_PEOPLE_YOU_ARE_AN_ADMIN_BUT).to_string()
                };
                Some(
                    footer
                        .child(
                            Button::new("channel-leave")
                                .label(tr(keys::PROFILE_LEAVE_CHANNEL))
                                .ghost()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.leave_channel(open, cx);
                                })),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(note),
                        )
                        .into_any_element(),
                )
            }
            Some(ChannelMemberStatus::Creator) => Some(
                footer
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(tr_with(
                                keys::Q_PEOPLE_POSTING_AS,
                                &[("title", &chat.title.to_string())],
                            )),
                    )
                    .into_any_element(),
            ),
            Some(ChannelMemberStatus::Banned) => Some(
                footer
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(tr(keys::Q_PEOPLE_YOU_ARE_BANNED_FROM_THIS)),
                    )
                    .into_any_element(),
            ),
            Some(ChannelMemberStatus::Restricted) | Some(ChannelMemberStatus::Unknown) => Some(
                footer
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(tr(keys::Q_PEOPLE_CHANNEL_MEMBERSHIP_IS_UNKNOWN)),
                    )
                    .into_any_element(),
            ),
        }
    }

    /// `joinChat` for the open public channel. Demo sessions flip the status
    /// locally (no live driver). Returns whether the join was sent (or done
    /// in a demo session), so a caller words its own note only then.
    pub(in crate::ui) fn join_channel(&mut self, chat_id: ChatId, cx: &mut Context<Self>) -> bool {
        let mut sent = false;
        if let Some(live) = self.live.as_mut() {
            let result = live.driver.join_channel(chat_id);
            sent = result.is_ok();
            self.screen.connection.set_note_for(
                &self.screen.windows,
                match result {
                    Ok(()) => StatusNote::silent(tr(keys::Q_PEOPLE_JOINING_CHANNEL)),
                    Err(_) => StatusNote::error(tr(keys::Q_PEOPLE_COULD_NOT_JOIN_CHANNEL)),
                },
            );
        } else if let Some(session) = self.demo_session.as_mut() {
            if let Some(chat) = session.chats.get_mut(&chat_id.0) {
                chat.set_member_status(ChannelMemberStatus::Member, None);
            }
            self.set_note(StatusNote::silent(tr(keys::Q_PEOPLE_JOINED_CHANNEL_DEMO)));
            sent = true;
        }
        cx.notify();
        sent
    }

    /// `leaveChat` for the open channel. Demo sessions flip the status locally.
    pub(in crate::ui) fn leave_channel(&mut self, chat_id: ChatId, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            self.screen.connection.set_note_for(
                &self.screen.windows,
                match live.driver.leave_channel(chat_id) {
                    Ok(_) => StatusNote::silent(self.leaving_line(chat_id)),
                    Err(_) => StatusNote::error(tr(keys::Q_PEOPLE_COULD_NOT_LEAVE_CHANNEL)),
                },
            );
        } else if let Some(session) = self.demo_session.as_mut() {
            if let Some(chat) = session.chats.get_mut(&chat_id.0) {
                chat.set_member_status(ChannelMemberStatus::Left, None);
            }
            self.set_note(StatusNote::silent(tr(keys::Q_PEOPLE_LEFT_CHANNEL_DEMO)));
        }
        cx.notify();
    }
}
