//! Screenshot demo: the main window's bar for a joined voice chat, for the
//! tooltips of its icon-only mute and leave buttons (hover with
//! `QIRO_DEMO_CLICK=m:x,y`; injected, no live Telegram, no call).
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use qiro::state::ActiveGroupCall;
use qiro::telegram::envelope::{MessageSender, ParsedGroupCallParticipant};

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
    .setup(QiroApp::demo_group_call_window)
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

impl QiroApp {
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
