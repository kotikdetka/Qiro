//! Parts every message bubble shares, single message or album: the
//! headers above it (via bot, forwarded from, reply quote), the time line
//! and the comments or replies bar under it.

use super::*;
use qiro::lang::{keys, tr_with};
use qiro::state::ForwardLink;
use qiro::telegram::envelope::MessageSender;

/// The headers that open the bubble of `message`: "via @bot", "Forwarded
/// from" and the reply quote, top to bottom; `None` without any.
#[allow(clippy::too_many_arguments)]
pub(in crate::ui) fn row_header(
    message: &HistoryMessage,
    reply_header: Option<qiro::state::ReplyHeader>,
    forward_header: Option<qiro::state::ForwardHeader>,
    via_bot: Option<String>,
    ephemeral: Option<String>,
    on_fill: bool,
    session: Option<&Session>,
    files: &qiro::state::FileMap,
    media_roots: &[PathBuf],
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    let quote = reply_header.map(|header| {
        let thumb = QiroApp::reply_thumb_path(&header, files, media_roots);
        let pattern = QiroApp::reply_pattern_path(&header, session, files, media_roots);
        reply_header_strip(message.id, header, thumb, pattern, on_fill, cx)
    });
    let has_forward = forward_header.is_some();
    let forward_strip = forward_header.map(|header| {
        let original = (header.original_date > 0 && message.forward_info.is_some()).then(|| {
            tr_with(
                keys::Q_CHAT_ORIGINAL,
                &[(
                    "into",
                    &(super::super::message_text::format_unix_date_time(
                        header.original_date.into(),
                    ))
                    .to_string(),
                )],
            )
        });
        let origin = match header.link {
            ForwardLink::User(user_id) => Some(MessageSender::User { user_id: user_id.0 }),
            ForwardLink::Chat { chat_id, .. } => Some(MessageSender::Chat { chat_id: chat_id.0 }),
            ForwardLink::Hidden | ForwardLink::Imported | ForwardLink::None => None,
        }
        .map(|sender| reactor_avatar(&sender, session, media_roots));
        forward_header_line(
            message.id,
            header,
            origin,
            via_bot.clone(),
            original,
            on_fill,
            cx,
        )
    });
    let via_strip = via_bot
        .filter(|_| !has_forward)
        .map(|bot| via_bot_line(message.id, bot, on_fill, cx));
    let ephemeral = ephemeral.map(|text| ephemeral_line(text, on_fill));
    // tdesktop paints `SummaryHeader` under the reply quote.
    let summary = crate::ui::summary_ui::summary_header(message, on_fill, session, cx);
    let header_parts: Vec<AnyElement> = [ephemeral, via_strip, forward_strip, quote, summary]
        .into_iter()
        .flatten()
        .collect();
    let id = message.id;
    (!header_parts.is_empty()).then(|| {
        div()
            .id(("row-headers", id.0 as u64))
            .debug_selector(move || format!("row-headers-{}", id.0))
            .flex()
            .flex_col()
            .children(header_parts)
            .into_any_element()
    })
}

/// A click on the sender's name, and what follows the name with links of
/// its own: "via @bot" and "for Ann", who called the guest bot
/// (`Message::paintFromName`).
pub(super) fn sender_links(
    message: &HistoryMessage,
    sender: Option<&SenderLabel>,
    on_fill: bool,
    cx: &mut Context<QiroApp>,
) -> (Option<crate::ui::synthetic::SenderClick>, Vec<AnyElement>) {
    let Some(label) = sender else {
        return (None, Vec::new());
    };
    let click = message.sender.map(|who| {
        Box::new(cx.listener(move |this, _, window, cx| {
            this.open_avatar_profile(who, window, cx);
        })) as crate::ui::synthetic::SenderClick
    });
    let link = |id: &'static str, text: String| {
        div()
            .id(id)
            .role(Role::Link)
            .aria_label(text.clone())
            .min_w_0()
            .truncate()
            .cursor_pointer()
            .text_color(if on_fill { text_on_fill() } else { accent() })
            .child(text)
    };
    let via = label.via_bot.clone().map(|bot| {
        link(
            "sender-via",
            tr_with(keys::INLINE_BOT_VIA, &[("inline_bot", &bot)]),
        )
        .on_click(cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            this.insert_via_bot(&bot, window, cx);
        }))
        .into_any_element()
    });
    let guest = label.guest.clone().map(|(who, name)| {
        link(
            "sender-guest",
            tr_with(keys::GUEST_CHAT_FOR, &[("user", &name)]),
        )
        .on_click(cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            this.open_avatar_profile(who, window, cx);
        }))
        .into_any_element()
    });
    (click, via.into_iter().chain(guest).collect())
}

/// The author's name beside the time. A forwarded post names its author in
/// the forward header, and a post sent by a person (a channel that shows
/// its authors) on top of the bubble (Telegram Desktop `BottomInfo`).
pub(super) fn shown_signature(message: &HistoryMessage) -> Option<&String> {
    let named = message.forward_info.is_some()
        || matches!(
            message.sender,
            Some(qiro::telegram::envelope::MessageSender::User { .. })
        );
    message.author_signature.as_ref().filter(|_| !named)
}

/// The time line of `message`: channel views and the author signature
/// ride with the time ("Demo Admin · 👁 12.4K · 16:44"), with the
/// message's effect badge and its forward drag.
pub(super) fn row_footer_meta(
    message: &HistoryMessage,
    receipt: OutboxReceiptView,
    session: Option<&Session>,
    files: &qiro::state::FileMap,
    media_roots: &[PathBuf],
) -> FooterMeta {
    let views = message
        .interaction_info
        .as_ref()
        .map(|info| info.view_count)
        .filter(|&count| count > 0);
    let signature = shown_signature(message)
        .cloned()
        // A bot that answers for a business account signs with its name.
        .or_else(|| {
            session?
                .user(message.extras.business_bot)
                .map(|bot| bot.display_name())
        });
    FooterMeta::of(message, receipt, views, signature)
        .with_effect(super::super::message_effect_badge::footer_effect(
            message,
            session,
            files,
            media_roots,
        ))
        .with_forward_drag(crate::ui::forward_drag_source::drag_for_message(
            session, message,
        ))
}

/// Whether `chat_id` is a channel (not a supergroup).
pub(super) fn is_channel(session: Option<&Session>, chat_id: ChatId) -> bool {
    session
        .and_then(|s| s.chats.get(&chat_id.0))
        .is_some_and(|chat| {
            matches!(
                chat.kind,
                qiro::telegram::envelope::ChatKind::Supergroup {
                    is_channel: true,
                    ..
                }
            )
        })
}

/// The comments a channel post opens; `None` for anything else. Inside the
/// open thread itself they would only point back at the view. A group
/// message shows no "N replies" (user's call).
pub(super) fn comments_info<'a>(
    message: &'a HistoryMessage,
    session: Option<&Session>,
) -> Option<&'a qiro::telegram::envelope::MessageReplyInfo> {
    let info = message
        .interaction_info
        .as_ref()
        .and_then(|info| info.reply_info.as_ref())?;
    let in_thread = session.is_some_and(|s| s.thread_for_chat(message.chat_id).is_some());
    let opens = !in_thread
        && message.id.0 > 0
        && !message.pending()
        && is_channel(session, message.chat_id);
    opens.then_some(info)
}

/// The bar under `message`: a channel post opens its comments, a group
/// message its replies (tdesktop `paintCommentsButton`).
pub(super) fn row_reply_bar(
    message: &HistoryMessage,
    session: Option<&Session>,
    media_roots: &[PathBuf],
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    let info = comments_info(message, session)?;
    Some(super::super::threads::reply_bar(
        message.chat_id,
        message.id,
        super::super::threads::ReplyBarKind::Comments,
        info,
        message.is_outgoing,
        super::super::threads::replier_avatars(info, session, media_roots),
        cx,
    ))
}
