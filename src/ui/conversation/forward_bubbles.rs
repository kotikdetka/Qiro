//! What the forwarded messages will look like in their chat, for the
//! "Forward Message" box (tdesktop `PreviewWrap::showForwardSelector`,
//! `history/view/controls/history_view_draft_options.cpp`): the user's own
//! bubbles, sent now, with or without the author's name and the captions.
#![deny(clippy::indexing_slicing)]

use super::row_build::{RowBuild, RowSeed};
use super::row_chrome::ChromeInputs;
use super::*;
use qiro::bubble_layout::HistoryWidth;
use qiro::ids::UserId;
use qiro::state::{HistoryMessage, SendState, Session};
use qiro::telegram::envelope::{MessageExtras, MessageForwardInfo, MessageOrigin};

/// `msgMargin`: the bubble keeps 56 on the left and 16 on the right.
const LEFT: f32 = 56.;
const RIGHT: f32 = 16.;

/// Whether the message goes without "Forwarded from" whatever is asked
/// (`HistoryItem::computeDropForwardedInfo`).
pub(in crate::ui) fn drops_origin(message: &HistoryMessage, from_saved: bool) -> bool {
    matches!(message.content, MessageContent::Game(_))
        || (from_saved
            && message.forward_info.is_none()
            && !matches!(message.content, MessageContent::Dice(_)))
}

/// `message` as the forward of it will be.
fn forwarded(
    message: &HistoryMessage,
    copy: bool,
    drop_caption: bool,
    session: &Session,
) -> HistoryMessage {
    let mut sent = message.clone();
    let now = i32::try_from(qiro::local_time::now_unix()).unwrap_or(i32::MAX);
    let origin = match (&message.forward_info, message.sender) {
        (Some(info), _) => Some(info.origin.clone()),
        (None, Some(MessageSender::User { user_id })) => Some(MessageOrigin::User {
            user_id: UserId(user_id),
        }),
        (None, Some(MessageSender::Chat { chat_id })) => Some(MessageOrigin::Channel {
            chat_id: ChatId(chat_id),
            message_id: message.id,
            author_signature: message.author_signature.clone().unwrap_or_default(),
        }),
        (None, None) => None,
    };
    let hidden = copy || drops_origin(message, session.is_saved_messages(message.chat_id));
    sent.forward_info = origin.filter(|_| !hidden).map(|origin| MessageForwardInfo {
        origin,
        date: message.date,
        source: None,
        psa_type: String::new(),
    });
    if drop_caption {
        qiro::composer::set_caption(&mut sent.content, "");
    }
    // Its own id: what the history keeps by message (where a row is
    // painted, what plays) stays with the row in the history.
    sent.id = MessageId(message.id.0.saturating_neg());
    sent.sender = session
        .my_user_id
        .map(|user_id| MessageSender::User { user_id });
    sent.is_outgoing = true;
    sent.date = now;
    sent.send = SendState::Delivered;
    sent.reply_to = None;
    sent.extras = MessageExtras {
        via_bot_user_id: message.extras.via_bot_user_id,
        ..MessageExtras::default()
    };
    sent.interaction_info = None;
    sent.is_pinned = false;
    sent.reply_markup = None;
    sent.self_destruct = None;
    sent.auto_delete = None;
    sent.author_signature = None;
    sent.ephemeral = None;
    sent
}

impl QiroApp {
    /// The bubbles in a box `width` wide. They are only looked at: the
    /// pointer scrolls the box over them.
    pub(in crate::ui) fn forward_bubbles(&self, width: f32, cx: &mut Context<Self>) -> Option<Div> {
        let draft = self.forward_draft()?;
        let session = self.session()?;
        let messages: Vec<HistoryMessage> = {
            let history = session.histories.get(&draft.from_chat_id.0)?;
            draft
                .message_ids
                .iter()
                .filter_map(|id| history.messages.get(&id.0))
                .map(|message| forwarded(message, draft.send_copy, draft.remove_caption, session))
                .collect()
        };
        Some(self.preview_bubbles(messages, true, width, cx))
    }

    /// The replied message's media, without its caption, as it stands in
    /// the chat (`PreviewWrap::showQuoteSelector`).
    pub(in crate::ui) fn reply_media_bubble(
        &self,
        reply: &qiro::composer::ComposerReplyTo,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let mut shown = self
            .session()?
            .reply_target(reply.chat_id, reply.message_id)?
            .clone();
        qiro::composer::set_caption(&mut shown.content, "");
        shown.id = MessageId(shown.id.0.saturating_neg());
        shown.reply_to = None;
        shown.reply_markup = None;
        shown.interaction_info = None;
        let outgoing = shown.is_outgoing;
        Some(self.preview_bubbles(vec![shown], outgoing, width, cx))
    }

    fn preview_bubbles(
        &self,
        messages: Vec<HistoryMessage>,
        outgoing: bool,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let roots = self.media_display_roots();
        let chrome = ChromeInputs {
            session: self.session(),
            chat: None,
            sender_name: "",
            media_roots: &roots,
            wide: false,
            every_author: false,
        };
        let build = RowBuild {
            chrome: &chrome,
            epoch: 0,
            highlight: None,
            unread_anchor: None,
            is_secret: false,
        };
        let (rows, _) = self.build_rows(messages, RowSeed::default(), None, &build);
        // A bubble takes four fifths of its row (`HistoryWidth::bubble_room`),
        // so the row that leaves it `width` less the margins is wider than
        // the box: an own one starts left of it, a received one ends past it.
        let row = (width - LEFT - RIGHT) * 5. / 4.;
        let look = BubbleLook {
            wide: false,
            history: HistoryWidth::new(row + 2. * qiro::bubble_layout::HISTORY_ROW_INSET as f32),
            ..self.bubble_look(cx)
        };
        let bubbles: Vec<AnyElement> =
            super::chat_palette::with_palette(self.history.palette.get(), outgoing, || {
                rows.iter()
                    .map(|row| {
                        self.render_history_row_body(
                            row,
                            crate::ui::history::CornerActions::Absent,
                            look,
                            cx,
                        )
                    })
                    .collect()
            });
        div()
            .relative()
            .w_full()
            .overflow_hidden()
            .child(
                div()
                    .id("forward-preview")
                    .debug_selector(|| "forward-preview".to_string())
                    .w(px(row))
                    .ml(px(if outgoing { width - RIGHT - row } else { RIGHT }))
                    .flex()
                    .flex_col()
                    .gap(px(self.density().message_gap))
                    .children(bubbles),
            )
            .child(div().absolute().inset_0().block_mouse_except_scroll())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn hiding_the_name_and_the_caption_changes_the_copy_only() {
        let session = Session::new(
            qiro::ids::AccountKey::primary(),
            std::sync::Arc::new(qiro::diagnostics::DiscardSink),
        );
        let message = HistoryMessage {
            sender: Some(MessageSender::User { user_id: 5 }),
            id: MessageId(7),
            chat_id: ChatId(11),
            is_outgoing: false,
            date: 100,
            content: MessageContent::Unsupported {
                type_name: String::new(),
            },
            send: SendState::Delivered,
            reply_to: None,
            forward_info: None,
            extras: Default::default(),
            interaction_info: None,
            is_pinned: false,
            media_album_id: 0,
            reply_markup: None,
            self_destruct: None,
            auto_delete: None,
            author_signature: None,
            ephemeral: None,
        };
        let shown = forwarded(&message, false, false, &session);
        assert!(shown.is_outgoing && shown.id == MessageId(-7));
        assert!(matches!(
            shown.forward_info.map(|info| info.origin),
            Some(MessageOrigin::User { user_id: UserId(5) })
        ));
        assert!(
            forwarded(&message, true, false, &session)
                .forward_info
                .is_none()
        );
        // From Saved Messages an own note goes without a name anyway.
        assert!(drops_origin(&message, true) && !drops_origin(&message, false));
    }
}
