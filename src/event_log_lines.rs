//! Recent actions: the service line of one event and the message or text
//! it shows under it, in Telegram's wording and order
//! (`history_admin_log_item.cpp`).
#![deny(clippy::indexing_slicing)]

mod changes;
mod message;

use self::changes::{permission_changes, with_changes};
pub(crate) use self::message::caption;
use self::message::{edited_message, message_text};
use crate::lang::format::Piece;
use crate::lang::{Key, keys, tr, tr_pieces, trn};
use crate::local_time::{CivilTime, civil_local, sentence_stamp};
use crate::telegram::envelope::{
    ChatAvailableReactions, ChatEventAction as Action, EventEmojiStatus, EventMessage,
    ForumTopicInfoUpdate, MemberStatus, MessageSender, ParsedChatEvent, ParsedChatInviteLink,
    ReactionType, format_ttl_setting,
};
use crate::text::{TextEntity, TextEntityKind};

/// Stands for a custom emoji until its picture is there.
const EMOJI_PLACE: &str = "🙂";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RichText {
    pub text: String,
    pub entities: Vec<TextEntity>,
}

impl RichText {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            entities: Vec::new(),
        }
    }

    /// `text`, all of it under each of `kinds`.
    fn marked(text: impl Into<String>, kinds: Vec<TextEntityKind>) -> Self {
        let text = text.into();
        let entities = kinds
            .into_iter()
            .map(|kind| TextEntity {
                utf8_start: 0,
                utf8_end: text.len(),
                kind,
            })
            .collect();
        Self { text, entities }
    }

    fn link(text: impl Into<String>, url: impl Into<String>) -> Self {
        Self::marked(text, vec![TextEntityKind::TextUrl { url: url.into() }])
    }

    fn custom_emoji(custom_emoji_id: i64) -> Self {
        Self::marked(
            EMOJI_PLACE,
            vec![TextEntityKind::CustomEmoji { custom_emoji_id }],
        )
    }

    fn push_str(&mut self, text: &str) {
        self.text.push_str(text);
    }

    fn push(&mut self, other: &RichText) {
        let shift = self.text.len();
        self.text.push_str(&other.text);
        self.entities
            .extend(other.entities.iter().map(|entity| TextEntity {
                utf8_start: entity.utf8_start + shift,
                utf8_end: entity.utf8_end + shift,
                kind: entity.kind.clone(),
            }));
    }

    fn joined(parts: &[RichText], separator: &str) -> Self {
        let mut all = Self::default();
        for (ix, part) in parts.iter().enumerate() {
            if ix > 0 {
                all.push_str(separator);
            }
            all.push(part);
        }
        all
    }
}

/// The phrase with its `{tags}` replaced by styled text.
fn fill(key: Key, tags: &[(&str, RichText)]) -> RichText {
    let mut out = RichText::default();
    for piece in tr_pieces(key) {
        match piece {
            Piece::Text(text) => out.push_str(text),
            Piece::Tag(tag) => match tags.iter().find(|(name, _)| *name == tag) {
                Some((_, value)) => out.push(value),
                None => out.push_str(&format!("{{{tag}}}")),
            },
        }
    }
    out
}

/// How the log names a person or a chat.
#[derive(Debug, Clone, Default)]
pub struct LogName {
    pub name: String,
    pub username: Option<String>,
}

/// What an event's wording depends on besides the event.
pub struct LogContext<'a> {
    pub is_channel: bool,
    pub my_id: i64,
    pub supergroup_id: i64,
    /// Members may add others, so the admin right is only about links.
    pub anyone_can_invite: bool,
    pub now: CivilTime,
    pub names: &'a dyn Fn(&MessageSender) -> LogName,
}

/// What a row shows under its line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogBody {
    /// Whose message it is, when that isn't the one who acted.
    pub author: Option<String>,
    /// The former text and its title.
    pub quote: Option<(String, RichText)>,
    pub text: RichText,
}

impl LogBody {
    fn text(text: RichText) -> Self {
        Self {
            author: None,
            quote: None,
            text,
        }
    }

    fn with_former(text: RichText, title: Key, former: &str) -> Self {
        Self {
            author: None,
            quote: (!former.is_empty()).then(|| (tr(title).to_owned(), RichText::plain(former))),
            text,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogLine {
    pub line: RichText,
    pub body: Option<LogBody>,
    /// The message the anti-spam filter deleted, while the admin may still
    /// report the deletion as wrong.
    pub false_positive: Option<i64>,
}

/// The custom emoji `event`'s row draws.
pub fn event_custom_emoji(event: &ParsedChatEvent) -> Vec<i64> {
    let mut ids = Vec::new();
    let mut seen = |message: &EventMessage| {
        let text = message_text(&message.content);
        ids.extend(text.entities.iter().filter_map(|entity| match entity.kind {
            TextEntityKind::CustomEmoji { custom_emoji_id } => Some(custom_emoji_id),
            _ => None,
        }));
    };
    match &event.action {
        Action::MessageEdited { old, new } => {
            seen(new);
            seen(old);
        }
        Action::MessageDeleted { message, .. }
        | Action::MessagePinned(message)
        | Action::MessageUnpinned(message)
        | Action::PollStopped(message) => seen(message),
        Action::AvailableReactionsChanged(ChatAvailableReactions::Some { reactions, .. }) => {
            ids.extend(reactions.iter().filter_map(|reaction| match reaction {
                ReactionType::CustomEmoji { custom_emoji_id } => Some(*custom_emoji_id),
                _ => None,
            }));
        }
        Action::EmojiStatusChanged { old, new } => {
            ids.extend([old, new].into_iter().flatten().map(|s| s.custom_emoji_id));
        }
        Action::AccentColorChanged {
            old_emoji,
            new_emoji,
            ..
        }
        | Action::ProfileAccentColorChanged {
            old_emoji,
            new_emoji,
            ..
        } => ids.extend([*old_emoji, *new_emoji]),
        Action::ForumTopicCreated(topic)
        | Action::ForumTopicToggleIsClosed(topic)
        | Action::ForumTopicToggleIsHidden(topic)
        | Action::ForumTopicDeleted(topic) => {
            ids.extend(topic.iter().map(|topic| topic.icon_custom_emoji_id));
        }
        Action::ForumTopicEdited { old, new } | Action::ForumTopicPinned { old, new } => {
            let topics = [old, new].into_iter().flatten();
            ids.extend(topics.map(|topic| topic.icon_custom_emoji_id));
        }
        _ => {}
    }
    ids.retain(|id| *id != 0);
    ids
}

/// `None` for the half of an ownership transfer Telegram leaves out.
pub fn event_line(event: &ParsedChatEvent, context: &LogContext) -> Option<LogLine> {
    let actor = context.actor(&event.member_id);
    let (line, body) = context.describe(event, &actor)?;
    let false_positive = match &event.action {
        Action::MessageDeleted {
            message,
            can_report_false_positive: true,
        } => Some(message.id),
        _ => None,
    };
    Some(LogLine {
        line,
        body,
        false_positive,
    })
}

type Described = Option<(RichText, Option<LogBody>)>;

impl LogContext<'_> {
    fn by_kind(&self, channel: Key, group: Key) -> Key {
        if self.is_channel { channel } else { group }
    }

    fn actor(&self, sender: &MessageSender) -> RichText {
        let mut kinds = vec![TextEntityKind::Bold];
        if let MessageSender::User { user_id } = sender {
            kinds.push(TextEntityKind::MentionName { user_id: *user_id });
        }
        RichText::marked((self.names)(sender).name, kinds)
    }

    fn user(&self, user_id: i64) -> RichText {
        self.actor(&MessageSender::User { user_id })
    }

    /// "Name (@username)", as the rights and bans lines write it.
    fn participant(&self, sender: &MessageSender) -> RichText {
        let name = self.actor(sender);
        match (self.names)(sender).username {
            Some(username) if !username.is_empty() => fill(
                keys::ADMIN_LOG_USER_WITH_USERNAME,
                &[
                    ("name", name),
                    (
                        "mention",
                        RichText::marked(format!("@{username}"), vec![TextEntityKind::Mention]),
                    ),
                ],
            ),
            _ => name,
        }
    }

    fn date(&self, unix: i32) -> String {
        sentence_stamp(&civil_local(i64::from(unix)), &self.now)
    }

    fn message_body(&self, message: &EventMessage, actor: &MessageSender) -> LogBody {
        LogBody {
            author: message
                .sender
                .as_ref()
                .filter(|sender| *sender != actor)
                .map(|sender| (self.names)(sender).name),
            quote: None,
            text: message_text(&message.content),
        }
    }

    fn describe(&self, event: &ParsedChatEvent, actor: &RichText) -> Described {
        let from = |key: Key| fill(key, &[("from", actor.clone())]);
        let with = |key: Key, tags: &[(&str, RichText)]| {
            let mut all = vec![("from", actor.clone())];
            all.extend(tags.iter().cloned());
            fill(key, &all)
        };
        let switch =
            |on: bool, enabled: Key, disabled: Key| from(if on { enabled } else { disabled });
        // Lines Telegram writes after the name instead of around it.
        let after = |phrase: RichText| {
            let mut line = actor.clone();
            line.push_str(" ");
            line.push(&phrase);
            line
        };
        let shown = |message: &EventMessage| Some(self.message_body(message, &event.member_id));
        let mut body = None;
        let line = match &event.action {
            Action::MessageEdited { old, new } => {
                let (key, edited) = edited_message(old, new);
                body = Some(edited);
                from(key)
            }
            Action::MessageDeleted { message, .. } => {
                body = shown(message);
                from(keys::ADMIN_LOG_DELETED_MESSAGE)
            }
            Action::MessagePinned(message) => {
                body = shown(message);
                from(keys::ADMIN_LOG_PINNED_MESSAGE)
            }
            Action::MessageUnpinned(message) => {
                body = shown(message);
                from(keys::ADMIN_LOG_UNPINNED_MESSAGE)
            }
            Action::PollStopped(message) => {
                body = shown(message);
                from(keys::ADMIN_LOG_STOPPED_POLL)
            }
            Action::MemberJoined => from(self.by_kind(
                keys::ADMIN_LOG_PARTICIPANT_JOINED_CHANNEL,
                keys::ADMIN_LOG_PARTICIPANT_JOINED,
            )),
            Action::MemberJoinedByInviteLink { link, via_folder } => {
                let key = if *via_folder {
                    self.by_kind(
                        keys::ADMIN_LOG_PARTICIPANT_JOINED_BY_FILTER_LINK_CHANNEL,
                        keys::ADMIN_LOG_PARTICIPANT_JOINED_BY_FILTER_LINK,
                    )
                } else {
                    self.by_kind(
                        keys::ADMIN_LOG_PARTICIPANT_JOINED_BY_LINK_CHANNEL,
                        keys::ADMIN_LOG_PARTICIPANT_JOINED_BY_LINK,
                    )
                };
                with(key, &[("link", invite_link(link.as_deref()))])
            }
            Action::MemberJoinedByRequest {
                approver_user_id,
                link: Some(link),
            } => with(
                self.by_kind(
                    keys::ADMIN_LOG_PARTICIPANT_APPROVED_BY_LINK_CHANNEL,
                    keys::ADMIN_LOG_PARTICIPANT_APPROVED_BY_LINK,
                ),
                &[
                    ("link", invite_link(Some(link))),
                    ("user", self.user(*approver_user_id)),
                ],
            ),
            Action::MemberJoinedByRequest {
                approver_user_id,
                link: None,
            } => with(
                self.by_kind(
                    keys::ADMIN_LOG_PARTICIPANT_APPROVED_BY_REQUEST_CHANNEL,
                    keys::ADMIN_LOG_PARTICIPANT_APPROVED_BY_REQUEST,
                ),
                &[("user", self.user(*approver_user_id))],
            ),
            Action::MemberInvited { user_id, status } => after(self.participant_change(
                &MessageSender::User { user_id: *user_id },
                &MemberStatus::Left,
                status,
                0,
            )),
            Action::MemberLeft => from(self.by_kind(
                keys::ADMIN_LOG_PARTICIPANT_LEFT_CHANNEL,
                keys::ADMIN_LOG_PARTICIPANT_LEFT,
            )),
            Action::MemberPromoted {
                old_status: MemberStatus::Creator { .. },
                new_status: MemberStatus::Administrator { .. },
                ..
            } => return None,
            Action::MemberPromoted {
                user_id,
                old_status,
                new_status,
            } => after(self.participant_change(
                &MessageSender::User { user_id: *user_id },
                old_status,
                new_status,
                0,
            )),
            Action::MemberRestricted {
                member_id,
                old_status,
                new_status,
                banned_until,
            } => after(self.participant_change(member_id, old_status, new_status, *banned_until)),
            Action::MemberTagChanged { user_id, old, new } => {
                let own = event.member_id == MessageSender::User { user_id: *user_id };
                let key = match (own, old.is_empty(), new.is_empty()) {
                    (true, _, true) => keys::ADMIN_LOG_REMOVED_OWN_RANK,
                    (true, true, _) => keys::ADMIN_LOG_SET_OWN_RANK,
                    (true, ..) => keys::ADMIN_LOG_CHANGED_OWN_RANK_FROM,
                    (false, _, true) => keys::ADMIN_LOG_REMOVED_RANK,
                    (false, true, _) => keys::ADMIN_LOG_SET_RANK,
                    (false, ..) => keys::ADMIN_LOG_CHANGED_RANK_FROM,
                };
                with(
                    key,
                    &[
                        ("user", self.user(*user_id)),
                        ("previous", RichText::plain(old.as_str())),
                        ("tag", RichText::plain(new.as_str())),
                    ],
                )
            }
            Action::MemberSubscriptionExtended { user_id, until } => fill(
                keys::ADMIN_LOG_SUBSCRIPTION_EXTEND,
                &[
                    ("name", self.user(*user_id)),
                    ("date", RichText::plain(self.date(*until))),
                ],
            ),
            Action::AvailableReactionsChanged(reactions) => match reactions {
                ChatAvailableReactions::All { .. } => from(self.by_kind(
                    keys::ADMIN_LOG_REACTIONS_ALLOWED_OFFICIAL,
                    keys::ADMIN_LOG_REACTIONS_ALLOWED_ALL,
                )),
                ChatAvailableReactions::Some { reactions, .. } if reactions.is_empty() => {
                    from(keys::ADMIN_LOG_REACTIONS_DISABLED)
                }
                ChatAvailableReactions::Some { reactions, .. } => {
                    let list: Vec<RichText> = reactions.iter().filter_map(reaction).collect();
                    with(
                        keys::ADMIN_LOG_REACTIONS_UPDATED,
                        &[("emoji", RichText::joined(&list, ", "))],
                    )
                }
            },
            Action::BackgroundChanged => from(keys::ADMIN_LOG_CHANGE_WALLPAPER),
            Action::DescriptionChanged { old, new } => {
                if new.is_empty() {
                    body = (!old.is_empty()).then(|| {
                        LogBody::with_former(
                            RichText::default(),
                            keys::ADMIN_LOG_PREVIOUS_DESCRIPTION,
                            old,
                        )
                    });
                    from(self.by_kind(
                        keys::ADMIN_LOG_REMOVED_DESCRIPTION_CHANNEL,
                        keys::ADMIN_LOG_REMOVED_DESCRIPTION_GROUP,
                    ))
                } else {
                    body = Some(LogBody::with_former(
                        RichText::plain(new.as_str()),
                        keys::ADMIN_LOG_PREVIOUS_DESCRIPTION,
                        old,
                    ));
                    from(self.by_kind(
                        keys::ADMIN_LOG_CHANGED_DESCRIPTION_CHANNEL,
                        keys::ADMIN_LOG_CHANGED_DESCRIPTION_GROUP,
                    ))
                }
            }
            Action::EmojiStatusChanged { old, new } => self.emoji_status(&with, *old, *new),
            Action::LinkedChatChanged { new_chat_id: 0 } => from(self.by_kind(
                keys::ADMIN_LOG_REMOVED_LINKED_CHAT,
                keys::ADMIN_LOG_REMOVED_LINKED_CHANNEL,
            )),
            Action::LinkedChatChanged { new_chat_id } => with(
                self.by_kind(
                    keys::ADMIN_LOG_CHANGED_LINKED_CHAT,
                    keys::ADMIN_LOG_CHANGED_LINKED_CHANNEL,
                ),
                &[(
                    "chat",
                    self.actor(&MessageSender::Chat {
                        chat_id: *new_chat_id,
                    }),
                )],
            ),
            Action::LocationChanged(Some(address)) => with(
                keys::ADMIN_LOG_CHANGED_LOCATION_CHAT,
                &[("address", RichText::plain(address.as_str()))],
            ),
            Action::LocationChanged(None) => from(keys::ADMIN_LOG_REMOVED_LOCATION_CHAT),
            Action::MessageAutoDeleteTimeChanged { old, new } => {
                let previous = ("previous", RichText::plain(format_ttl_setting(*old)));
                if *new <= 0 {
                    with(
                        keys::ADMIN_LOG_MESSAGES_TTL_REMOVED,
                        &[("duration", previous.1)],
                    )
                } else {
                    let duration = ("duration", RichText::plain(format_ttl_setting(*new)));
                    let key = if *old <= 0 {
                        keys::ADMIN_LOG_MESSAGES_TTL_SET
                    } else {
                        keys::ADMIN_LOG_MESSAGES_TTL_CHANGED
                    };
                    with(key, &[previous, duration])
                }
            }
            Action::PermissionsChanged { old, new } => after(with_changes(
                RichText::plain(tr(keys::ADMIN_LOG_CHANGED_DEFAULT_PERMISSIONS)),
                &permission_changes(Some(old), Some(new), keys::ADMIN_LOG_BANNED_EDIT_RANK),
            )),
            Action::PhotoChanged { removed: true } => from(self.by_kind(
                keys::ADMIN_LOG_REMOVED_PHOTO_CHANNEL,
                keys::ADMIN_LOG_REMOVED_PHOTO_GROUP,
            )),
            Action::PhotoChanged { removed: false } => from(self.by_kind(
                keys::ADMIN_LOG_CHANGED_PHOTO_CHANNEL,
                keys::ADMIN_LOG_CHANGED_PHOTO_GROUP,
            )),
            Action::SlowModeDelayChanged(secs) if *secs <= 0 => {
                from(keys::ADMIN_LOG_REMOVED_SLOW_MODE)
            }
            Action::SlowModeDelayChanged(secs) => {
                let duration = if *secs >= 60 {
                    trn(keys::MINUTES, secs / 60)
                } else {
                    trn(keys::SECONDS, *secs)
                };
                with(
                    keys::ADMIN_LOG_CHANGED_SLOW_MODE,
                    &[("duration", RichText::plain(duration))],
                )
            }
            Action::StickerSetChanged { new_set_id: 0 } => {
                from(keys::ADMIN_LOG_REMOVED_STICKERS_GROUP)
            }
            Action::StickerSetChanged { .. } => with(
                keys::ADMIN_LOG_CHANGED_STICKERS_GROUP,
                &[(
                    "sticker_set",
                    RichText::plain(tr(keys::ADMIN_LOG_CHANGED_STICKERS_SET)),
                )],
            ),
            Action::CustomEmojiStickerSetChanged { new_set_id: 0 } => {
                from(keys::ADMIN_LOG_REMOVED_EMOJI_GROUP)
            }
            Action::CustomEmojiStickerSetChanged { .. } => with(
                keys::ADMIN_LOG_CHANGED_EMOJI_GROUP,
                &[(
                    "sticker_set",
                    RichText::plain(tr(keys::ADMIN_LOG_CHANGED_EMOJI_SET)),
                )],
            ),
            Action::TitleChanged { new } => with(
                self.by_kind(
                    keys::ADMIN_LOG_CHANGED_TITLE_CHANNEL,
                    keys::ACTION_CHANGED_TITLE,
                ),
                &[("title", RichText::plain(new.as_str()))],
            ),
            Action::UsernameChanged { old, new } => {
                body = self.links_body(std::slice::from_ref(old), std::slice::from_ref(new));
                from(self.username_key(new.is_empty()))
            }
            Action::ActiveUsernamesChanged { old, new } => {
                let toggled = |key: Key, link: &String| {
                    with(key, &[("link", RichText::plain(link.as_str()))])
                };
                if let Some(link) = added(old, new) {
                    toggled(keys::ADMIN_LOG_ACTIVATED_LINK, link)
                } else if let Some(link) = added(new, old) {
                    toggled(keys::ADMIN_LOG_DEACTIVATED_LINK, link)
                } else {
                    body = self.links_body(old, new);
                    if old.len() == new.len() && new.len() > 1 {
                        if let Some((title, _)) = body.as_mut().and_then(|body| body.quote.as_mut())
                        {
                            *title = tr(keys::ADMIN_LOG_PREVIOUS_LINKS_ORDER).to_owned();
                        }
                        from(self.by_kind(
                            keys::ADMIN_LOG_REORDERED_LINK_CHANNEL,
                            keys::ADMIN_LOG_REORDERED_LINK_GROUP,
                        ))
                    } else {
                        from(self.username_key(new.is_empty()))
                    }
                }
            }
            Action::AccentColorChanged {
                old_color,
                new_color,
                old_emoji,
                new_emoji,
            } => colour_lines(
                &with,
                (*old_color, *new_color),
                (*old_emoji, *new_emoji),
                [
                    keys::ADMIN_LOG_CHANGE_COLOR,
                    keys::ADMIN_LOG_SET_BACKGROUND_EMOJI,
                    keys::ADMIN_LOG_CHANGE_BACKGROUND_EMOJI,
                    keys::ADMIN_LOG_REMOVED_BACKGROUND_EMOJI,
                ],
            ),
            Action::ProfileAccentColorChanged {
                old_color,
                new_color,
                old_emoji,
                new_emoji,
            } => colour_lines(
                &with,
                (*old_color, *new_color),
                (*old_emoji, *new_emoji),
                if self.is_channel {
                    [
                        keys::ADMIN_LOG_CHANGE_PROFILE_COLOR,
                        keys::ADMIN_LOG_SET_PROFILE_BACKGROUND_EMOJI,
                        keys::ADMIN_LOG_CHANGE_PROFILE_BACKGROUND_EMOJI,
                        keys::ADMIN_LOG_REMOVED_PROFILE_BACKGROUND_EMOJI,
                    ]
                } else {
                    [
                        keys::ADMIN_LOG_CHANGE_PROFILE_COLOR_GROUP,
                        keys::ADMIN_LOG_SET_PROFILE_BACKGROUND_EMOJI_GROUP,
                        keys::ADMIN_LOG_CHANGE_PROFILE_BACKGROUND_EMOJI_GROUP,
                        keys::ADMIN_LOG_REMOVED_PROFILE_BACKGROUND_EMOJI_GROUP,
                    ]
                },
            ),
            Action::HasProtectedContentToggled(on) => switch(
                *on,
                keys::ADMIN_LOG_FORWARDS_DISABLED,
                keys::ADMIN_LOG_FORWARDS_ENABLED,
            ),
            Action::InvitesToggled(on) => switch(
                *on,
                keys::ADMIN_LOG_INVITES_ENABLED,
                keys::ADMIN_LOG_INVITES_DISABLED,
            ),
            Action::IsAllHistoryAvailableToggled(on) => switch(
                *on,
                keys::ADMIN_LOG_HISTORY_MADE_VISIBLE,
                keys::ADMIN_LOG_HISTORY_MADE_HIDDEN,
            ),
            Action::HasAggressiveAntiSpamToggled(on) => switch(
                *on,
                keys::ADMIN_LOG_ANTISPAM_ENABLED,
                keys::ADMIN_LOG_ANTISPAM_DISABLED,
            ),
            Action::SignMessagesToggled(on) => switch(
                *on,
                keys::ADMIN_LOG_SIGNATURES_ENABLED,
                keys::ADMIN_LOG_SIGNATURES_DISABLED,
            ),
            Action::ShowMessageSenderToggled(on) => switch(
                *on,
                keys::ADMIN_LOG_SIGNATURE_PROFILES_ENABLED,
                keys::ADMIN_LOG_SIGNATURE_PROFILES_DISABLED,
            ),
            Action::AutomaticTranslationToggled(on) => switch(
                *on,
                keys::ADMIN_LOG_AUTOTRANSLATE_ENABLED,
                keys::ADMIN_LOG_AUTOTRANSLATE_DISABLED,
            ),
            Action::InviteLinkEdited { old, new } => {
                after(self.edited_link(old.as_deref(), new.as_deref()))
            }
            Action::InviteLinkRevoked(link) => with(
                keys::ADMIN_LOG_REVOKE_INVITE_LINK,
                &[("link", invite_link(link.as_deref()))],
            ),
            Action::InviteLinkDeleted(link) => with(
                keys::ADMIN_LOG_DELETE_INVITE_LINK,
                &[("link", invite_link(link.as_deref()))],
            ),
            Action::VideoChatCreated => from(self.by_kind(
                keys::ADMIN_LOG_STARTED_GROUP_CALL_CHANNEL,
                keys::ADMIN_LOG_STARTED_GROUP_CALL,
            )),
            Action::VideoChatEnded => from(self.by_kind(
                keys::ADMIN_LOG_DISCARDED_GROUP_CALL_CHANNEL,
                keys::ADMIN_LOG_DISCARDED_GROUP_CALL,
            )),
            Action::VideoChatMuteNewParticipantsToggled(muted) => switch(
                *muted,
                self.by_kind(
                    keys::ADMIN_LOG_DISALLOWED_UNMUTE_SELF_CHANNEL,
                    keys::ADMIN_LOG_DISALLOWED_UNMUTE_SELF,
                ),
                self.by_kind(
                    keys::ADMIN_LOG_ALLOWED_UNMUTE_SELF_CHANNEL,
                    keys::ADMIN_LOG_ALLOWED_UNMUTE_SELF,
                ),
            ),
            Action::VideoChatParticipantIsMutedToggled {
                participant_id,
                is_muted,
            } => with(
                if *is_muted {
                    self.by_kind(
                        keys::ADMIN_LOG_MUTED_PARTICIPANT_CHANNEL,
                        keys::ADMIN_LOG_MUTED_PARTICIPANT,
                    )
                } else {
                    self.by_kind(
                        keys::ADMIN_LOG_UNMUTED_PARTICIPANT_CHANNEL,
                        keys::ADMIN_LOG_UNMUTED_PARTICIPANT,
                    )
                },
                &[("user", self.actor(participant_id))],
            ),
            Action::VideoChatParticipantVolumeLevelChanged {
                participant_id,
                volume_level,
            } => with(
                self.by_kind(
                    keys::ADMIN_LOG_PARTICIPANT_VOLUME_CHANNEL,
                    keys::ADMIN_LOG_PARTICIPANT_VOLUME,
                ),
                &[
                    ("user", self.actor(participant_id)),
                    (
                        "percent",
                        RichText::plain(format!("{}%", volume_level / 100)),
                    ),
                ],
            ),
            Action::IsForumToggled(on) => switch(
                *on,
                keys::ADMIN_LOG_TOPICS_ENABLED,
                keys::ADMIN_LOG_TOPICS_DISABLED,
            ),
            Action::ForumTopicCreated(topic) => with(
                keys::ADMIN_LOG_TOPICS_CREATED,
                &[("topic", self.topic(topic.as_deref()))],
            ),
            Action::ForumTopicEdited { old, new } => with(
                keys::ADMIN_LOG_TOPICS_CHANGED,
                &[
                    ("topic", self.topic(old.as_deref())),
                    ("new_topic", self.topic(new.as_deref())),
                ],
            ),
            Action::ForumTopicToggleIsClosed(topic) => with(
                if topic.as_ref().is_some_and(|topic| topic.is_closed) {
                    keys::ADMIN_LOG_TOPICS_CLOSED
                } else {
                    keys::ADMIN_LOG_TOPICS_REOPENED
                },
                &[("topic", self.topic(topic.as_deref()))],
            ),
            Action::ForumTopicToggleIsHidden(topic) => with(
                if topic.as_ref().is_some_and(|topic| topic.is_hidden) {
                    keys::ADMIN_LOG_TOPICS_HIDDEN
                } else {
                    keys::ADMIN_LOG_TOPICS_UNHIDDEN
                },
                &[("topic", self.topic(topic.as_deref()))],
            ),
            Action::ForumTopicDeleted(topic) => with(
                keys::ADMIN_LOG_TOPICS_DELETED,
                &[("topic", topic_name(topic.as_deref()))],
            ),
            Action::ForumTopicPinned { new: Some(new), .. } => with(
                keys::ADMIN_LOG_TOPICS_PINNED,
                &[("topic", self.topic(Some(new)))],
            ),
            Action::ForumTopicPinned { old, new: None } => with(
                keys::ADMIN_LOG_TOPICS_UNPINNED,
                &[("topic", self.topic(old.as_deref()))],
            ),
            Action::Unsupported { .. } => {
                after(RichText::plain(tr(keys::Q_OPS_PERFORMED_AN_ACTION)))
            }
        };
        Some((line, body))
    }

    fn username_key(&self, removed: bool) -> Key {
        if removed {
            self.by_kind(
                keys::ADMIN_LOG_REMOVED_LINK_CHANNEL,
                keys::ADMIN_LOG_REMOVED_LINK_GROUP,
            )
        } else {
            self.by_kind(
                keys::ADMIN_LOG_CHANGED_LINK_CHANNEL,
                keys::ADMIN_LOG_CHANGED_LINK_GROUP,
            )
        }
    }

    /// The new public links, and the former ones as the quote.
    fn links_body(&self, old: &[String], new: &[String]) -> Option<LogBody> {
        let list = |names: &[String]| {
            let links: Vec<RichText> = names
                .iter()
                .filter(|name| !name.is_empty())
                .map(|name| {
                    let url = format!("https://t.me/{name}");
                    RichText::link(url.clone(), url)
                })
                .collect();
            RichText::joined(&links, "\n")
        };
        let former = list(old);
        let body = LogBody {
            author: None,
            quote: (!former.text.is_empty())
                .then(|| (tr(keys::ADMIN_LOG_PREVIOUS_LINK).to_owned(), former)),
            text: list(new),
        };
        (body.quote.is_some() || !body.text.text.is_empty()).then_some(body)
    }

    fn emoji_status(
        &self,
        with: With<'_>,
        old: Option<EventEmojiStatus>,
        new: Option<EventEmojiStatus>,
    ) -> RichText {
        let emoji = |status: EventEmojiStatus| RichText::custom_emoji(status.custom_emoji_id);
        let Some(new) = new else {
            let removed = old.map(emoji).unwrap_or_default();
            return with(keys::ADMIN_LOG_REMOVED_STATUS, &[("emoji", removed)]);
        };
        let key = match (old.is_some(), new.expiration_date > 0) {
            (false, false) => keys::ADMIN_LOG_SET_STATUS,
            (false, true) => keys::ADMIN_LOG_SET_STATUS_UNTIL,
            (true, false) => keys::ADMIN_LOG_CHANGE_STATUS,
            (true, true) => keys::ADMIN_LOG_CHANGE_STATUS_UNTIL,
        };
        with(
            key,
            &[
                ("previous", old.map(emoji).unwrap_or_default()),
                ("emoji", emoji(new)),
                ("date", RichText::plain(self.date(new.expiration_date))),
            ],
        )
    }

    fn topic(&self, topic: Option<&ForumTopicInfoUpdate>) -> RichText {
        let mut name = topic_name(topic);
        if let Some(topic) = topic {
            // First, so the icon's own entity stays inside the link.
            name.entities.insert(
                0,
                TextEntity {
                    utf8_start: 0,
                    utf8_end: name.text.len(),
                    kind: TextEntityKind::TextUrl {
                        url: format!(
                            "https://t.me/c/{}/{}",
                            self.supergroup_id, topic.forum_topic_id
                        ),
                    },
                },
            );
        }
        name
    }
}

/// The one username `new` has over `old`, when it has exactly one more.
fn added<'a>(old: &[String], new: &'a [String]) -> Option<&'a String> {
    (new.len() == old.len() + 1)
        .then(|| new.iter().find(|name| !old.contains(name)))
        .flatten()
}

/// The link's name, or the link itself without what every link starts
/// with. A link TDLib hides the end of ("…") can't be opened.
fn invite_link(link: Option<&ParsedChatInviteLink>) -> RichText {
    let Some(link) = link else {
        return RichText::default();
    };
    let url = link.invite_link.as_str();
    let label = if link.name.is_empty() {
        url.trim_start_matches("https://")
            .trim_start_matches("t.me/joinchat/")
    } else {
        link.name.as_str()
    };
    if url.ends_with('…') || url.ends_with("...") {
        RichText::plain(label)
    } else {
        RichText::link(label, url)
    }
}

fn reaction(reaction: &ReactionType) -> Option<RichText> {
    match reaction {
        ReactionType::Emoji { emoji } => Some(RichText::plain(emoji.as_str())),
        ReactionType::CustomEmoji { custom_emoji_id } => {
            Some(RichText::custom_emoji(*custom_emoji_id))
        }
        ReactionType::Paid => Some(RichText::plain("⭐")),
        ReactionType::Unknown => None,
    }
}

fn topic_name(topic: Option<&ForumTopicInfoUpdate>) -> RichText {
    let Some(topic) = topic else {
        return RichText::default();
    };
    if topic.is_general {
        return RichText::plain(format!("# {}", topic.name));
    }
    if topic.icon_custom_emoji_id == 0 {
        return RichText::plain(topic.name.as_str());
    }
    let mut name = RichText::custom_emoji(topic.icon_custom_emoji_id);
    name.push_str(" ");
    name.push_str(&topic.name);
    name
}

/// Fills a line's tags: the actor is already in.
type With<'a> = &'a dyn Fn(Key, &[(&str, RichText)]) -> RichText;

/// The colour line, the background emoji line, or both: `keys` are
/// changed colour, set, changed and removed emoji.
fn colour_lines(
    with: With<'_>,
    colours: (i32, i32),
    emoji: (i64, i64),
    [colour, set, change, removed]: [Key; 4],
) -> RichText {
    let mut lines = Vec::new();
    if colours.0 != colours.1 {
        let id = |id: i32| RichText::plain(format!("#{}", id.saturating_add(1)));
        lines.push(with(
            colour,
            &[("previous", id(colours.0)), ("color", id(colours.1))],
        ));
    }
    let icon = RichText::custom_emoji;
    match emoji {
        (old, new) if old == new => {}
        (0, new) => lines.push(with(set, &[("emoji", icon(new))])),
        (old, 0) => lines.push(with(removed, &[("emoji", icon(old))])),
        (old, new) => lines.push(with(
            change,
            &[("previous", icon(old)), ("emoji", icon(new))],
        )),
    }
    RichText::joined(&lines, "\n")
}

#[cfg(test)]
#[path = "event_log_lines_tests.rs"]
mod tests;
