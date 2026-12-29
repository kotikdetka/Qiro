//! The round fast share button beside channel posts (tdesktop
//! `Message::displayFastShare` / `displayGoToOriginal`).
#![deny(clippy::indexing_slicing)]

use super::QiroApp;
use super::round_row::round_button;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::corner_buttons::{FastShare, FastShareChat, FastShareFacts};
use qiro::ids::{ChatId, MessageId};
use qiro::lang::{keys, tr};
use qiro::state::{HistoryMessage, SendState, Session};
use qiro::telegram::envelope::{ChatKind, MessageContent, MessageOrigin, effective_content};

/// The "Verification Codes" system user (tdesktop `isVerifyCodes`).
pub(in crate::ui) const VERIFY_CODES_USER_ID: i64 = 489_000;

/// What the message and its chat say about the fast share button; without a
/// session nothing is known and no button shows.
pub(super) fn facts(message: &HistoryMessage, session: Option<&Session>) -> Option<FastShareFacts> {
    let session = session?;
    let kind = session
        .chats
        .get(&message.chat_id.0)
        .map(|chat| &chat.kind)?;
    let chat = match kind {
        ChatKind::Supergroup {
            is_channel: true, ..
        } => FastShareChat::Channel,
        ChatKind::Private { user_id } => FastShareChat::Private {
            bot: session.is_bot_user(user_id.0),
        },
        _ => FastShareChat::Other,
    };
    let media = message.media_album_id != 0
        || match effective_content(&message.content, message.ephemeral.as_ref()) {
            MessageContent::Text(text) => text.link_preview.is_some(),
            MessageContent::Photo(_)
            | MessageContent::Document(_)
            | MessageContent::Animation(_)
            | MessageContent::Video(_)
            | MessageContent::VideoNote(_)
            | MessageContent::VoiceNote(_)
            | MessageContent::Audio(_)
            | MessageContent::Game(_) => true,
            _ => false,
        };
    // tdesktop `showForwardsFromSender`: chats that show who forwarded.
    let shows_forwarder = match kind {
        ChatKind::Private { user_id } => {
            session.is_saved_messages(message.chat_id)
                || session.is_replies_chat(message.chat_id)
                || user_id.0 == VERIFY_CODES_USER_ID
        }
        _ => false,
    };
    let properties_forwardable = session
        .messages
        .menu_actions
        .get(message.chat_id, message.id)
        .is_none_or(|actions| actions.can_be_forwarded);
    Some(FastShareFacts {
        chat,
        // A local id is not on the server yet, whatever the row says.
        send: if message.id.0 > 0 {
            message.send
        } else {
            SendState::Unconfirmed
        },
        outgoing: message.is_outgoing,
        forwardable: !session.chat_has_protected_content(message.chat_id)
            && message.ephemeral.is_none()
            && properties_forwardable,
        forwarded_from_channel: !shows_forwarder
            && message
                .forward_info
                .as_ref()
                .is_some_and(|info| matches!(info.origin, MessageOrigin::Channel { .. })),
        reply_thread: session
            .thread_for_chat(message.chat_id)
            .is_some_and(|thread| thread.forum_topic_id.is_none()),
        forward_source: message.forward_info.as_ref().and_then(|info| info.source),
        media,
    })
}

/// The button for `what`: forward icon for the picker, an arrow out for the
/// jump to the original.
pub(super) fn button(
    chat_id: ChatId,
    message_id: MessageId,
    pending: bool,
    what: FastShare,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let button =
        |id: &'static str, icon: gpui_kit::assets::IconName, label: &'static str, cx: &App| {
            round_button((id, message_id.0 as u64), label, cx)
                .size(px(qiro::corner_buttons::SIZE))
                .min_h(px(qiro::corner_buttons::SIZE))
                .child(Icon::new(icon).size(px(18.)))
        };
    match what {
        FastShare::Share => button(
            "message-fast-share",
            gpui_kit::assets::IconName::Forward,
            tr(keys::Q_CHAT_FORWARD),
            cx,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.begin_forward_one(chat_id, message_id, pending, window, cx);
        }))
        .into_any_element(),
        FastShare::GoToOriginal(source_chat, source_message) => button(
            "message-go-to-original",
            gpui_kit::assets::IconName::ArrowUpRight,
            tr(keys::Q_CHAT_GO_TO_MESSAGE),
            cx,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.go_to_message_in(source_chat, source_message, window, cx);
        }))
        .into_any_element(),
    }
}
