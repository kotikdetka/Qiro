//! Screenshot demo: the poll box with its settings section.
//! `QIRO_DEMO_POLL` is `settings` (a group, Limit Duration on, to the
//! last row), `channel` (a channel: subscribers and country rows),
//! `quiz` (Set Correct Answer on) or `deadline` (the custom deadline box).

use super::*;
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use qiro::poll::PollClose;

register_demos![DemoSpec::chat_list("ready-poll-settings").setup(QiroApp::demo_poll_settings)];

impl QiroApp {
    fn demo_poll_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mode = std::env::var("QIRO_DEMO_POLL").unwrap_or_default();
        let channel = mode == "channel";
        if let Some(session) = self.demo_session.as_mut() {
            let chat = if channel { 13 } else { 11 };
            if channel && let Some(chat) = session.chats.get_mut(&13) {
                chat.assume_member_status(Some(
                    qiro::telegram::envelope::ChannelMemberStatus::Creator,
                ));
            }
            session.open_chat(qiro::ids::ChatId(chat));
        }
        // The box is the chat's (`ChatUi`): the view takes the chat first.
        self.sync_chat_ui(cx);
        self.open_poll_dialog(window, cx);
        let Some(dialog) = self.chat_ui.poll_dialog.as_mut() else {
            return;
        };
        match mode.as_str() {
            "quiz" => dialog.set_quiz(true),
            "channel" => {
                dialog.set_limit_by_country(true);
                dialog.set_country_codes(vec!["US".into(), "GB".into()]);
            }
            _ => {
                dialog.set_limit_duration(true);
                dialog.set_close(PollClose::Period(8 * 3600));
            }
        }
        if mode == "deadline" {
            self.open_poll_deadline_box(window, cx);
        }
    }
}
