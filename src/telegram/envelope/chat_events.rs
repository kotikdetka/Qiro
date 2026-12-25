use super::*;
use serde_json::Value;

/// A message inside a `chatEvent*` action.
#[derive(Debug, Clone, PartialEq)]
pub struct EventMessage {
    pub id: i64,
    /// Who sent it; `None` when TDLib's object names nobody.
    pub sender: Option<MessageSender>,
    pub content: MessageContent,
    /// The files its media names: an edit that swaps the media changes them.
    pub files: Vec<crate::ids::FileId>,
}

/// `emojiStatus`: what the log draws of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventEmojiStatus {
    pub custom_emoji_id: i64,
    /// 0 when it never expires.
    pub expiration_date: i32,
}

/// `ChatEventAction` (`schema/td_api.tl`): every constructor the schema
/// has. One a newer TDLib adds is `Unsupported` with its name.
#[derive(Debug, Clone, PartialEq)]
pub enum ChatEventAction {
    MessageEdited {
        old: Box<EventMessage>,
        new: Box<EventMessage>,
    },
    MessageDeleted {
        message: Box<EventMessage>,
        /// The anti-spam filter deleted it and the admin may say it was
        /// wrong.
        can_report_false_positive: bool,
    },
    MessagePinned(Box<EventMessage>),
    MessageUnpinned(Box<EventMessage>),
    PollStopped(Box<EventMessage>),
    MemberJoined,
    MemberJoinedByInviteLink {
        link: Option<Box<ParsedChatInviteLink>>,
        via_folder: bool,
    },
    MemberJoinedByRequest {
        approver_user_id: i64,
        /// `None` for a request sent from the public chat itself.
        link: Option<Box<ParsedChatInviteLink>>,
    },
    MemberInvited {
        user_id: i64,
        status: MemberStatus,
    },
    MemberLeft,
    MemberPromoted {
        user_id: i64,
        old_status: MemberStatus,
        new_status: MemberStatus,
    },
    /// Restrictions, bans and their reversals.
    MemberRestricted {
        member_id: MessageSender,
        old_status: MemberStatus,
        new_status: MemberStatus,
        /// When the ban ends; 0 for never, or when it is no ban.
        banned_until: i32,
    },
    MemberTagChanged {
        user_id: i64,
        old: String,
        new: String,
    },
    MemberSubscriptionExtended {
        user_id: i64,
        until: i32,
    },
    AvailableReactionsChanged(ChatAvailableReactions),
    BackgroundChanged,
    DescriptionChanged {
        old: String,
        new: String,
    },
    EmojiStatusChanged {
        old: Option<EventEmojiStatus>,
        new: Option<EventEmojiStatus>,
    },
    LinkedChatChanged {
        new_chat_id: i64,
    },
    /// The new address; `None` when the location was removed.
    LocationChanged(Option<String>),
    MessageAutoDeleteTimeChanged {
        old: i32,
        new: i32,
    },
    PermissionsChanged {
        old: ChatPermissions,
        new: ChatPermissions,
    },
    PhotoChanged {
        removed: bool,
    },
    SlowModeDelayChanged(i32),
    StickerSetChanged {
        new_set_id: i64,
    },
    CustomEmojiStickerSetChanged {
        new_set_id: i64,
    },
    TitleChanged {
        new: String,
    },
    UsernameChanged {
        old: String,
        new: String,
    },
    ActiveUsernamesChanged {
        old: Vec<String>,
        new: Vec<String>,
    },
    AccentColorChanged {
        old_color: i32,
        new_color: i32,
        old_emoji: i64,
        new_emoji: i64,
    },
    /// Colour ids are -1 when the profile has none.
    ProfileAccentColorChanged {
        old_color: i32,
        new_color: i32,
        old_emoji: i64,
        new_emoji: i64,
    },
    HasProtectedContentToggled(bool),
    InvitesToggled(bool),
    IsAllHistoryAvailableToggled(bool),
    HasAggressiveAntiSpamToggled(bool),
    SignMessagesToggled(bool),
    ShowMessageSenderToggled(bool),
    AutomaticTranslationToggled(bool),
    InviteLinkEdited {
        old: Option<Box<ParsedChatInviteLink>>,
        new: Option<Box<ParsedChatInviteLink>>,
    },
    InviteLinkRevoked(Option<Box<ParsedChatInviteLink>>),
    InviteLinkDeleted(Option<Box<ParsedChatInviteLink>>),
    VideoChatCreated,
    VideoChatEnded,
    VideoChatMuteNewParticipantsToggled(bool),
    VideoChatParticipantIsMutedToggled {
        participant_id: MessageSender,
        is_muted: bool,
    },
    VideoChatParticipantVolumeLevelChanged {
        participant_id: MessageSender,
        /// Hundredths of a percent, 1 to 20000.
        volume_level: i32,
    },
    IsForumToggled(bool),
    ForumTopicCreated(Option<Box<ForumTopicInfoUpdate>>),
    ForumTopicEdited {
        old: Option<Box<ForumTopicInfoUpdate>>,
        new: Option<Box<ForumTopicInfoUpdate>>,
    },
    ForumTopicToggleIsClosed(Option<Box<ForumTopicInfoUpdate>>),
    ForumTopicToggleIsHidden(Option<Box<ForumTopicInfoUpdate>>),
    ForumTopicDeleted(Option<Box<ForumTopicInfoUpdate>>),
    /// Unpinned when there is no new topic.
    ForumTopicPinned {
        old: Option<Box<ForumTopicInfoUpdate>>,
        new: Option<Box<ForumTopicInfoUpdate>>,
    },
    Unsupported {
        type_name: String,
    },
}

/// `chatEvent id:int64 date:int32 member_id:MessageSender action:ChatEventAction = ChatEvent;`
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedChatEvent {
    pub id: i64,
    pub date: i32,
    pub member_id: MessageSender,
    pub action: ChatEventAction,
}

fn event_message(value: Option<&Value>) -> Box<EventMessage> {
    let (content, files) = parse_content(value.and_then(|message| message.get("content")));
    Box::new(EventMessage {
        id: value
            .and_then(|message| int53(message.get("id")).ok())
            .unwrap_or(0),
        sender: value.and_then(|message| parse_message_sender(message.get("sender_id")).ok()),
        content,
        files: files.iter().map(|file| file.id).collect(),
    })
}

fn event_emoji_status(value: Option<&Value>) -> Option<EventEmojiStatus> {
    let status = value.filter(|value| !value.is_null())?;
    let kind = status.get("type")?;
    let custom_emoji_id =
        int64(kind.get("custom_emoji_id")).or_else(|| int64(kind.get("model_custom_emoji_id")))?;
    Some(EventEmojiStatus {
        custom_emoji_id,
        expiration_date: int_field(status, "expiration_date"),
    })
}

fn int_field(value: &Value, field: &str) -> i32 {
    int53(value.get(field)).unwrap_or(0).sat_i32()
}

fn id_field(value: &Value, field: &str) -> i64 {
    int53(value.get(field)).unwrap_or(0)
}

/// An int64 id, sent as a string.
fn long_field(value: &Value, field: &str) -> i64 {
    int64(value.get(field)).unwrap_or(0)
}

fn bool_field(value: &Value, field: &str) -> bool {
    value.get(field).and_then(Value::as_bool).unwrap_or(false)
}

fn string_field(value: &Value, field: &str) -> String {
    value
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn strings_field(value: &Value, field: &str) -> Vec<String> {
    value
        .get(field)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|name| name.as_str().map(str::to_owned))
        .collect()
}

/// `chatEventAction` object → typed action.
pub(crate) fn parse_chat_event_action(value: Option<&Value>) -> ChatEventAction {
    use ChatEventAction as A;
    let Some(value) = value else {
        return A::Unsupported {
            type_name: String::new(),
        };
    };
    let message = |field: &str| event_message(value.get(field));
    let status =
        |field: &str| parse_member_status(value.get(field)).unwrap_or(MemberStatus::Unknown);
    let link = |field: &str| parse_chat_invite_link(value.get(field)).map(Box::new);
    let topic = |field: &str| {
        value
            .get(field)
            .and_then(parse_forum_topic_info)
            .map(Box::new)
    };
    let sender = |field: &str| {
        parse_message_sender(value.get(field)).unwrap_or(MessageSender::User { user_id: 0 })
    };
    let permissions = |field: &str| parse_chat_permissions(value.get(field)).unwrap_or_default();
    let flag = |field: &str| bool_field(value, field);
    let text = |field: &str| string_field(value, field);
    let is_set = |field: &str| value.get(field).is_some_and(|value| !value.is_null());
    let type_name = string_field(value, "@type");
    match type_name.as_str() {
        "chatEventMessageEdited" => A::MessageEdited {
            old: message("old_message"),
            new: message("new_message"),
        },
        "chatEventMessageDeleted" => A::MessageDeleted {
            message: message("message"),
            can_report_false_positive: flag("can_report_anti_spam_false_positive"),
        },
        "chatEventMessagePinned" => A::MessagePinned(message("message")),
        "chatEventMessageUnpinned" => A::MessageUnpinned(message("message")),
        "chatEventPollStopped" => A::PollStopped(message("message")),
        "chatEventMemberJoined" => A::MemberJoined,
        "chatEventMemberJoinedByInviteLink" => A::MemberJoinedByInviteLink {
            link: link("invite_link"),
            via_folder: flag("via_chat_folder_invite_link"),
        },
        "chatEventMemberJoinedByRequest" => A::MemberJoinedByRequest {
            approver_user_id: id_field(value, "approver_user_id"),
            link: link("invite_link"),
        },
        "chatEventMemberInvited" => A::MemberInvited {
            user_id: id_field(value, "user_id"),
            status: status("status"),
        },
        "chatEventMemberLeft" => A::MemberLeft,
        "chatEventMemberPromoted" => A::MemberPromoted {
            user_id: id_field(value, "user_id"),
            old_status: status("old_status"),
            new_status: status("new_status"),
        },
        "chatEventMemberRestricted" => A::MemberRestricted {
            member_id: sender("member_id"),
            old_status: status("old_status"),
            new_status: status("new_status"),
            banned_until: value
                .get("new_status")
                .map_or(0, |status| int_field(status, "banned_until_date")),
        },
        "chatEventMemberTagChanged" => A::MemberTagChanged {
            user_id: id_field(value, "user_id"),
            old: text("old_tag"),
            new: text("new_tag"),
        },
        "chatEventMemberSubscriptionExtended" => A::MemberSubscriptionExtended {
            user_id: id_field(value, "user_id"),
            until: value
                .get("new_status")
                .map_or(0, |status| int_field(status, "member_until_date")),
        },
        "chatEventAvailableReactionsChanged" => A::AvailableReactionsChanged(
            parse_chat_available_reactions(value.get("new_available_reactions")).unwrap_or(
                ChatAvailableReactions::Some {
                    reactions: Vec::new(),
                    max_reaction_count: 0,
                },
            ),
        ),
        "chatEventBackgroundChanged" => A::BackgroundChanged,
        "chatEventDescriptionChanged" => A::DescriptionChanged {
            old: text("old_description"),
            new: text("new_description"),
        },
        "chatEventEmojiStatusChanged" => A::EmojiStatusChanged {
            old: event_emoji_status(value.get("old_emoji_status")),
            new: event_emoji_status(value.get("new_emoji_status")),
        },
        "chatEventLinkedChatChanged" => A::LinkedChatChanged {
            new_chat_id: id_field(value, "new_linked_chat_id"),
        },
        "chatEventLocationChanged" => A::LocationChanged(
            value
                .get("new_location")
                .filter(|location| !location.is_null())
                .map(|location| string_field(location, "address")),
        ),
        "chatEventMessageAutoDeleteTimeChanged" => A::MessageAutoDeleteTimeChanged {
            old: int_field(value, "old_message_auto_delete_time"),
            new: int_field(value, "new_message_auto_delete_time"),
        },
        "chatEventPermissionsChanged" => A::PermissionsChanged {
            old: permissions("old_permissions"),
            new: permissions("new_permissions"),
        },
        "chatEventPhotoChanged" => A::PhotoChanged {
            removed: !is_set("new_photo"),
        },
        "chatEventSlowModeDelayChanged" => {
            A::SlowModeDelayChanged(int_field(value, "new_slow_mode_delay"))
        }
        "chatEventStickerSetChanged" => A::StickerSetChanged {
            new_set_id: long_field(value, "new_sticker_set_id"),
        },
        "chatEventCustomEmojiStickerSetChanged" => A::CustomEmojiStickerSetChanged {
            new_set_id: long_field(value, "new_sticker_set_id"),
        },
        "chatEventTitleChanged" => A::TitleChanged {
            new: text("new_title"),
        },
        "chatEventUsernameChanged" => A::UsernameChanged {
            old: text("old_username"),
            new: text("new_username"),
        },
        "chatEventActiveUsernamesChanged" => A::ActiveUsernamesChanged {
            old: strings_field(value, "old_usernames"),
            new: strings_field(value, "new_usernames"),
        },
        "chatEventAccentColorChanged" => A::AccentColorChanged {
            old_color: int_field(value, "old_accent_color_id"),
            new_color: int_field(value, "new_accent_color_id"),
            old_emoji: long_field(value, "old_background_custom_emoji_id"),
            new_emoji: long_field(value, "new_background_custom_emoji_id"),
        },
        "chatEventProfileAccentColorChanged" => A::ProfileAccentColorChanged {
            old_color: int_field(value, "old_profile_accent_color_id"),
            new_color: int_field(value, "new_profile_accent_color_id"),
            old_emoji: long_field(value, "old_profile_background_custom_emoji_id"),
            new_emoji: long_field(value, "new_profile_background_custom_emoji_id"),
        },
        "chatEventHasProtectedContentToggled" => {
            A::HasProtectedContentToggled(flag("has_protected_content"))
        }
        "chatEventInvitesToggled" => A::InvitesToggled(flag("can_invite_users")),
        "chatEventIsAllHistoryAvailableToggled" => {
            A::IsAllHistoryAvailableToggled(flag("is_all_history_available"))
        }
        "chatEventHasAggressiveAntiSpamEnabledToggled" => {
            A::HasAggressiveAntiSpamToggled(flag("has_aggressive_anti_spam_enabled"))
        }
        "chatEventSignMessagesToggled" => A::SignMessagesToggled(flag("sign_messages")),
        "chatEventShowMessageSenderToggled" => {
            A::ShowMessageSenderToggled(flag("show_message_sender"))
        }
        "chatEventAutomaticTranslationToggled" => {
            A::AutomaticTranslationToggled(flag("has_automatic_translation"))
        }
        "chatEventInviteLinkEdited" => A::InviteLinkEdited {
            old: link("old_invite_link"),
            new: link("new_invite_link"),
        },
        "chatEventInviteLinkRevoked" => A::InviteLinkRevoked(link("invite_link")),
        "chatEventInviteLinkDeleted" => A::InviteLinkDeleted(link("invite_link")),
        "chatEventVideoChatCreated" => A::VideoChatCreated,
        "chatEventVideoChatEnded" => A::VideoChatEnded,
        "chatEventVideoChatMuteNewParticipantsToggled" => {
            A::VideoChatMuteNewParticipantsToggled(flag("mute_new_participants"))
        }
        "chatEventVideoChatParticipantIsMutedToggled" => A::VideoChatParticipantIsMutedToggled {
            participant_id: sender("participant_id"),
            is_muted: flag("is_muted"),
        },
        "chatEventVideoChatParticipantVolumeLevelChanged" => {
            A::VideoChatParticipantVolumeLevelChanged {
                participant_id: sender("participant_id"),
                volume_level: int_field(value, "volume_level"),
            }
        }
        "chatEventIsForumToggled" => A::IsForumToggled(flag("is_forum")),
        "chatEventForumTopicCreated" => A::ForumTopicCreated(topic("topic_info")),
        "chatEventForumTopicEdited" => A::ForumTopicEdited {
            old: topic("old_topic_info"),
            new: topic("new_topic_info"),
        },
        "chatEventForumTopicToggleIsClosed" => A::ForumTopicToggleIsClosed(topic("topic_info")),
        "chatEventForumTopicToggleIsHidden" => A::ForumTopicToggleIsHidden(topic("topic_info")),
        "chatEventForumTopicDeleted" => A::ForumTopicDeleted(topic("topic_info")),
        "chatEventForumTopicPinned" => A::ForumTopicPinned {
            old: topic("old_topic_info"),
            new: topic("new_topic_info"),
        },
        _ => A::Unsupported { type_name },
    }
}

/// Events whose `member_id` (the actor) fails to parse are dropped rather
/// than misattributed; `id` and `date` are required.
pub(crate) fn parse_chat_event(value: &Value) -> Option<ParsedChatEvent> {
    Some(ParsedChatEvent {
        id: int53(value.get("id")).ok()?,
        date: int53(value.get("date")).ok()?.sat_i32(),
        member_id: parse_message_sender(value.get("member_id")).ok()?,
        action: parse_chat_event_action(value.get("action")),
    })
}
