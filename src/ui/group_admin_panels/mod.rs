//! admin panels: management, invites, admins, boosts, sign flags.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::pressable::profile_row;
use super::*;
use crate::ui::status_note::StatusNote;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, tr_with};
use qiro::state::{AdminListFetch, InviteLinkFetch, JoinRequestFetch};
use qiro::telegram::envelope::{ChannelMemberStatus, ChatAdministratorEntry};
impl QiroApp {
    /// Slice G2: re-request the boost status (bypasses the cache; what is
    /// held stays on screen until the answer replaces it).
    pub(super) fn refresh_boost_status(&mut self, chat_id: ChatId, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            live.driver.session.groups.outdate_boost_status(chat_id.0);
            if live.driver.fetch_chat_boost_status(chat_id).is_err() {
                self.set_note(StatusNote::error(tr(
                    keys::Q_PEOPLE_COULD_NOT_LOAD_BOOST_STATUS,
                )));
            }
        }
        cx.notify();
    }

    /// The info panel's manage entry (tdesktop's "Manage group" /
    /// "Manage channel", which opens the Edit box), and Leave channel for a
    /// channel (`ActionsFiller::fillChannelActions`; groups leave from the
    /// action row and More). A member without the box still gets the
    /// member list.
    pub(super) fn group_management_section(
        &self,
        chat_id: ChatId,
        is_channel: bool,
        _is_basic_group: bool,
        // Rows that close the card (a channel's Report, after Leave).
        trailing: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        use gpui_kit::assets::IconName as I;
        let session = self.session();
        let is_member = session
            .and_then(|s| s.chats.get(&chat_id.0))
            .and_then(|chat| chat.member_status())
            .is_some_and(|status| {
                matches!(
                    status,
                    ChannelMemberStatus::Creator
                        | ChannelMemberStatus::Administrator
                        | ChannelMemberStatus::Member
                        | ChannelMemberStatus::Restricted
                )
            });
        // A channel's subscriber list is for its admins (tdesktop shows it
        // only with `canViewMembers`), not for a plain subscriber.
        let is_admin = session
            .and_then(|s| s.chats.get(&chat_id.0))
            .and_then(|chat| chat.member_status())
            .is_some_and(|status| {
                matches!(
                    status,
                    ChannelMemberStatus::Creator | ChannelMemberStatus::Administrator
                )
            });
        // In a card like the profile's other rows; no rows, no card.
        let mut section = super::pressable::panel_card(cx);
        let mut rows = 0;
        // Manage is for the owner and admins: a plain member never sees it,
        // even where the group lets everyone change its info.
        if is_admin && session.is_some_and(|s| s.group_edit_box_available(chat_id)) {
            rows += 1;
            section = section.child(
                profile_row(
                    "group-manage",
                    I::Settings,
                    if is_channel {
                        tr(keys::Q_PEOPLE_MANAGE_CHANNEL)
                    } else {
                        tr(keys::MANAGE_GROUP_TITLE)
                    },
                    false,
                    cx,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_group_edit_box(chat_id, window, cx);
                })),
            );
        } else if is_admin && is_channel {
            rows += 1;
            // A group lists its members inline right below (tdesktop's
            // info has no separate row for them); a channel does not.
            section = section.child(
                profile_row(
                    "g1-open-members",
                    I::Users,
                    tr(keys::Q_PEOPLE_SUBSCRIBERS),
                    false,
                    cx,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_member_dialog(chat_id, window, cx);
                })),
            );
        }
        if is_member && is_channel {
            rows += 1;
            section = section.child(
                profile_row(
                    "g1-leave-chat",
                    I::LogOut,
                    tr(keys::Q_PEOPLE_LEAVE_CHANNEL),
                    true,
                    cx,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    // An owner sees who inherits first (tdesktop
                    // `select_future_owner_box`).
                    if !this.open_owner_leave(chat_id, window, cx) {
                        this.open_group_confirm(GroupConfirmAction::LeaveChat { chat_id }, cx);
                    }
                }))
                .test_support(),
            );
        }
        if let Some(row) = trailing {
            rows += 1;
            section = section.child(row);
        }
        (rows > 0).then(|| section.into_any_element())
    }

    /// Phase D3a: human expiry for an invite link (`expiration_date` is a
    /// unix timestamp; 0 = never expires).
    pub(super) fn invite_link_expiry(expiration_date: i32) -> String {
        if expiration_date == 0 {
            return tr(keys::Q_PEOPLE_NEVER_EXPIRES).into();
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs() as i64)
            .unwrap_or(0);
        let remaining = i64::from(expiration_date) - now;
        if remaining <= 0 {
            tr(keys::GROUP_INVITE_LINK_EXPIRED).into()
        } else if remaining < 86_400 {
            tr(keys::Q_PEOPLE_EXPIRES_TODAY).into()
        } else if remaining < 172_800 {
            tr(keys::Q_PEOPLE_EXPIRES_TOMORROW).into()
        } else {
            tr_with(
                keys::Q_PEOPLE_EXPIRES_IN_DAYS,
                &[("remaining_86_400", &(remaining / 86_400).to_string())],
            )
        }
    }
}

mod invite_links_section;
