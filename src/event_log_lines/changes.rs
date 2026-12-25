//! What an invite link's edit, a member's new rights or a restriction
//! changed, line by line.
#![deny(clippy::indexing_slicing)]

use super::{LogContext, RichText, fill, invite_link};
use crate::lang::{Key, keys, tr, tr_with};
use crate::telegram::envelope::{
    ChatAdminRights, ChatPermissions, MemberStatus, MessageSender, ParsedChatInviteLink,
};

impl LogContext<'_> {
    pub(super) fn edited_link(
        &self,
        old: Option<&ParsedChatInviteLink>,
        new: Option<&ParsedChatInviteLink>,
    ) -> RichText {
        let phrase = fill(
            keys::ADMIN_LOG_EDITED_INVITE_LINK,
            &[("link", invite_link(new.or(old)))],
        );
        let (Some(old), Some(new)) = (old, new) else {
            return phrase;
        };
        let change = |key: Key, previous: &str, limit: &str| {
            tr_with(key, &[("previous", previous), ("limit", limit)])
        };
        let mut lines = Vec::new();
        if old.name != new.name {
            lines.push(change(
                keys::ADMIN_LOG_INVITE_LINK_LABEL,
                &old.name,
                &new.name,
            ));
        }
        if old.expiration_date != new.expiration_date {
            let until = |date: i32| {
                if date > 0 {
                    self.date(date)
                } else {
                    tr(keys::GROUP_INVITE_EXPIRE_NEVER).to_owned()
                }
            };
            lines.push(change(
                keys::ADMIN_LOG_INVITE_LINK_EXPIRE_DATE,
                &until(old.expiration_date),
                &until(new.expiration_date),
            ));
        }
        if old.member_limit != new.member_limit {
            let limit = |count: i32| {
                if count > 0 {
                    count.to_string()
                } else {
                    tr(keys::GROUP_INVITE_USAGE_ANY).to_owned()
                }
            };
            lines.push(change(
                keys::ADMIN_LOG_INVITE_LINK_USAGE_LIMIT,
                &limit(old.member_limit),
                &limit(new.member_limit),
            ));
        }
        if old.creates_join_request != new.creates_join_request {
            lines.push(
                tr(if new.creates_join_request {
                    keys::ADMIN_LOG_INVITE_LINK_REQUEST_NEEDED
                } else {
                    keys::ADMIN_LOG_INVITE_LINK_REQUEST_NOT_NEEDED
                })
                .to_owned(),
            );
        }
        with_changes(phrase, &lines)
    }

    /// Rights, bans and invitations: what changed for one participant.
    pub(super) fn participant_change(
        &self,
        who: &MessageSender,
        old: &MemberStatus,
        new: &MemberStatus,
        banned_until: i32,
    ) -> RichText {
        let user = ("user", self.participant(who));
        let old_rights = admin_rights(old);
        match (old, new) {
            (_, MemberStatus::Creator { .. })
                if *who
                    != (MessageSender::User {
                        user_id: self.my_id,
                    }) =>
            {
                fill(keys::ADMIN_LOG_TRANSFERRED, &[user])
            }
            (_, MemberStatus::Creator { .. } | MemberStatus::Administrator { .. })
            | (
                MemberStatus::Administrator { .. },
                MemberStatus::Member | MemberStatus::Left | MemberStatus::Unknown,
            ) => with_changes(
                fill(keys::ADMIN_LOG_PROMOTED, &[user]),
                &self.rights_changes(&old_rights, &admin_rights(new)),
            ),
            (_, MemberStatus::Banned) if banned_until > 0 => {
                let until = tr_with(
                    keys::ADMIN_LOG_RESTRICTED_UNTIL,
                    &[("date", &self.date(banned_until))],
                );
                fill(
                    keys::ADMIN_LOG_BANNED_UNTIL,
                    &[user, ("until", RichText::plain(until))],
                )
            }
            (_, MemberStatus::Banned) => fill(keys::ADMIN_LOG_BANNED, &[user]),
            (MemberStatus::Banned, MemberStatus::Member | MemberStatus::Left)
                if matches!(who, MessageSender::Chat { .. }) =>
            {
                fill(keys::ADMIN_LOG_UNBANNED, &[user])
            }
            (_, MemberStatus::Restricted(_))
            | (MemberStatus::Banned | MemberStatus::Restricted(_), _) => {
                let until = match new {
                    MemberStatus::Restricted(restriction) if restriction.until_date > 0 => tr_with(
                        keys::ADMIN_LOG_RESTRICTED_UNTIL,
                        &[("date", &self.date(restriction.until_date))],
                    ),
                    _ => tr(keys::ADMIN_LOG_RESTRICTED_FOREVER).to_owned(),
                };
                with_changes(
                    fill(
                        keys::ADMIN_LOG_RESTRICTED,
                        &[user, ("until", RichText::plain(until))],
                    ),
                    &permission_changes(
                        permissions(old).as_ref(),
                        permissions(new).as_ref(),
                        keys::ADMIN_LOG_BANNED_EDIT_RANK_SINGLE,
                    ),
                )
            }
            _ => fill(keys::ADMIN_LOG_INVITED, &[user]),
        }
    }

    fn rights_changes(&self, old: &ChatAdminRights, new: &ChatAdminRights) -> Vec<String> {
        let invite = if !self.is_channel && self.anyone_can_invite {
            keys::ADMIN_LOG_ADMIN_INVITE_LINK
        } else {
            keys::ADMIN_LOG_ADMIN_INVITE_USERS
        };
        let calls = self.by_kind(
            keys::ADMIN_LOG_ADMIN_MANAGE_CALLS_CHANNEL,
            keys::ADMIN_LOG_ADMIN_MANAGE_CALLS,
        );
        type Right = fn(&ChatAdminRights) -> bool;
        let rows: [(Key, Right); 14] = [
            (keys::ADMIN_LOG_ADMIN_CHANGE_INFO, |r| r.can_change_info),
            (keys::ADMIN_LOG_ADMIN_POST_MESSAGES, |r| r.can_post_messages),
            (keys::ADMIN_LOG_ADMIN_EDIT_MESSAGES, |r| r.can_edit_messages),
            (keys::ADMIN_LOG_ADMIN_DELETE_MESSAGES, |r| {
                r.can_delete_messages
            }),
            (keys::ADMIN_LOG_ADMIN_BAN_USERS, |r| r.can_restrict_members),
            (invite, |r| r.can_invite_users),
            (keys::ADMIN_LOG_ADMIN_PIN_MESSAGES, |r| r.can_pin_messages),
            (calls, |r| r.can_manage_video_chats),
            (keys::ADMIN_LOG_ADMIN_MANAGE_DIRECT, |r| {
                r.can_manage_direct_messages
            }),
            (keys::ADMIN_LOG_ADMIN_MANAGE_RANKS, |r| r.can_manage_tags),
            (keys::ADMIN_LOG_ADMIN_MANAGE_WELCOME_MESSAGES, |r| {
                r.can_send_welcome_messages
            }),
            (keys::ADMIN_LOG_ADMIN_ADD_ADMINS, |r| r.can_promote_members),
            (keys::ADMIN_LOG_ADMIN_REMAIN_ANONYMOUS, |r| r.is_anonymous),
            (keys::ADMIN_LOG_ADMIN_MANAGE_TOPICS, |r| r.can_manage_topics),
        ];
        changes(
            rows.iter()
                .map(|(key, right)| (*key, right(old), right(new))),
        )
    }
}

/// `+` lines first, then `−` lines.
fn changes(rows: impl Iterator<Item = (Key, bool, bool)>) -> Vec<String> {
    let (mut added, mut removed) = (Vec::new(), Vec::new());
    for (key, was, is) in rows {
        match (was, is) {
            (false, true) => added.push(format!("+{}", tr(key))),
            (true, false) => removed.push(format!("\u{2212}{}", tr(key))),
            _ => {}
        }
    }
    added.append(&mut removed);
    added
}

pub(super) fn with_changes(mut phrase: RichText, lines: &[String]) -> RichText {
    if !lines.is_empty() {
        phrase.push_str("\n\n");
        phrase.push_str(&lines.join("\n"));
    }
    phrase
}

fn admin_rights(status: &MemberStatus) -> ChatAdminRights {
    match status {
        MemberStatus::Creator { is_anonymous } => ChatAdminRights {
            is_anonymous: *is_anonymous,
            ..ChatAdminRights::all()
        },
        MemberStatus::Administrator { rights, .. } => rights.unwrap_or_default(),
        _ => ChatAdminRights::default(),
    }
}

/// What the status lets its owner do; `None` when they can't even read.
fn permissions(status: &MemberStatus) -> Option<ChatPermissions> {
    match status {
        MemberStatus::Banned => None,
        MemberStatus::Restricted(restriction) => Some(restriction.permissions),
        _ => Some(ChatPermissions::all()),
    }
}

pub(super) fn permission_changes(
    old: Option<&ChatPermissions>,
    new: Option<&ChatPermissions>,
    own_tag: Key,
) -> Vec<String> {
    type Allowed = fn(&ChatPermissions) -> bool;
    let rows: [(Key, Allowed); 17] = [
        (keys::ADMIN_LOG_BANNED_VIEW_MESSAGES, |_| true),
        (keys::ADMIN_LOG_BANNED_SEND_MESSAGES, |p| {
            p.can_send_basic_messages
        }),
        (keys::ADMIN_LOG_BANNED_SEND_PHOTOS, |p| p.can_send_photos),
        (keys::ADMIN_LOG_BANNED_SEND_VIDEOS, |p| p.can_send_videos),
        (keys::ADMIN_LOG_BANNED_SEND_MUSIC, |p| p.can_send_audios),
        (keys::ADMIN_LOG_BANNED_SEND_FILES, |p| p.can_send_documents),
        (keys::ADMIN_LOG_BANNED_SEND_VOICE_MESSAGES, |p| {
            p.can_send_voice_notes
        }),
        (keys::ADMIN_LOG_BANNED_SEND_VIDEO_MESSAGES, |p| {
            p.can_send_video_notes
        }),
        (keys::ADMIN_LOG_BANNED_SEND_STICKERS, |p| {
            p.can_send_other_messages
        }),
        (keys::ADMIN_LOG_BANNED_EMBED_LINKS, |p| {
            p.can_add_link_previews
        }),
        (keys::ADMIN_LOG_BANNED_SEND_REACTIONS, |p| {
            p.can_react_to_messages
        }),
        (keys::ADMIN_LOG_BANNED_SEND_POLLS, |p| p.can_send_polls),
        (keys::ADMIN_LOG_ADMIN_CHANGE_INFO, |p| p.can_change_info),
        (keys::ADMIN_LOG_ADMIN_INVITE_USERS, |p| p.can_invite_users),
        (keys::ADMIN_LOG_ADMIN_CREATE_TOPICS, |p| p.can_create_topics),
        (keys::ADMIN_LOG_ADMIN_PIN_MESSAGES, |p| p.can_pin_messages),
        (own_tag, |p| p.can_edit_tag),
    ];
    changes(
        rows.iter()
            .map(|(key, allowed)| (*key, old.is_some_and(allowed), new.is_some_and(allowed))),
    )
}
