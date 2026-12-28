//! A suggested post in the history (Telegram Desktop
//! `history_view_suggest_decision.cpp`, `HistoryMessageSuggestion`): the
//! service block above the bubble with the offer's terms, and the
//! Accept / Decline / Suggest Changes buttons in the bubble.

use crate::ui::app::QiroApp;
use crate::ui::message_payments::{
    KEYBOARD_END_RADIUS, KEYBOARD_GAP, KeyboardPlace, inline_keyboard_style, keyboard_plate,
};
use crate::ui::wall_clock::WallClock;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::state::{HistoryMessage, Session};
use qiro::suggested_posts::{
    Changes, SuggestionButtons, block_check_below, block_labels, block_time_label, block_title,
    price_label,
};
use qiro::telegram::envelope::InlineKeyboardButtonStyle;

/// tdesktop `st::chatSuggestInfoWidth`.
const BLOCK_MAX_WIDTH: f32 = 236.;

/// What a counter-offer changed against the offer it replies to; `None`
/// for an original offer (or when that offer isn't loaded).
fn resolve_changes(session: &Session, message: &HistoryMessage) -> Option<Changes> {
    let now = message.extras.suggested_post?.terms();
    let reply = message.reply_to.as_ref()?;
    let original = session
        .histories
        .get(&reply.chat_id().0)?
        .messages
        .get(&reply.message_id().0)?;
    let was = original.extras.suggested_post?.terms();
    Changes::resolve(Some(was), now, original.content == message.content)
}

/// The block's time row, on the clock the pickers and the bar read.
pub(in crate::ui) fn block_time(send_date: i32, cx: &App) -> String {
    if send_date <= 0 {
        return tr(keys::Q_MONEY_ANYTIME).to_string();
    }
    let clock = WallClock::of(cx);
    block_time_label(
        &clock.civil(i64::from(send_date)),
        &clock.civil(clock.now()),
    )
}

/// The centered block above a suggested post.
pub(in crate::ui) fn suggested_post_block(
    session: &Session,
    message: &HistoryMessage,
    cx: &App,
) -> Option<AnyElement> {
    let info = message.extras.suggested_post?;
    let changes = resolve_changes(session, message);
    let from = crate::ui::suggested_posts_ui::sender_short_name(session, message.sender);
    let title = block_title(message.is_outgoing, &from, changes);
    let (price_title, time_title) = block_labels(changes);
    let time = block_time(info.send_date, cx);
    // 13px text on the service background: labels keep the full
    // foreground for contrast (WCAG AA 4.5:1) and step back by weight
    // only; values are semibold.
    let fg = cx.theme().secondary_foreground;
    let row = |label: &'static str, value: String| {
        div()
            .flex()
            .justify_between()
            .gap_3()
            .child(div().child(label))
            .child(div().font_semibold().child(value))
    };
    Some(
        div()
            .id(("suggested-post-block", message.id.0 as u64))
            .flex()
            .justify_center()
            .py_1()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .max_w(px(BLOCK_MAX_WIDTH))
                    .px_4()
                    .pt_3()
                    .pb_2()
                    .rounded(px(22.))
                    .bg(crate::ui::chat_palette::service_bg())
                    .text_size(px(crate::ui::chat_palette::SERVICE_TEXT))
                    .text_color(fg)
                    .child(
                        div()
                            .pb_1()
                            .font_semibold()
                            .text_center()
                            .whitespace_normal()
                            .child(title),
                    )
                    .child(row(price_title, price_label(info.price)))
                    .child(row(time_title, time))
                    .when(changes.is_some_and(|c| c.message), |this| {
                        this.child(div().pt_1().text_center().child(block_check_below()))
                    }),
            )
            .into_any_element(),
    )
}

/// The decision buttons as inline keyboard rows, styled like a bot's
/// buttons: [Decline | Accept] then [Suggest Changes]; [Decline] alone
/// when that's all the viewer may do. `inline_keyboard` places them after
/// the message's own rows.
pub(in crate::ui) fn suggestion_buttons(
    message: &HistoryMessage,
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    let info = message.extras.suggested_post?;
    let buttons = SuggestionButtons::for_info(&info);
    if !buttons.any() {
        return None;
    }
    let (chat_id, message_id) = (message.chat_id, message.id);
    let id = message.id.0 as u64;
    let can_edit = qiro::suggested_posts::edit_source(&message.content).is_some();
    let mut first = div().flex().gap(px(KEYBOARD_GAP));
    if buttons.decline {
        first = first.child(
            keyboard_button(("suggest-decline", id), tr(keys::Q_MONEY_DECLINE), cx)
                .flex_1()
                .min_w_0()
                .when(!buttons.change, |b| b.rounded_bl(px(KEYBOARD_END_RADIUS)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_suggest_decline(chat_id, message_id, window, cx);
                })),
        );
    }
    if buttons.accept {
        first = first.child(
            keyboard_button(("suggest-accept", id), tr(keys::Q_MONEY_ACCEPT), cx)
                .flex_1()
                .min_w_0()
                .when(!buttons.change, |b| b.rounded_br(px(KEYBOARD_END_RADIUS)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.begin_suggest_accept(chat_id, message_id, window, cx);
                })),
        );
    }
    let owner = cx.entity().downgrade();
    let change = buttons.change.then(|| {
        keyboard_button(
            ("suggest-change", id),
            tr(keys::Q_MONEY_SUGGEST_CHANGES),
            cx,
        )
        .w_full()
        .rounded_b(px(KEYBOARD_END_RADIUS))
        .dropdown_menu(move |mut menu, _, _| {
            if can_edit {
                let owner = owner.clone();
                menu = menu.item(
                    PopupMenuItem::new(tr(keys::Q_MONEY_EDIT_MESSAGE))
                        .icon(IconName::Pencil)
                        .on_click(move |_, window, cx| {
                            let _ = owner.update(cx, |this, cx| {
                                this.begin_suggest_edit(chat_id, message_id, window, cx);
                            });
                        }),
                );
            }
            let price_owner = owner.clone();
            let time_owner = owner.clone();
            menu.item(
                PopupMenuItem::new(tr(keys::Q_MONEY_EDIT_PRICE))
                    .icon(IconName::Coins)
                    .on_click(move |_, window, cx| {
                        let _ = price_owner.update(cx, |this, cx| {
                            this.suggest_edit_price(chat_id, message_id, window, cx);
                        });
                    }),
            )
            .item(
                PopupMenuItem::new(tr(keys::Q_MONEY_EDIT_TIME))
                    .icon(IconName::Clock)
                    .on_click(move |_, window, cx| {
                        let _ = time_owner.update(cx, |this, cx| {
                            this.suggest_edit_time(chat_id, message_id, window, cx);
                        });
                    }),
            )
        })
    });
    Some(
        div()
            .id(("suggestion-buttons", id))
            .flex()
            .flex_col()
            .gap(px(KEYBOARD_GAP))
            .child(first)
            .children(change)
            .into_any_element(),
    )
}

/// A decision button, drawn like the bot's own ones.
fn keyboard_button(id: impl Into<ElementId>, label: &'static str, cx: &App) -> Button {
    inline_keyboard_style(
        keyboard_plate(id).label(label),
        InlineKeyboardButtonStyle::Default,
        KeyboardPlace::Message,
        cx,
    )
}
