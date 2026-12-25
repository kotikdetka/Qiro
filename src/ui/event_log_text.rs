//! Recent actions: the parsed events turned into the rows of the list. The
//! wording is `qiro::event_log_lines`; here come the names, the pictures
//! and the day labels.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::event_log_rows::LogEntry;
use qiro::event_log_lines::{LogContext, LogName, event_line};
use qiro::ids::ChatId;
use qiro::local_time::{civil_local, day_label, hhmm, now_unix};
use qiro::telegram::envelope::{MessageSender, ParsedChatEvent};

impl QiroApp {
    /// Rows for events listed oldest first. A day label goes on the first
    /// row of each day, as the chat history groups its messages.
    pub(super) fn event_log_entries(
        &self,
        chat_id: ChatId,
        events: &[ParsedChatEvent],
    ) -> Vec<LogEntry> {
        let Some(session) = self.session() else {
            return Vec::new();
        };
        let chat = session.chats.get(&chat_id.0);
        let now = civil_local(now_unix());
        let names = |sender: &MessageSender| LogName {
            name: self.group_call_participant_name(sender),
            username: match sender {
                MessageSender::User { user_id } => {
                    session.user(*user_id).map(|user| user.username.clone())
                }
                MessageSender::Chat { chat_id } => session
                    .chat_usernames(ChatId(*chat_id))
                    .and_then(|names| names.active.first().cloned()),
            },
        };
        let context = LogContext {
            is_channel: chat.is_some_and(|chat| chat.is_channel()),
            my_id: session.my_user_id.unwrap_or_default(),
            supergroup_id: session.chat_supergroup(chat_id).unwrap_or_default(),
            anyone_can_invite: chat
                .and_then(|chat| chat.permissions)
                .is_some_and(|permissions| permissions.can_invite_users),
            now,
            names: &names,
        };
        let mut entries = Vec::with_capacity(events.len());
        let mut last_day = None;
        for event in events {
            let Some(shown) = event_line(event, &context) else {
                continue;
            };
            let at = civil_local(i64::from(event.date));
            let day = at.day_number();
            let label = (last_day != Some(day)).then(|| day_label(&at, &now));
            last_day = Some(day);
            let photo = match &event.member_id {
                MessageSender::User { user_id } => session
                    .user_photo_path(*user_id)
                    .map(std::path::PathBuf::from),
                MessageSender::Chat { .. } => None,
            };
            entries.push(LogEntry {
                id: event.id,
                day: label,
                time: hhmm(&at),
                shown,
                actor: self.group_call_participant_name(&event.member_id),
                photo,
            });
        }
        entries
    }
}
