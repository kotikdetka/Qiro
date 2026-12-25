//! The Star chip under a message (tdesktop `InlineList` paid button): a
//! click sends one Star, a right-click opens the amount box.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::chat_theme::warning;
use super::pressable::PressableDiv;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr, tr_with};
use qiro::premium_hub::group_digits;
use qiro::state::HistoryMessage;
use qiro::telegram::envelope::MessageReaction;

/// The Star reaction as the row shows it. TDLib already folds Stars
/// waiting for their Undo window into the count it sends (and marks the
/// reaction chosen), so nothing is added locally. A message with other
/// reactions in a chat that allows Star reactions gets an empty chip to
/// start from; tdesktop does the same.
pub(super) fn row_paid_reaction(
    message: &HistoryMessage,
    session: Option<&qiro::state::Session>,
    has_other_chips: bool,
) -> Option<MessageReaction> {
    if let Some(paid) = message.paid_reaction() {
        return Some(paid.clone());
    }
    let enabled = session.is_some_and(|s| s.paid_reactions_enabled(message.chat_id));
    (has_other_chips && enabled).then(|| MessageReaction {
        reaction_type: qiro::telegram::envelope::ReactionType::Paid,
        total_count: 0,
        is_chosen: false,
        recent_senders: Vec::new(),
    })
}

/// The chip for `paid`; mine (the account has sent Stars) is filled.
pub(super) fn paid_reaction_chip(
    message: &HistoryMessage,
    paid: &MessageReaction,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let (chat_id, message_id) = (message.chat_id, message.id);
    let mine = paid.is_chosen;
    let count = group_digits(i64::from(paid.total_count));
    div()
        .id(("paid-reaction-chip", message_id.0 as u64))
        .flex()
        .items_center()
        .gap_1()
        .px_2()
        .py_1()
        .rounded_full()
        .text_xs()
        .role(gpui_kit::Role::Button)
        .aria_label(tr_with(
            keys::Q_MONEY_STAR_REACTION_STARS_CLICK_TO,
            &[("count", &count.to_string())],
        ))
        .tab_index(0)
        .cursor_pointer()
        .focus_ring_visible(cx.theme())
        // mokaGram: a gold-tinted pill with a gold count, no outline;
        // your own stars fill it a little more.
        .bg(warning().opacity(if mine { 0.35 } else { 0.2 }))
        .text_color(warning())
        .tooltip(|window, cx| {
            gpui_kit::component::tooltip::Tooltip::new(tr(keys::Q_MONEY_SEND_A_STAR_RIGHT_CLICK))
                .build(window, cx)
        })
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.open_paid_box(chat_id, message_id, cx);
            }),
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.tap_paid_reaction(chat_id, message_id, cx);
        }))
        .child(super::earn::star_icon(13.))
        .child(count)
        .into_any_element()
}
