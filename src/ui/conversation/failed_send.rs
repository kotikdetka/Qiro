//! The line under a message that was not sent: what happened, and a way to
//! send it again when the server allows it.
#![deny(clippy::indexing_slicing)]

use super::*;
use qiro::state::HistoryMessage;

impl QiroApp {
    pub(super) fn failed_send_line(
        &self,
        message: &HistoryMessage,
        right: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let (chat, id) = (message.chat_id, message.id);
        div()
            .flex()
            .items_center()
            .gap_2()
            .px_1()
            .pt_1()
            // Under the bubble, past the author's picture.
            .when(!right, |line| line.pl(px(44.)))
            .text_xs()
            .when(right, |line| line.justify_end())
            .child(
                div()
                    .text_color(danger())
                    .child(tr(keys::Q_CHAT_FAILED_TO_SEND)),
            )
            .when(message.can_retry(), |line| {
                line.child(
                    div()
                        .id(("resend-failed", id.0 as usize))
                        .debug_selector(|| "resend-failed".into())
                        .role(Role::Button)
                        .aria_label(tr(keys::Q_CHAT_RESEND))
                        .cursor_pointer()
                        .font_semibold()
                        .text_color(cx.theme().primary)
                        .hover(|link| link.underline())
                        .child(tr(keys::Q_CHAT_RESEND))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.retry_failed_message(chat, id, cx);
                        })),
                )
            })
    }
}
