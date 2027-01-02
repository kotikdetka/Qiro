//! The Edit box's manage rows in tdesktop's order
//! (`Controller::fillManageSection`): type, discussion, direct messages,
//! history, topics, color, auto-translate, signatures, then the rows with
//! counts (reactions, permissions, invite links, administrators, members,
//! join requests, removed users, recent actions), affiliate programs,
//! Qiro's own rows, stickers and Delete.
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::dialogs::{GroupSettingsAction, GroupSettingsView, MemberTab};
use crate::ui::edit_peer_parts::{EditItem, edit_cards, edit_row, edit_toggle, edit_value};
use gpui_kit::assets::IconName as I;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::group_manage::{ReactionsValue, positive_count};
use qiro::group_type::type_row_value;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, tr_with};
use qiro::state::{DiscussionControl, FORUM_MIN_MEMBERS, ManageRows, TopicsLock};
use qiro::telegram::envelope::ChatKind;

impl QiroApp {
    /// The Edit box's manage rows under the name and description: each
    /// row the viewer's rights allow, then Delete.
    pub(super) fn group_edit_box_manage_rows(
        &self,
        chat_id: ChatId,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let session = self.session();
        let kind = session
            .and_then(|s| s.chats.get(&chat_id.0))
            .map(|chat| &chat.kind);
        let is_channel = kind.is_some_and(|kind| kind.is_channel());
        let is_basic_group = matches!(kind, Some(ChatKind::BasicGroup { .. }));
        let is_owner = session.is_some_and(|s| s.chat_is_owner(chat_id));
        let controls = session
            .map(|s| s.group_admin_controls(chat_id))
            .unwrap_or_default();
        let rows = session.map(|s| s.manage_rows(chat_id)).unwrap_or_default();
        let mut items = Vec::new();
        if is_owner {
            items.extend(self.group_type_row(chat_id, is_channel, cx));
        }
        if let Some(discussion) = controls.discussion {
            items.push(self.discussion_row(chat_id, discussion, cx));
        }
        items.extend(self.direct_messages_settings_row(chat_id, cx));
        items.extend(self.group_history_row(chat_id, cx));
        if let Some(topics) = controls.topics {
            let note = match topics.locked {
                Some(TopicsLock::TooFewMembers) => Some(tr_with(
                    keys::Q_PEOPLE_ONLY_GROUPS_WITH_MORE_THAN,
                    &[("forum_min_members", &FORUM_MIN_MEMBERS.to_string())],
                )),
                Some(TopicsLock::LinkedDiscussion) => {
                    Some(tr(keys::FORUM_TOPICS_NO_DISCUSSION).to_string())
                }
                None if topics.needs_upgrade => {
                    Some(tr(keys::Q_PEOPLE_THE_GROUP_CHAT_WILL_BE).to_string())
                }
                None => None,
            };
            let busy = session.is_some_and(|s| s.group_admin_busy(chat_id));
            items.push(self.settings_toggle(
                chat_id,
                "b7-topics",
                I::MessagesSquare,
                tr(keys::ADMIN_LOG_FILTER_TOPICS),
                topics.enabled,
                !busy && (topics.enabled || topics.locked.is_none()),
                GroupSettingsAction::Topics(!topics.enabled),
                cx,
            ));
            items.extend(note.map(|note| divider_text(note, cx)));
        }
        items.extend(self.chat_appearance_row(chat_id, cx));
        items.extend(self.auto_translate_row(chat_id, &rows, cx));
        items.extend(self.signature_rows(&rows, cx));
        items.push(EditItem::Gap);
        items.extend(self.count_rows(chat_id, is_channel, &rows, cx));
        items.extend(self.channel_affiliate_row(chat_id, cx));
        items.extend(self.qiro_manage_rows(chat_id, is_channel, is_basic_group, cx));
        edit_cards(items, cx)
    }

    /// Reactions through Recent actions: the rows tdesktop draws with
    /// `AddButtonWithCount`.
    fn count_rows(
        &self,
        chat_id: ChatId,
        is_channel: bool,
        rows: &ManageRows,
        cx: &mut Context<Self>,
    ) -> Vec<EditItem> {
        let page = |view: GroupSettingsView| {
            move |this: &mut QiroApp, _: &ClickEvent, _: &mut Window, cx: &mut Context<QiroApp>| {
                this.open_group_settings_view(chat_id, view.clone(), cx);
            }
        };
        let mut items = Vec::new();
        if let Some(value) = rows.reactions {
            let value = value.map(|value| match value {
                ReactionsValue::All => tr(keys::MANAGE_PEER_REACTIONS_ON).to_string(),
                ReactionsValue::Off => tr(keys::MANAGE_PEER_REACTIONS_OFF).to_string(),
                ReactionsValue::Count(count) => count.to_string(),
            });
            items.push(value_row(
                "b7-reactions",
                I::Heart,
                tr(keys::MANAGE_PEER_REACTIONS),
                value,
                cx.listener(page(GroupSettingsView::Reactions)),
                cx,
            ));
        }
        items.extend(self.welcome_row(chat_id, cx));
        if let Some((on, all)) = rows.permissions {
            items.push(value_row(
                "g1-open-permissions",
                I::Shield,
                tr(keys::MANAGE_PEER_PERMISSIONS),
                Some(format!("{on}/{all}")),
                cx.listener(move |this, _, _, cx| this.open_permissions_dialog(chat_id, cx)),
                cx,
            ));
        }
        if let Some(count) = rows.invite_links {
            items.push(value_row(
                "g1-invite-links",
                I::Link,
                tr(keys::MANAGE_PEER_INVITE_LINKS),
                positive_count(count),
                cx.listener(page(GroupSettingsView::InviteLinks)),
                cx,
            ));
        }
        if let Some(count) = rows.administrators {
            items.push(value_row(
                "g1-administrators",
                I::ShieldCheck,
                tr(keys::MANAGE_PEER_ADMINISTRATORS),
                positive_count(count),
                cx.listener(page(GroupSettingsView::Administrators)),
                cx,
            ));
        }
        if let Some(count) = rows.members {
            items.push(value_row(
                "g1-open-members",
                I::Users,
                if is_channel {
                    tr(keys::MANAGE_PEER_SUBSCRIBERS)
                } else {
                    tr(keys::MANAGE_PEER_MEMBERS)
                },
                positive_count(count),
                cx.listener(move |this, _, window, cx| {
                    this.open_member_dialog(chat_id, window, cx);
                }),
                cx,
            ));
        }
        if rows.join_requests > 0 {
            items.push(value_row(
                "g1-join-requests",
                I::UserPlus,
                if is_channel {
                    tr(keys::MANAGE_PEER_REQUESTS_CHANNEL)
                } else {
                    tr(keys::MANAGE_PEER_REQUESTS)
                },
                positive_count(rows.join_requests),
                cx.listener(page(GroupSettingsView::JoinRequests)),
                cx,
            ));
        }
        if let Some(count) = rows.removed_users {
            items.push(value_row(
                "g1-removed-users",
                I::UserX,
                tr(keys::MANAGE_PEER_REMOVED_USERS),
                positive_count(count),
                cx.listener(move |this, _, window, cx| {
                    this.open_member_dialog(chat_id, window, cx);
                    this.member_dialog_tab(MemberTab::Banned, cx);
                }),
                cx,
            ));
        }
        if rows.recent_actions {
            items.push(value_row(
                "g1-recent-actions",
                I::ListClock,
                tr(keys::MANAGE_PEER_RECENT_ACTIONS),
                None,
                cx.listener(move |this, _, window, cx| {
                    this.ensure_event_log_search(chat_id, window, cx);
                    this.open_group_settings_view(chat_id, GroupSettingsView::RecentActions, cx);
                }),
                cx,
            ));
        }
        items
    }

    /// "Discussion" with the linked group (or "Add a group") in a channel,
    /// "Linked channel" with its name in a discussion group.
    fn discussion_row(
        &self,
        chat_id: ChatId,
        discussion: DiscussionControl,
        cx: &mut Context<Self>,
    ) -> EditItem {
        let session = self.session();
        let title = |id: ChatId| {
            session
                .and_then(|s| s.chats.get(&id.0))
                .map(|chat| chat.title.clone())
        };
        let (icon, label, value) = match discussion {
            DiscussionControl::Channel { linked } => (
                I::Users,
                tr(keys::MANAGE_DISCUSSION_GROUP),
                linked
                    .and_then(title)
                    .unwrap_or_else(|| tr(keys::MANAGE_DISCUSSION_GROUP_ADD).to_string()),
            ),
            DiscussionControl::Group { channel } => (
                I::Megaphone,
                tr(keys::Q_PEOPLE_LINKED_CHANNEL),
                title(channel).unwrap_or_default(),
            ),
        };
        value_row(
            "b7-discussion",
            icon,
            label,
            Some(value),
            cx.listener(move |this, _, _, cx| {
                this.open_group_settings_view(chat_id, GroupSettingsView::Discussion, cx);
            }),
            cx,
        )
    }

    /// "Welcome Message", "On" while one is set.
    fn welcome_row(&self, chat_id: ChatId, cx: &mut Context<Self>) -> Option<EditItem> {
        let session = self.session()?;
        if !session.chat_can_send_welcome_messages(chat_id) {
            return None;
        }
        let on = session.chat_has_welcome_messages_flag(chat_id);
        Some(value_row(
            "g2-open-welcome",
            I::Hand,
            tr(keys::MANAGE_PEER_WELCOME_MESSAGES),
            on.then(|| tr(keys::Q_PEOPLE_ON).to_string()),
            cx.listener(move |this, _, window, cx| {
                this.open_welcome_dialog(chat_id, window, cx);
            }),
            cx,
        ))
    }

    /// The type row with its value ("Public", "Private", "Private
    /// restricted"), and the reason a saved link was refused.
    fn group_type_row(
        &self,
        chat_id: ChatId,
        is_channel: bool,
        cx: &mut Context<Self>,
    ) -> Vec<EditItem> {
        let session = self.session();
        let edit = self.group_edit_box();
        let chosen = edit
            .and_then(|edit| edit.type_choice.clone())
            .or_else(|| session.map(|s| s.group_type_current(chat_id)))
            .unwrap_or_default();
        let value = tr(type_row_value(
            chosen.public,
            chosen.no_forwards,
            !is_channel,
        ));
        let failure = edit.and_then(|edit| edit.username_failure(session));
        let danger = cx.theme().danger;
        let label = if is_channel {
            tr(keys::MANAGE_PEER_CHANNEL_TYPE)
        } else {
            tr(keys::MANAGE_PEER_GROUP_TYPE)
        };
        let mut items = vec![value_row(
            "group-edit-type",
            I::Globe,
            label,
            Some(value.to_string()),
            cx.listener(|this, _, window, cx| this.open_group_type_box(window, cx)),
            cx,
        )];
        items.extend(failure.map(|reason| {
            EditItem::Note(
                div()
                    .text_color(danger)
                    .child(tr_with(
                        keys::Q_PEOPLE_COULDNT_SAVE_REASON,
                        &[("reason", &reason)],
                    ))
                    .into_any_element(),
            )
        }));
        items
    }

    /// A switch that changes the chat at once; dimmed while it can't.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn settings_toggle(
        &self,
        chat_id: ChatId,
        id: &'static str,
        icon: I,
        label: &'static str,
        on: bool,
        enabled: bool,
        action: GroupSettingsAction,
        cx: &mut Context<Self>,
    ) -> EditItem {
        let row = edit_toggle(id, icon, label, on, false, cx);
        EditItem::row(if enabled {
            row.on_click(cx.listener(move |this, _, _, cx| {
                this.group_chat_action(chat_id, action.clone(), cx);
            }))
        } else {
            row.opacity(0.5).cursor_default()
        })
    }
}

/// A manage row with its value or count at the end (tdesktop
/// `AddButtonWithCount` / `AddButtonWithText`).
pub(super) fn value_row(
    id: &'static str,
    icon: I,
    label: impl Into<SharedString>,
    value: Option<String>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> EditItem {
    EditItem::row(
        edit_row(id, icon, label, false, cx)
            .children(value.map(|value| edit_value(value, cx)))
            .on_click(on_click),
    )
}

/// One action of the manage section (`edit_row` plus its handler).
pub(in crate::ui) fn management_row(
    id: &'static str,
    icon: I,
    label: impl Into<SharedString>,
    destructive: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> EditItem {
    EditItem::row(edit_row(id, icon, label, destructive, cx).on_click(on_click))
}

/// An on/off setting of the manage section. A locked switch shows a lock
/// before it.
pub(super) fn management_toggle_row(
    id: &'static str,
    icon: I,
    label: impl Into<SharedString>,
    on: bool,
    locked: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> EditItem {
    EditItem::row(edit_toggle(id, icon, label, on, locked, cx).on_click(on_click))
}

/// Gray text under a group of rows (tdesktop `AddDividerText`).
pub(super) fn divider_text(text: impl Into<SharedString>, _: &App) -> EditItem {
    EditItem::Note(text.into().into_any_element())
}
