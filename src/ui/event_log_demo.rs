//! `ready-event-log`: the recent-actions page of a channel the viewer
//! administers, with a first page loaded and older events still to come
//! (the spinner row at the end). `QIRO_DEMO_EVENT_LOG=exhausted` shows
//! the end of the log without the spinner, `=empty` a log with no events. Injected, no live Telegram.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::demo::seed_ready_chats_session;
use super::dialogs::group_admin_settings::GroupSettingsView;
use super::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use qiro::diagnostics::{DiagnosticSink, MemorySink};
use qiro::ids::ChatId;
use qiro::local_time::now_unix;
use qiro::state::{GroupsPurpose, RequestPurpose, Session};
use qiro::telegram::client::copy_and_parse;
use qiro::telegram::envelope::ChannelMemberStatus;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

register_demos![
    DemoSpec::ready(
        "ready-event-log",
        seed_event_log_session,
        "screenshot demo — a channel's recent actions (injected, no live Telegram)"
    )
    .setup(QiroApp::demo_event_log),
];

const CHANNEL: ChatId = ChatId(13);

/// One event of each group of kinds, in turn.
const SETTINGS: [&str; 12] = [
    r#"{"@type":"chatEventMemberPromoted","user_id":21,"old_status":{"@type":"chatMemberStatusMember"},"new_status":{"@type":"chatMemberStatusAdministrator","can_be_edited":true,"rights":{"@type":"chatAdministratorRights","can_change_info":true,"can_post_messages":true,"can_pin_messages":true}}}"#,
    r#"{"@type":"chatEventDescriptionChanged","old_description":"News","new_description":"News and release notes"}"#,
    r#"{"@type":"chatEventMemberRestricted","member_id":{"@type":"messageSenderUser","user_id":21},"old_status":{"@type":"chatMemberStatusMember"},"new_status":{"@type":"chatMemberStatusBanned","banned_until_date":1900000000}}"#,
    r#"{"@type":"chatEventUsernameChanged","old_username":"qiro_old","new_username":"qiro_news"}"#,
    r#"{"@type":"chatEventAvailableReactionsChanged","new_available_reactions":{"@type":"chatAvailableReactionsSome","reactions":[{"@type":"reactionTypeEmoji","emoji":"👍"},{"@type":"reactionTypeEmoji","emoji":"🔥"}],"max_reaction_count":11}}"#,
    r#"{"@type":"chatEventMemberJoined"}"#,
    r#"{"@type":"chatEventTitleChanged","old_title":"News","new_title":"Qiro News"}"#,
    r#"{"@type":"chatEventMessageAutoDeleteTimeChanged","old_message_auto_delete_time":0,"new_message_auto_delete_time":604800}"#,
    r#"{"@type":"chatEventSignMessagesToggled","sign_messages":true}"#,
    r#"{"@type":"chatEventPhotoChanged","new_photo":{"@type":"chatPhoto"}}"#,
    r#"{"@type":"chatEventVideoChatCreated","group_call_id":1}"#,
    r#"{"@type":"chatEventMemberLeft"}"#,
];

fn event(id: i64, minutes_ago: i64, actor: i64, action: &str) -> String {
    let date = now_unix() - minutes_ago * 60;
    format!(
        r#"{{"@type":"chatEvent","id":{id},"date":{date},"member_id":{{"@type":"messageSenderUser","user_id":{actor}}},"action":{action}}}"#
    )
}

fn message(id: i64, text: &str) -> String {
    format!(
        r#"{{"@type":"message","id":{id},"chat_id":13,"date":1700000000,"content":{{"@type":"messageText","text":{{"@type":"formattedText","text":"{text}","entities":[]}}}}}}"#
    )
}

fn seed_event_log_session(sink: Arc<MemorySink>) -> Session {
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    let mut session = seed_ready_chats_session(sink);
    let seq = AtomicU64::new(session.last_seq);
    for json in [
        r#"{"@type":"updateUser","user":{"id":21,"first_name":"Maya","last_name":"Chen","accent_color_id":2,"type":{"@type":"userTypeRegular"}}}"#,
        r#"{"@type":"updateUser","user":{"id":22,"first_name":"Leo","last_name":"Park","accent_color_id":5,"type":{"@type":"userTypeRegular"}}}"#,
    ] {
        if let Some(owned) = copy_and_parse(json, &seq, &dyn_sink) {
            session.apply(owned);
        }
    }
    if let Some(chat) = session.chats.get_mut(&CHANNEL.0) {
        chat.set_member_status(ChannelMemberStatus::Administrator, None);
    }
    let texts = [
        "Release notes are up. Questions welcome below.",
        "Maintenance tonight at 22:00 UTC.",
        "Welcome to the channel, everyone.",
        "Poll closes on Friday.",
    ];
    let mut events = Vec::new();
    let count = match std::env::var("QIRO_DEMO_EVENT_LOG").as_deref() {
        Ok("exhausted") => 48,
        Ok("empty") => 0,
        _ => 100,
    };
    for ix in 0..count {
        let id = 1_000 - ix;
        let actor = if ix % 3 == 0 { 22 } else { 21 };
        let text = texts.get(usize::try_from(ix).unwrap_or(0) % texts.len());
        let text = text.copied().unwrap_or_default();
        let action = match ix % 4 {
            0 => SETTINGS
                .get(usize::try_from(ix / 4).unwrap_or(0) % SETTINGS.len())
                .copied()
                .unwrap_or_default()
                .to_string(),
            1 => format!(
                r#"{{"@type":"chatEventMessageEdited","old_message":{},"new_message":{}}}"#,
                message(300 + ix, "Draft"),
                message(300 + ix, text)
            ),
            2 => format!(
                r#"{{"@type":"chatEventMessageDeleted","message":{},"can_report_anti_spam_false_positive":true}}"#,
                message(400 + ix, text)
            ),
            _ => format!(
                r#"{{"@type":"chatEventMessagePinned","message":{}}}"#,
                message(500 + ix, text)
            ),
        };
        events.push(event(id, 3 + ix * 7, actor, &action));
    }
    let extra = session.request(
        RequestPurpose::Groups(GroupsPurpose::GetChatEventLog { from_event_id: 0 }),
        Some(CHANNEL),
    );
    // The log only takes the page its stage holds, as the driver records it.
    session.groups.event_log_sent(CHANNEL.0, extra, false, true);
    let json = format!(
        r#"{{"@type":"chatEvents","@extra":"{}","events":[{}]}}"#,
        extra.0,
        events.join(",")
    );
    if let Some(owned) = copy_and_parse(&json, &seq, &dyn_sink) {
        session.apply(owned);
    }
    session
}

impl QiroApp {
    fn demo_event_log(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ensure_event_log_search(CHANNEL, window, cx);
        self.open_group_settings_view(CHANNEL, GroupSettingsView::RecentActions, cx);
    }
}
