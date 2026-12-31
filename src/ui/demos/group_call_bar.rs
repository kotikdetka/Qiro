//! Screenshot demo: the main window's bar for a joined voice chat, for the
//! tooltips of its icon-only mute and leave buttons (hover with
//! `QIRO_DEMO_CLICK=m:x,y`; injected, no live Telegram, no call).
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use qiro::state::{ActiveGroupCall, SupergroupMembersFetch, VideoChatInfo};
use qiro::telegram::envelope::{
    ChatKind, ChatPermissions, MemberStatus, MessageSender, ParsedChatMember,
    ParsedGroupCallParticipant,
};

register_demos![
    DemoSpec::chats(
        "ready-group-call-bar",
        "screenshot demo — joined voice chat bar in the main window"
    )
    .setup(QiroApp::demo_group_call_bar),
    DemoSpec::chats(
        "ready-group-call-window",
        "screenshot demo — the voice chat window with its members (QIRO_DEMO_CAPTURE_WINDOWS=1; QIRO_DEMO_MUTED=1 for your own mute)"
    )
    .setup(QiroApp::demo_group_call_window),
    DemoSpec::chats(
        "ready-group-call-invite",
        "screenshot demo — the voice chat window with its invite box (QIRO_DEMO_CAPTURE_WINDOWS=1; QIRO_DEMO_BOX=0 for the window alone)"
    )
    .setup(QiroApp::demo_group_call_invite)
];

/// Who is in the voice chat; the first one is you.
const MEMBERS: &[(i64, &str)] = &[
    (4601, "Alex"),
    (4602, "Maya Cohen"),
    (4603, "Daniel Katz"),
    (4604, "Yael Dagan"),
    (4605, "Omer Ben David"),
    (4606, "Dana Levi"),
    (4607, "Tamar Golan"),
];

/// Members of the group who aren't in the call, then contacts outside it.
const GROUP_ONLY: &[(i64, &str)] = &[(4611, "Lior Avraham"), (4612, "Noam Shapiro")];
const CONTACTS: &[(i64, &str)] = &[
    (4621, "Анна Белова"),
    (4622, "Илья Громов"),
    (4623, "Shira Levin"),
    (4624, "Eitan Mor"),
    (4625, "Михаил Орлов"),
    (4626, "Noa Peretz"),
];

impl QiroApp {
    /// The call of a group you may add people to, with its invite box.
    fn demo_group_call_invite(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.demo_group_call_window(window, cx);
        let sink: std::sync::Arc<dyn qiro::diagnostics::DiagnosticSink> = self.demo_ui.sink.clone();
        if let Some(session) = self.demo_session.as_mut() {
            self.demo_ui
                .seq
                .store(session.last_seq, std::sync::atomic::Ordering::SeqCst);
            for (id, name) in GROUP_ONLY.iter().chain(CONTACTS) {
                let update = format!(
                    r#"{{"@type":"updateUser","user":{{"id":{id},"first_name":"{name}","status":{{"@type":"userStatusRecently"}},"type":{{"@type":"userTypeRegular"}}}}}}"#
                );
                if let Some(owned) =
                    qiro::telegram::client::copy_and_parse(&update, &self.demo_ui.seq, &sink)
                {
                    session.apply(owned);
                }
            }
            session
                .users_state
                .contacts
                .insert_data_if_missing(Vec::new);
            if let Some(contacts) = session.users_state.contacts.data_mut() {
                contacts.extend(CONTACTS.iter().map(|(id, _)| *id));
                contacts.push(4611);
            }
            let Some(chat_id) = session.chats.keys().min().copied() else {
                return;
            };
            if let Some(chat) = session.chats.get_mut(&chat_id) {
                chat.kind = ChatKind::BasicGroup {
                    basic_group_id: 4400,
                };
                chat.title = "Weekly sync".into();
                chat.permissions = Some(ChatPermissions {
                    can_invite_users: true,
                    ..ChatPermissions::default()
                });
                chat.video_chat = Some(VideoChatInfo {
                    group_call_id: 4401,
                    has_participants: true,
                    default_participant_id: None,
                });
            }
            let members: Vec<ParsedChatMember> = MEMBERS
                .iter()
                .skip(1)
                .chain(GROUP_ONLY)
                .map(|(user_id, _)| ParsedChatMember {
                    member_id: MessageSender::User { user_id: *user_id },
                    standing: MemberStatus::Member,
                    tag: String::new(),
                    inviter_user_id: 0,
                    joined_chat_date: 0,
                })
                .collect();
            session.groups.basic_group_members.insert(
                chat_id,
                SupergroupMembersFetch::Loaded {
                    total_count: members.len() as i32,
                    members,
                },
            );
        }
        if std::env::var("QIRO_DEMO_BOX").as_deref() != Ok("0") {
            self.open_group_call_invite(cx);
        }
        cx.notify();
    }

    fn demo_group_call_bar(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(session) = self.demo_session.as_mut() {
            session.calls.active_group_call = Some(ActiveGroupCall {
                is_joined: true,
                is_video_chat: true,
                participant_count: 12,
                title: "Weekly sync".into(),
                ..ActiveGroupCall::fresh(4401)
            });
        }
        cx.notify();
    }

    fn demo_group_call_window(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let sink: std::sync::Arc<dyn qiro::diagnostics::DiagnosticSink> = self.demo_ui.sink.clone();
        if let Some(session) = self.demo_session.as_mut() {
            self.demo_ui
                .seq
                .store(session.last_seq, std::sync::atomic::Ordering::SeqCst);
            for (id, name) in MEMBERS {
                let update = format!(
                    r#"{{"@type":"updateUser","user":{{"id":{id},"first_name":"{name}","type":{{"@type":"userTypeRegular"}}}}}}"#
                );
                if let Some(owned) =
                    qiro::telegram::client::copy_and_parse(&update, &self.demo_ui.seq, &sink)
                {
                    session.apply(owned);
                }
            }
            let ids: Vec<i64> = MEMBERS.iter().map(|(id, _)| *id).collect();
            let member = |(at, user_id): (usize, i64)| {
                let me = at == 0;
                ParsedGroupCallParticipant {
                    is_current_user: me,
                    is_speaking: at == 1,
                    is_hand_raised: at == 2,
                    can_unmute_self: at != 3,
                    is_muted_for_all_users: at >= 2,
                    can_be_muted_for_all_users: !me,
                    volume_level: if at == 4 { 6_500 } else { 10_000 },
                    order: format!("{:02}", 50 - at),
                    ..ParsedGroupCallParticipant::unknown(MessageSender::User { user_id })
                }
            };
            session.calls.active_group_call = Some(ActiveGroupCall {
                is_joined: true,
                is_video_chat: true,
                can_be_managed: true,
                can_enable_video: true,
                are_messages_allowed: true,
                is_muted_self: std::env::var_os("QIRO_DEMO_MUTED").is_some(),
                participant_count: ids.len() as i32,
                title: "Weekly sync".into(),
                participants: ids
                    .into_iter()
                    .enumerate()
                    .map(member)
                    .collect::<Vec<_>>()
                    .into(),
                loaded_all_participants: true,
                ..ActiveGroupCall::fresh(4401)
            });
        }
        cx.notify();
    }
}
