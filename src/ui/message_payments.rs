//! inline keyboards, invoices, payment rows.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::*;
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::ids::{ChatId, MessageId};
use qiro::lang::{keys, tr, tr_with};
use qiro::state::HistoryMessage;
use qiro::telegram::envelope::{
    InlineKeyboardButton, InlineKeyboardButtonStyle, InlineKeyboardButtonType, InvoiceContent,
    MessageContent, PaymentReceivedContent, PaymentSuccessContent, ReplyMarkup,
    format_payment_price,
};
/// Phase 3.2: render `replyMarkupInlineKeyboard` as a button grid under the
/// message it belongs to. Parsing is generic (bot chats, groups, channels
/// all inherit it). Buttons stretch to share each row's width, like Telegram
/// desktop; empty rows are skipped.
pub(super) fn inline_keyboard(
    message: &HistoryMessage,
    fast_buttons: bool,
    session: Option<&qiro::state::Session>,
    media_roots: &[std::path::PathBuf],
    // Animated custom emoji of the message, button icons among them.
    animated: &std::collections::HashMap<i64, super::sticker_player::StickerView>,
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    let has_suggestion = message
        .extras
        .suggested_post
        .is_some_and(|info| qiro::suggested_posts::SuggestionButtons::for_info(&info).any());
    let markup = markup_keyboard(
        message,
        fast_buttons,
        !has_suggestion,
        session,
        media_roots,
        animated,
        cx,
    );
    // A suggested post's Decline / Accept / Suggest Changes rows come after
    // the message's own rows (tdesktop `HistoryMessageReplyMarkup`
    // appends them).
    let Some(suggestion) = super::history::suggested_post_block::suggestion_buttons(message, cx)
    else {
        return markup;
    };
    // The message's own grid brings its top margin.
    let has_markup = markup.is_some();
    Some(
        div()
            .id(("inline-keyboard-with-suggestion", message.id.0 as u64))
            .flex()
            .flex_col()
            .gap(px(KEYBOARD_GAP))
            .when(!has_markup, |rows| rows.mt_2())
            .children(markup)
            .child(suggestion)
            .into_any_element(),
    )
}

/// The message's own `replyMarkupInlineKeyboard`.
fn markup_keyboard(
    message: &HistoryMessage,
    fast_buttons: bool,
    // No rows follow: the last one closes the block with large corners.
    ends_block: bool,
    session: Option<&qiro::state::Session>,
    media_roots: &[std::path::PathBuf],
    animated: &std::collections::HashMap<i64, super::sticker_player::StickerView>,
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    // M2: an ephemeral payload carries its own `reply_markup`, shown
    // instead of the message's own (bot-built flows, anniversary post).
    let markup = message
        .ephemeral
        .as_ref()
        .and_then(|ephemeral| ephemeral.reply_markup.as_ref())
        .or(message.reply_markup.as_ref())?;
    // B1: only `replyMarkupInlineKeyboard` renders as an inline keyboard;
    // other markups (custom keyboards, force-reply) are handled separately.
    let ReplyMarkup::InlineKeyboard(keyboard) = markup else {
        return None;
    };
    // B1: game buttons need the game's short name from the message's
    // `messageGame` content (schema 1.8.67, line 7743).
    let game_short_name = if let MessageContent::Game(game) = &message.content {
        Some(game.short_name.as_str())
    } else {
        None
    };
    let message_id = message.id.0 as u64;
    let mut grid = div()
        .id(("inline-keyboard", message_id))
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(KEYBOARD_GAP));
    let mut any = false;
    let row_lens: Vec<usize> = keyboard.rows.iter().map(Vec::len).collect();
    let last_row = row_lens.iter().rposition(|len| *len > 0);
    for (row_index, row) in keyboard.rows.iter().enumerate() {
        if row.is_empty() {
            continue;
        }
        any = true;
        // Buttons share the row and never widen it: a long label ends in
        // "…" (tdesktop `ReplyKeyboard` elides each button's text).
        let mut line = div()
            .id(format!("inline-keyboard-row-{message_id}-{row_index}"))
            .w_full()
            .min_w_0()
            .flex()
            .gap(px(KEYBOARD_GAP));
        for (button_index, button) in row.iter().enumerate() {
            let waiting = callback_key(&button.kind).is_some_and(|key| {
                session.is_some_and(|session| {
                    session.callback_button_waiting(message.chat_id, message.id, &key)
                })
            });
            let icon = button_icon(button.icon_custom_emoji_id, session, media_roots, animated);
            let element = inline_keyboard_button(
                message.chat_id,
                message.id,
                row_index,
                button_index,
                button,
                game_short_name,
                waiting,
                icon,
                cx,
            );
            let element = round_block_end(
                element,
                ends_block && last_row == Some(row_index),
                button_index == 0,
                button_index + 1 == row.len(),
            );
            let number = fast_buttons
                .then(|| qiro::fast_buttons::badge_number(&row_lens, row_index, button_index))
                .flatten();
            let corner = corner_icon(&button.kind);
            // Every button in a cell: a bare one's padding would count
            // before the row is shared out, and widths would differ.
            line = line.child(button_cell(
                (message_id, row_index, button_index),
                element,
                number,
                corner.map(|icon| (icon, keyboard_ink(button.style, cx))),
                cx,
            ));
        }
        grid = grid.child(line);
    }
    any.then(|| grid.into_any_element())
}

/// The type icon a button draws in its top-right corner (tdesktop
/// `HistoryMessageMarkupButton::IconOfType`): links and logins, switch
/// to inline mode, buy, web app and copy.
pub(super) fn corner_icon(kind: &InlineKeyboardButtonType) -> Option<&'static str> {
    match kind {
        InlineKeyboardButtonType::Url { .. } | InlineKeyboardButtonType::LoginUrl { .. } => {
            Some("icons/inline-url.svg")
        }
        InlineKeyboardButtonType::SwitchInline { .. } => Some("icons/inline-switch.svg"),
        InlineKeyboardButtonType::Buy => Some("icons/inline-card.svg"),
        InlineKeyboardButtonType::WebApp { .. } => Some(WEB_APP_CORNER_ICON),
        InlineKeyboardButtonType::CopyText { .. } => Some("icons/inline-copy.svg"),
        _ => None,
    }
}

pub(super) const WEB_APP_CORNER_ICON: &str = "icons/inline-web.svg";

/// Which bot keyboard a button belongs to: the rows under a message or the
/// panel under the message field.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum KeyboardPlace {
    Message,
    Field,
}

/// The gap between bot buttons, across and down (`msgBotKbButton.margin`).
pub(in crate::ui) const KEYBOARD_GAP: f32 = 2.;
/// `msgBotKbButton.height`, `padding` and the corners: small ones, and the
/// large ones that close the block under the bubble.
const KEYBOARD_BUTTON_HEIGHT: f32 = 36.;
const KEYBOARD_BUTTON_PADDING: f32 = 10.;
const KEYBOARD_BUTTON_RADIUS: f32 = 6.;
pub(in crate::ui) const KEYBOARD_END_RADIUS: f32 = 16.;
/// The label's text (`botKbStyle`, 15 semibold).
const KEYBOARD_TEXT: f32 = 15.;

/// The bare plate every bot button is drawn on.
pub(in crate::ui) fn keyboard_plate(id: impl Into<ElementId>) -> Button {
    Button::new(id)
        .rounded(ButtonRounded::Size(px(KEYBOARD_BUTTON_RADIUS)))
        .h(px(KEYBOARD_BUTTON_HEIGHT))
        .px(px(KEYBOARD_BUTTON_PADDING))
        .text_size(px(KEYBOARD_TEXT))
        .font_semibold()
}

/// Rounds the block's outer bottom corners: the first and the last button
/// of its last row.
fn round_block_end(button: Button, last_row: bool, first: bool, last: bool) -> Button {
    button
        .when(last_row && first, |b| b.rounded_bl(px(KEYBOARD_END_RADIUS)))
        .when(last_row && last, |b| b.rounded_br(px(KEYBOARD_END_RADIUS)))
}

/// Shows `label` in full when the button cut it short, then `hint` (a link's
/// address); a label that fits with no hint shows nothing (tdesktop
/// `ReplyMarkupClickHandler::tooltip`).
pub(super) fn keyboard_tooltip(
    element: Button,
    label: &str,
    has_icon: bool,
    hint: Option<String>,
) -> Button {
    const ICON_ROOM: f32 = 22.;
    let label = SharedString::from(label.to_string());
    element.tooltip_by_width(move |width, window, cx| {
        let mut font = window.text_style().font();
        font.family = cx.theme().font_family.clone();
        font.weight = FontWeight::SEMIBOLD;
        let line_text = SharedString::from(label.replace(['\n', '\r'], " "));
        let run = TextRun {
            len: line_text.len(),
            font,
            color: gpui_kit::white(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let text = window
            .text_system()
            .shape_line(line_text, px(KEYBOARD_TEXT), &[run], None)
            .width;
        let room =
            width - px(2. * KEYBOARD_BUTTON_PADDING) - px(if has_icon { ICON_ROOM } else { 0. });
        match (text > room + px(1.), hint.as_deref()) {
            (true, Some(hint)) => Some(format!("{label}\n\n{hint}").into()),
            (true, None) => Some(label.clone()),
            (false, hint) => hint.map(|hint| hint.to_string().into()),
        }
    })
}

/// A button with its corner marks: the fast-button digit top-left, like
/// tdesktop's numbered reply keyboard, and the type icon top-right. The
/// marks draw over the button and never take its clicks.
fn button_cell(
    (message_id, row, column): (u64, usize, usize),
    button: Button,
    number: Option<u8>,
    corner: Option<(&'static str, Hsla)>,
    cx: &App,
) -> AnyElement {
    div()
        .id(format!("inline-button-cell-{message_id}-{row}-{column}"))
        .relative()
        .flex_1()
        .min_w_0()
        .flex()
        .child(button.flex_1().min_w_0())
        .children(number.map(|number| {
            div()
                .absolute()
                .top_0()
                .left(px(CORNER_ICON_PADDING))
                .text_xs()
                .text_color(cx.theme().secondary_foreground)
                .child(number.to_string())
        }))
        .children(corner.map(|(icon, color)| corner_mark(icon, color)))
        .into_any_element()
}

/// The type icon over a button's top-right corner.
pub(super) fn corner_mark(icon: &'static str, color: Hsla) -> Div {
    div()
        .absolute()
        .top(px(CORNER_ICON_PADDING))
        .right(px(CORNER_ICON_PADDING))
        .child(
            Icon::empty()
                .path(icon)
                .size(px(CORNER_ICON_SIZE))
                .text_color(color),
        )
}

/// tdesktop `msgBotKbIconPadding` and the 10px `inline_button_*` icons.
const CORNER_ICON_PADDING: f32 = 4.;
const CORNER_ICON_SIZE: f32 = 10.;

/// Phase 3.2 (extended in B1): one inline keyboard button. `Url` opens in
/// the OS browser (same gate as URLs in message text); `LoginUrl` resolves
/// via `getLoginUrlInfo` (TDLib 1.8.67, schema:12985), degrading to the raw
/// URL on error; `WebApp` opens the mini app window
/// (`docs/decisions/codex-miniapp-webview.md`); `Callback` sends `getCallbackQueryAnswer`;
/// `CallbackWithPassword` prompts for the 2-step password and sends
/// `callbackQueryPayloadDataWithPassword` (schema:7740); `CallbackGame`
/// sends `callbackQueryPayloadGame` with the message's `messageGame`
/// short name (schema:7743); `User` opens the private chat with the user;
/// `SwitchInline` inserts the query into the current chat's composer;
/// `CopyText` copies to the clipboard. `Buy` stays disabled — payments are
/// a later slice; unknown types never crash. `waiting`: a callback press
/// of this button waits for the bot, so it spins and takes no presses
/// (tdesktop draws the pressed button loading until the answer).
#[allow(clippy::too_many_arguments)]
pub(super) fn inline_keyboard_button(
    chat_id: ChatId,
    message_id: MessageId,
    row_index: usize,
    button_index: usize,
    button: &InlineKeyboardButton,
    game_short_name: Option<&str>,
    waiting: bool,
    // The button's custom emoji (`icon_custom_emoji_id`), drawn before the text.
    icon: Option<AnyElement>,
    cx: &mut Context<QiroApp>,
) -> Button {
    let label = button_label(button);
    let element = keyboard_plate(format!(
        "inline-btn-{}-{row_index}-{button_index}",
        message_id.0
    ));
    let has_icon = icon.is_some();
    let element = match icon {
        // Qiro draws the icon before the text, 4px apart
        // (`msgBotKbIconPadding`).
        Some(icon) => element.accessibility_label(label.clone()).child(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .min_w_0()
                .child(icon)
                .child(div().truncate().child(label.clone())),
        ),
        None => emoji_label(element, &label),
    };
    let element = keyboard_tooltip(element, &label, has_icon, button_tooltip(button))
        // The spinner takes the icon slot; a plain label has none of its own.
        .when(waiting, |element| {
            element.icon(gpui_kit::assets::IconName::LoaderCircle)
        })
        .loading(waiting);
    let element = inline_keyboard_style(element, button.style, KeyboardPlace::Message, cx);
    if !button_is_pressable(&button.kind) {
        return element.disabled(true);
    }
    let button = button.clone();
    let game_short_name = game_short_name.map(str::to_string);
    element.on_click(cx.listener(move |this, _, window, cx| {
        this.activate_inline_button(
            chat_id,
            message_id,
            &button,
            game_short_name.as_deref(),
            window,
            cx,
        );
    }))
}

/// What the button says; one with no text names its kind.
pub(super) fn button_label(button: &InlineKeyboardButton) -> String {
    if !button.text.is_empty() {
        return button.text.clone();
    }
    match &button.kind {
        InlineKeyboardButtonType::Unknown { type_name } if !type_name.is_empty() => {
            format!("({type_name})")
        }
        _ => tr(keys::Q_MONEY_BUTTON).to_string(),
    }
}

/// A button's custom emoji icon, 18px like an emoji in 14px text: the
/// animated clip once decoded, the still meanwhile; None when it has none
/// or it hasn't loaded.
pub(super) fn button_icon(
    id: i64,
    session: Option<&qiro::state::Session>,
    media_roots: &[std::path::PathBuf],
    animated: &std::collections::HashMap<i64, super::sticker_player::StickerView>,
) -> Option<AnyElement> {
    let edge = px(18.);
    if id == 0 {
        return None;
    }
    if let Some(clip) = animated.get(&id) {
        return Some(
            super::anim_layer::frames(clip.clone())
                .flex_none()
                .size(edge)
                .into_any_element(),
        );
    }
    let session = session?;
    let entity = qiro::text::TextEntity {
        utf8_start: 0,
        utf8_end: 0,
        kind: qiro::text::TextEntityKind::CustomEmoji {
            custom_emoji_id: id,
        },
    };
    let source = super::message_text::custom_emoji_paths(
        &[entity],
        Some(&session.stickers.emoji.custom_emoji_stickers),
        &session.media.files,
        media_roots,
    )
    .remove(&id)?;
    Some(
        img(source)
            .flex_none()
            .size(edge)
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
    )
}

/// The press key of a button whose press asks the bot (`getCallbackQueryAnswer`).
pub(super) fn callback_key(
    kind: &InlineKeyboardButtonType,
) -> Option<qiro::state::CallbackButtonKey> {
    match kind {
        InlineKeyboardButtonType::Callback { data }
        | InlineKeyboardButtonType::CallbackWithPassword { data } => {
            Some(qiro::state::CallbackButtonKey::Data(data.clone()))
        }
        InlineKeyboardButtonType::CallbackGame => Some(qiro::state::CallbackButtonKey::Game),
        _ => None,
    }
}

/// The look of an inline keyboard button for its `style`; also used by
/// the rows Qiro adds itself (a suggested post's decisions).
pub(in crate::ui) fn inline_keyboard_style(
    element: Button,
    style: InlineKeyboardButtonStyle,
    place: KeyboardPlace,
    cx: &App,
) -> Button {
    use super::chat_theme as theme;
    // The plain plate over the wallpaper is the service one (`msgServiceBg`).
    let fill: Hsla = match (style, place) {
        (InlineKeyboardButtonStyle::Link, _) => return element.link(),
        (InlineKeyboardButtonStyle::Primary, KeyboardPlace::Message) => {
            theme::inline_kb_primary().into()
        }
        (InlineKeyboardButtonStyle::Success, KeyboardPlace::Message) => {
            theme::inline_kb_success().into()
        }
        (InlineKeyboardButtonStyle::Danger, KeyboardPlace::Message) => {
            theme::inline_kb_danger().into()
        }
        (InlineKeyboardButtonStyle::Default, KeyboardPlace::Message) => {
            super::chat_palette::service_bg()
        }
        (InlineKeyboardButtonStyle::Primary, KeyboardPlace::Field) => {
            theme::reply_kb_primary().into()
        }
        (InlineKeyboardButtonStyle::Success, KeyboardPlace::Field) => {
            theme::reply_kb_success().into()
        }
        (InlineKeyboardButtonStyle::Danger, KeyboardPlace::Field) => {
            theme::reply_kb_danger().into()
        }
        (InlineKeyboardButtonStyle::Default, KeyboardPlace::Field) => cx.theme().secondary,
    };
    let ink = keyboard_ink(style, cx);
    // The kit draws a custom variant's resting fill at 20%; `bg` puts the
    // full colour back so rest and hover match.
    element
        .custom(
            ButtonCustomVariant::new(cx)
                .color(fill)
                .foreground(ink)
                .hover(fill)
                .active(fill.blend(gpui_kit::black().opacity(0.12))),
        )
        .bg(fill)
}

/// The text of a keyboard button of `style`, and its icon's when the icon
/// takes the text colour.
pub(super) fn keyboard_ink(style: InlineKeyboardButtonStyle, cx: &App) -> Hsla {
    match style {
        InlineKeyboardButtonStyle::Link => cx.theme().link,
        InlineKeyboardButtonStyle::Default => cx.theme().secondary_foreground,
        InlineKeyboardButtonStyle::Primary
        | InlineKeyboardButtonStyle::Success
        | InlineKeyboardButtonStyle::Danger => gpui_kit::white(),
    }
}

/// A button label whose emoji are the active set's pictures, like the
/// message text; a label with none keeps the plain text.
pub(super) fn emoji_label(button: Button, text: &str) -> Button {
    match super::emoji_sprites::one_line(text, px(KEYBOARD_TEXT)) {
        Some(line) => button.accessibility_label(text.to_string()).child(line),
        None => button.label(text.to_string()),
    }
}

/// Whether pressing a button of this kind does anything (`Disabled` and
/// unknown kinds stay inert).
pub(super) fn button_is_pressable(kind: &InlineKeyboardButtonType) -> bool {
    !matches!(
        kind,
        InlineKeyboardButtonType::Disabled | InlineKeyboardButtonType::Unknown { .. }
    )
}

impl QiroApp {
    /// Press one inline button, from a click or a fast-button key.
    pub(super) fn activate_inline_button(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        button: &InlineKeyboardButton,
        game_short_name: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match &button.kind {
            InlineKeyboardButtonType::Url { url } => {
                self.open_link(url, cx);
            }
            // Mini apps open in their own window (`ui/web_app_ui.rs`).
            InlineKeyboardButtonType::WebApp { url } => {
                self.open_inline_web_app(chat_id, message_id, url, cx);
            }
            InlineKeyboardButtonType::LoginUrl { url, id } => {
                self.press_login_url(chat_id, message_id, *id, url, cx);
            }
            InlineKeyboardButtonType::Callback { data } => {
                self.press_inline_callback(chat_id, message_id, data.clone(), cx);
            }
            InlineKeyboardButtonType::CallbackWithPassword { data } => {
                self.open_callback_password_dialog(chat_id, message_id, data.clone(), window, cx);
            }
            InlineKeyboardButtonType::CallbackGame => {
                self.press_game_button(
                    chat_id,
                    message_id,
                    game_short_name.map(str::to_string),
                    cx,
                );
            }
            InlineKeyboardButtonType::User { user_id } => {
                self.open_user_chat(*user_id, window, cx);
            }
            InlineKeyboardButtonType::SwitchInline { query, .. } => {
                // Back to the chat an inline results button left, if any.
                if !self.press_switch_inline_with_return(chat_id, query, window, cx) {
                    self.insert_switch_inline_query(query, window, cx);
                }
            }
            InlineKeyboardButtonType::CopyText { text } => self.copy_inline_text(text, cx),
            // Slice P1: the Buy button fetches the `paymentForm` and opens
            // the checkout dialog (schema:15262). It is only ever attached
            // to a `messageInvoice` (schema:3798).
            InlineKeyboardButtonType::Buy => {
                self.press_buy_button(chat_id, message_id, window, cx);
            }
            InlineKeyboardButtonType::Disabled | InlineKeyboardButtonType::Unknown { .. } => {}
        }
    }
}

/// Short hint for unsupported / unknown inline buttons.
pub(super) fn button_tooltip(button: &InlineKeyboardButton) -> Option<String> {
    match &button.kind {
        InlineKeyboardButtonType::Url { url } | InlineKeyboardButtonType::LoginUrl { url, .. } => {
            Some(url.clone())
        }
        InlineKeyboardButtonType::CopyText { text } => {
            Some(tr_with(keys::BOT_COPY_TEXT_TOOLTIP, &[("text", text)]))
        }
        InlineKeyboardButtonType::Disabled => {
            Some(tr(keys::Q_MONEY_THIS_BUTTON_IS_DISABLED).to_string())
        }
        InlineKeyboardButtonType::Unknown { .. } => {
            Some(tr(keys::Q_MONEY_UNSUPPORTED_BUTTON).to_string())
        }
        _ => None,
    }
}

/// Slice P1: `messageInvoice` card — product title/description, total
/// price, TEST badge; paid invoices link to their receipt.
pub(super) fn invoice_body(
    chat_id: ChatId,
    message_id: MessageId,
    invoice: &InvoiceContent,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let mut card = div()
        .id(("invoice-card", message_id.0 as u64))
        .flex()
        .flex_col()
        .gap_1()
        .p_3()
        .rounded(px(12.))
        // Its own surface: the bubble's white text does not read on it.
        .bg(bg_canvas())
        .text_color(text_primary())
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().text_sm().font_semibold().child("🧾"))
                .child(div().text_sm().font_semibold().child(invoice.title.clone()))
                .child(if invoice.is_test {
                    div().text_xs().text_color(warning_text()).child("TEST")
                } else {
                    div()
                }),
        );
    if !invoice.description.is_empty() {
        card = card.child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(invoice.description.clone()),
        );
    }
    card = card.child(div().text_sm().font_semibold().child(format_payment_price(
        &invoice.currency,
        invoice.total_amount,
    )));
    if invoice.receipt_message_id != 0 {
        // `receipt_message_id` is the `messagePaymentSuccessful` message
        // (schema:5270); `getPaymentReceipt` takes that message's id
        // (schema:15280).
        let receipt_id = invoice.receipt_message_id;
        card = card.child(
            Button::new(format!("invoice-receipt-{receipt_id}"))
                .label(tr(keys::Q_MONEY_VIEW_RECEIPT))
                .ghost()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_payment_receipt(chat_id, MessageId(receipt_id), cx);
                })),
        );
    }
    card.into_any_element()
}

/// Slice P1: `messagePaymentSuccessful` / `messagePaymentSuccessfulBot`
/// compact receipt row.
pub(super) fn payment_success_row(success: &PaymentSuccessContent) -> AnyElement {
    let mut label = tr_with(
        keys::Q_MONEY_PAYMENT_SUCCESSFUL,
        &[(
            "total_amount",
            &format_payment_price(&success.currency, success.total_amount),
        )],
    );
    if success.is_recurring {
        label.push_str(tr(keys::Q_MONEY_RECURRING));
    }
    div()
        .text_xs()
        .text_color(super::message_text::message_muted())
        .child(label)
        .into_any_element()
}

pub(super) fn payment_received_row(received: &PaymentReceivedContent) -> AnyElement {
    let mut label = tr_with(
        keys::Q_MONEY_PAYMENT_RECEIVED,
        &[(
            "total_amount",
            &format_payment_price(&received.currency, received.total_amount),
        )],
    );
    if received.is_recurring {
        label.push_str(tr(keys::Q_MONEY_RECURRING));
    }
    div()
        .text_xs()
        .text_color(super::message_text::message_muted())
        .child(label)
        .into_any_element()
}
