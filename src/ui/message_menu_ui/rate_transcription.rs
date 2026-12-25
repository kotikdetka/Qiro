//! "Rate transcription" over the message menu's rows: a caption with 👍 and
//! 👎 under it, on a voice or round video message whose transcript nobody
//! here rated yet (tdesktop `Menu::RateTranscribe`).
#![deny(clippy::indexing_slicing)]

use super::MenuRow;
use crate::ui::app::QiroApp;
use crate::ui::status_note::StatusNote;
use crate::ui::{bg_subtle, text_muted};
use gpui_kit::*;
use qiro::ids::{ChatId, ChatMessage, MessageId};
use qiro::lang::{keys, tr};
use qiro::state::ReactionChoice;

/// `menuTranscribeDummyButton`: the round buttons.
const BUTTON: f32 = 40.;

impl QiroApp {
    pub(in crate::ui) fn menu_rate_transcription_row(
        &self,
        chat_id: ChatId,
        message_id: MessageId,
        cx: &mut Context<Self>,
    ) -> Option<MenuRow> {
        self.session()?
            .can_rate_transcription(ChatMessage::new(chat_id, message_id))
            .then_some(())?;
        let button = |good: bool, cx: &mut Context<Self>| {
            let emoji = if good { "👍" } else { "👎" };
            div()
                .id(if good {
                    "menu-rate-good"
                } else {
                    "menu-rate-bad"
                })
                .test_support()
                .size(px(BUTTON))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .hover(|style| style.bg(bg_subtle()))
                .role(gpui_kit::Role::Button)
                .aria_label(emoji)
                .child(self.reaction_glyph(&ReactionChoice::Emoji(emoji.into()), 20.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.rate_transcription(chat_id, message_id, good, cx);
                }))
        };
        let row = div()
            .id("menu-rate-transcription")
            .test_support()
            .flex()
            .flex_col()
            .items_center()
            .py(px(10.))
            .child(
                div()
                    .text_xs()
                    .text_color(text_muted())
                    .child(tr(keys::CONTEXT_RATE_TRANSCRIPTION)),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(button(true, cx))
                    .child(button(false, cx)),
            );
        Some((0, row.into_any_element()))
    }

    pub(in crate::ui) fn rate_transcription(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        good: bool,
        cx: &mut Context<Self>,
    ) {
        let sent = self.live.as_mut().map(|live| {
            live.driver
                .rate_speech_recognition(chat_id, message_id, good)
        });
        self.close_message_menu();
        self.set_note(match sent {
            Some(Err(_)) => StatusNote::error(tr(keys::Q_PEOPLE_COULDNT_REACH_TELEGRAM_TRY_AGAIN)),
            _ => StatusNote::info(tr(keys::TOAST_SENT_RATE_TRANSCRIPTION)),
        });
        cx.notify();
    }
}
