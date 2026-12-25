//! Join requests: the guard bot's app opens for its check, closes when
//! Telegram decides, and a toast tells the answer (tdesktop
//! `processRequestResultUpdate`, `bot_attach_web_view.cpp`).

use super::PendingOpen;
use crate::ui::QiroApp;
use crate::ui::links_state::{PendingOpen as OpenChat, ResolvedStep};
use crate::ui::status_note::StatusNote;
use gpui_kit::Context;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr};
use qiro::state::{DeepLinkAction, JoinRequestResult, JoinStep};
use qiro::web_app::LaunchSource;

fn result_text(result: JoinRequestResult, channel: bool) -> &'static str {
    tr(match (result, channel) {
        (JoinRequestResult::Approved, false) => keys::ACTION_YOU_JOINED_BY_REQUEST,
        (JoinRequestResult::Approved, true) => keys::ACTION_YOU_JOINED_BY_REQUEST_CHANNEL,
        (JoinRequestResult::Declined, false) => keys::GROUP_REQUEST_DECLINED,
        (JoinRequestResult::Declined, true) => keys::GROUP_REQUEST_DECLINED_CHANNEL,
        (JoinRequestResult::Queued, false) => keys::GROUP_REQUEST_SENT,
        (JoinRequestResult::Queued, true) => keys::GROUP_REQUEST_SENT_CHANNEL,
    })
}

impl QiroApp {
    /// The window of the last press (the one that asked to join) runs the
    /// steps waiting in the session.
    pub(in crate::ui) fn join_steps_upkeep(&mut self, cx: &mut Context<Self>) {
        if !self.windows.pressed_here() {
            return;
        }
        let Some(live) = self.live.as_mut() else {
            return;
        };
        let joins = &mut live.driver.session.bots.web_apps.joins;
        if joins.is_empty() {
            return;
        }
        for step in joins.take() {
            match step {
                JoinStep::OpenGuard {
                    bot_user_id,
                    query_id,
                    chat_id,
                } => self.start_web_app(
                    PendingOpen::Guard {
                        chat_id,
                        bot_id: bot_user_id,
                        query_id,
                    },
                    cx,
                ),
                JoinStep::Decided {
                    query_id,
                    chat_id,
                    result,
                } => {
                    let checking = self.mini_apps.window.as_ref().is_some_and(|window| {
                        window.launch.source == LaunchSource::JoinChat { query_id }
                    });
                    if checking {
                        self.close_mini_app_window(cx);
                    }
                    self.tell_join_result(chat_id, result, cx);
                    if checking
                        && result == JoinRequestResult::Approved
                        && let Some(chat_id) = chat_id
                    {
                        let action = DeepLinkAction::OpenChatById {
                            chat_id: chat_id.0,
                            message_id: 0,
                            media_timestamp: None,
                            thread_id: None,
                        };
                        self.hold_resolved_link(
                            ResolvedStep::Open(OpenChat::user(chat_id, action)),
                            self.windows.scope,
                            cx,
                        );
                    }
                }
                JoinStep::Told { chat_id, result } => {
                    self.tell_join_result(Some(chat_id), result, cx)
                }
            }
        }
        cx.notify();
    }

    fn tell_join_result(
        &mut self,
        chat_id: Option<ChatId>,
        result: JoinRequestResult,
        cx: &mut Context<Self>,
    ) {
        let channel = chat_id
            .and_then(|id| self.session()?.chats.get(&id.0))
            .is_some_and(|chat| chat.kind.is_channel());
        self.set_status_note(StatusNote::info(result_text(result, channel)), cx);
    }
}
