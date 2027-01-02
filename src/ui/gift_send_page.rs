//! The second page of "Send a gift" (tdesktop `SendGiftBox` in
//! `boxes/star_gift_box.cpp`): how the gift will look in the chat, the
//! message, the choices, and the button with the whole price.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::earn::star_text;
use super::gift_send_list::{Fill, linked_text};
use super::premium_ui::gift_card::{CARD_RADIUS, CardLook, card_look};
use super::settings_window::rows::{card, switch_row};
use super::shell::{dialog_title, scrollable_dialog_content};
use super::wallpaper::paint_wallpaper;
use super::wallpaper_cache::Slot;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::gift_manage::{AvailableGift, GiftRecipient, PremiumGiftOption, SendPick};
use qiro::gift_market::{AttributeKind, GiftTraits};
use qiro::lang::{keys, tr, tr_pieces, tr_with, trn_decimal, trn_pieces};
use qiro::premium_hub::group_digits;
use qiro::state::Session;
use qiro::telegram::envelope::{GiftCardKind, MessageSender, StickerContent};

/// What the page sends, copied out of the session for one build.
enum Picked {
    Gift(AvailableGift),
    Premium(PremiumGiftOption),
}

impl Picked {
    fn of(session: &Session, pick: SendPick) -> Option<Self> {
        let send = &session.payments.gifts_manage.send;
        match pick {
            SendPick::Gift(_) => send.selected_gift().cloned().map(Self::Gift),
            SendPick::Premium(months) => send
                .premium_options()
                .iter()
                .find(|option| option.month_count == months)
                .cloned()
                .map(Self::Premium),
        }
    }

    fn sticker(&self) -> Option<&StickerContent> {
        match self {
            Self::Gift(gift) => gift.sticker.as_ref(),
            Self::Premium(option) => option.sticker.as_ref(),
        }
    }
}

/// `n` Stars as Telegram writes a price: the star, then the number.
fn star_price(n: i64) -> String {
    format!("\u{2605}{}", group_digits(n))
}

impl QiroApp {
    pub(super) fn gift_send_page(
        &mut self,
        dialog: Dialog,
        pick: SendPick,
        cx: &mut Context<Self>,
    ) -> Dialog {
        let app = cx.entity();
        let footer = self.gift_send_footer(pick, cx);
        dialog
            .title(dialog_title(tr(keys::GIFT_SEND_TITLE)))
            .on_back(cx.listener(|this, _, window, cx| this.pick_send_gift(None, window, cx)))
            .content(scrollable_dialog_content(move |content, window, cx| {
                let body = app.update(cx, |this, cx| this.gift_send_body(pick, window, cx));
                content.children(body)
            }))
            .when_some(footer, |dialog, footer| dialog.footer(footer))
    }

    fn gift_send_body(
        &mut self,
        pick: SendPick,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let emoji = self.group_title_emoji_toggle(window, cx);
        let error = self.send_gift_error(cx);
        let session = self.session()?;
        let to = session.payments.gifts_manage.send.recipient()?.clone();
        let picked = Picked::of(session, pick)?;
        let message = session
            .payments
            .gift_text_length_max
            .map(|max| self.gift_message_field(max, emoji, cx));
        let choices = match &picked {
            Picked::Gift(gift) => self.gift_choices(session, gift, &to, message.is_some(), cx),
            Picked::Premium(option) => self.premium_choices(session, option, &to, cx),
        };
        Some(
            div()
                .debug_selector(|| "send-gift-page".to_string())
                .flex()
                .flex_col()
                .gap_3()
                .child(self.gift_preview(session, &picked, &to, cx))
                .children(message)
                .child(choices)
                .children(error)
                .into_any_element(),
        )
    }

    /// The message field with the emoji button at its right.
    fn gift_message_field(&self, max: usize, emoji: AnyElement, cx: &mut Context<Self>) -> Div {
        let input = &self.payments.gift_message_input;
        let typed = input.read(cx).value().chars().count();
        let left = qiro::admin_extras::length_counter(typed, max);
        let over = typed > max;
        card(cx)
            .flex_row()
            .items_start()
            .gap_1()
            .pl_1()
            .pr(px(10.))
            .py(px(4.))
            .child(
                div().flex_1().min_w_0().child(
                    Textarea::new(input)
                        .appearance(false)
                        .aria_label(tr(keys::Q_MONEY_GIFT_MESSAGE)),
                ),
            )
            .children(left.map(|left| {
                div()
                    .flex_none()
                    .pt(px(9.))
                    .text_size(px(12.))
                    .text_color(if over {
                        cx.theme().danger
                    } else {
                        cx.theme().muted_foreground
                    })
                    .child(left)
            }))
            .child(div().flex_none().pt(px(6.)).child(emoji))
    }

    fn gift_choices(
        &self,
        session: &Session,
        gift: &AvailableGift,
        to: &GiftRecipient,
        with_message: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let short = session.sender_short_name(to.sender);
        let inputs = self.payments.gift_inputs;
        let upgrade = (gift.upgrade_star_count > 0 && !to.is_self).then(|| {
            let traits = GiftTraits::new(gift.id, gift.title.clone(), AttributeKind::Model);
            let about = if to.is_channel {
                keys::GIFT_SEND_UNIQUE_ABOUT_CHANNEL
            } else {
                keys::GIFT_SEND_UNIQUE_ABOUT
            };
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(card(cx).p_1().child(choice_row(
                    "send-gift-upgrade",
                    tr_with(
                        keys::GIFT_SEND_UNIQUE,
                        &[("price", &star_price(gift.upgrade_star_count))],
                    ),
                    inputs.pay_upgrade,
                    |this, on| this.payments.gift_inputs.pay_upgrade = on,
                    cx,
                )))
                .child(about_line(
                    linked_text(
                        "send-gift-upgrade-about",
                        tr_pieces(about),
                        &[
                            ("user", Fill::Plain(short.clone())),
                            ("name", Fill::Plain(short.clone())),
                            ("link", Fill::Link(tr(keys::GIFT_SEND_UNIQUE_LINK))),
                        ],
                        move |this, _, cx| this.open_gift_traits(traits.clone(), cx),
                        cx,
                    ),
                    cx,
                ))
        });
        let about = if to.is_self {
            keys::GIFT_SEND_ANONYMOUS_SELF
        } else if to.is_channel {
            keys::GIFT_SEND_ANONYMOUS_ABOUT_CHANNEL
        } else if with_message {
            keys::GIFT_SEND_ANONYMOUS_ABOUT
        } else {
            keys::GIFT_SEND_ANONYMOUS_ABOUT_PAID
        };
        div().flex().flex_col().gap_3().children(upgrade).child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(card(cx).p_1().child(choice_row(
                    "send-gift-hide-name",
                    tr(keys::GIFT_SEND_ANONYMOUS).to_string(),
                    inputs.hide_name,
                    |this, on| this.payments.gift_inputs.hide_name = on,
                    cx,
                )))
                .child(about_line(
                    tr_with(about, &[("user", &short), ("recipient", &short)]).into_any_element(),
                    cx,
                )),
        )
    }

    fn premium_choices(
        &self,
        session: &Session,
        option: &PremiumGiftOption,
        to: &GiftRecipient,
        cx: &mut Context<Self>,
    ) -> Div {
        let short = session.sender_short_name(to.sender);
        let by_stars = (option.star_count > 0).then(|| {
            let balance = session.payments.hub.balance.map(|balance| {
                about_line(
                    linked_text(
                        "premium-gift-balance",
                        tr_pieces(keys::GIFT_SEND_STARS_BALANCE),
                        &[
                            (
                                "amount",
                                // The emoji: a text run has no star icon.
                                Fill::Plain(format!("\u{2b50}{}", group_digits(balance.stars))),
                            ),
                            ("link", Fill::Link(tr(keys::GIFT_SEND_STARS_BALANCE_LINK))),
                        ],
                        |this, _, cx| this.open_stars(cx),
                        cx,
                    ),
                    cx,
                )
            });
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(card(cx).p_1().child(choice_row(
                    "premium-gift-by-stars",
                    tr_with(
                        keys::GIFT_SEND_PAY_WITH_STARS,
                        &[("amount", &star_price(option.star_count))],
                    ),
                    self.payments.gift_inputs.by_stars,
                    |this, on| this.payments.gift_inputs.by_stars = on,
                    cx,
                )))
                .children(balance)
        });
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                about_line(
                    tr_with(keys::GIFT_SEND_PREMIUM_ABOUT, &[("user", &short)]).into_any_element(),
                    cx,
                )
                .mt(px(-6.)),
            )
            .children(by_stars)
    }

    /// The gift's message as the chat will show it, over the chat's own
    /// wallpaper (tdesktop `PreviewWrap`).
    fn gift_preview(
        &self,
        session: &Session,
        picked: &Picked,
        to: &GiftRecipient,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let roots = self.media_display_roots();
        let me = session
            .my_user_id
            .map(|user_id| session.sender_short_name(MessageSender::User { user_id }))
            .unwrap_or_default();
        let typed = self.payments.gift_message_input.read(cx).value();
        let typed = typed.trim().to_string();
        let upgraded = self.payments.gift_inputs.pay_upgrade;
        let (kind, cost, title) = match picked {
            Picked::Gift(gift) => (
                GiftCardKind::Regular,
                star_price(gift.total_cost(upgraded && !to.is_self)),
                if to.is_self {
                    tr(keys::ACTION_GIFT_SELF_SUBTITLE).to_string()
                } else {
                    tr_with(keys::ACTION_GIFT_GOT_SUBTITLE, &[("user", &me)])
                },
            ),
            Picked::Premium(option) => (
                GiftCardKind::Premium,
                if self.payments.gift_inputs.by_stars && option.star_count > 0 {
                    star_price(option.star_count)
                } else {
                    option.price_label()
                },
                trn_decimal(
                    keys::ACTION_GIFT_PREMIUM_MONTHS,
                    i64::from(option.month_count),
                ),
            ),
        };
        let text = if typed.is_empty() {
            self.gift_preview_text(picked, to, cx)
        } else {
            typed.into_any_element()
        };
        let pill = tr_with(
            if to.is_self {
                keys::ACTION_GIFT_SELF_BOUGHT
            } else {
                keys::ACTION_GIFT_SENT
            },
            &[("cost", &cost)],
        );
        let view = match picked {
            Picked::Gift(gift) if upgraded && gift.upgrade_star_count > 0 && !to.is_self => {
                tr(keys::GIFT_VIEW_UNPACK)
            }
            _ => tr(keys::SCHEDULED_VIDEO_VIEW),
        };
        let look = card_look(kind);
        let fg = cx.theme().foreground;
        let sticker = self.gift_sticker(
            ("send-gift-detail", 0),
            picked.sticker(),
            look.sticker,
            &roots,
            cx,
        );
        let wallpaper = self.chat_look(session.open_chat_id().map(|chat| chat.0), cx);
        paint_wallpaper(
            div()
                .id("send-gift-preview")
                .relative()
                .w_full()
                .rounded(px(22.))
                .overflow_hidden()
                .clip_rounded()
                .bg(cx.theme().background),
            wallpaper.wallpaper.as_ref(),
            wallpaper.dimming,
            Slot::Preview,
        )
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.))
                .px_3()
                .py(px(14.))
                .child(service_line(pill, cx))
                .child(preview_card(&look, sticker, title, text, view, fg, cx)),
        )
        .into_any_element()
    }

    /// What stands on the card until a message is typed.
    fn gift_preview_text(
        &self,
        picked: &Picked,
        to: &GiftRecipient,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let gift = match picked {
            Picked::Gift(gift) => gift,
            Picked::Premium(_) => return tr(keys::ACTION_GIFT_PREMIUM_ABOUT).into_any_element(),
        };
        let upgradable = gift.upgrade_star_count > 0;
        if to.is_self && upgradable {
            return tr(keys::ACTION_GIFT_SELF_ABOUT_UNIQUE).into_any_element();
        }
        if self.payments.gift_inputs.pay_upgrade && upgradable {
            return tr(keys::ACTION_GIFT_GOT_UPGRADABLE_TEXT).into_any_element();
        }
        if to.is_channel && upgradable {
            return tr(keys::ACTION_GIFT_CHANNEL_ABOUT_UNIQUE).into_any_element();
        }
        let key = if to.is_self {
            keys::ACTION_GIFT_SELF_ABOUT
        } else if to.is_channel {
            keys::ACTION_GIFT_CHANNEL_ABOUT
        } else {
            keys::ACTION_GIFT_GOT_STARS_TEXT
        };
        let count = gift.sell_star_count;
        linked_text(
            "send-gift-preview-text",
            trn_pieces(key, count),
            &[("count", Fill::Bold(group_digits(count)))],
            |_, _, _| {},
            cx,
        )
    }

    /// What is left of a limited gift, and the button with the price.
    fn gift_send_footer(&self, pick: SendPick, cx: &mut Context<Self>) -> Option<AnyElement> {
        let session = self.session()?;
        let send = &session.payments.gifts_manage.send;
        let to = send.recipient()?;
        let picked = Picked::of(session, pick)?;
        let inputs = self.payments.gift_inputs;
        let (cost, stars, supply) = match &picked {
            Picked::Gift(gift) => {
                let total = gift.total_cost(inputs.pay_upgrade && !to.is_self);
                (star_price(total), total, gift.supply)
            }
            Picked::Premium(option) if inputs.by_stars && option.star_count > 0 => {
                (star_price(option.star_count), option.star_count, None)
            }
            Picked::Premium(option) => (option.price_label(), 0, None),
        };
        let too_poor = session
            .payments
            .hub
            .balance
            .is_some_and(|balance| balance.stars < stars);
        let max = session.payments.gift_text_length_max;
        let typed = self.payments.gift_message_input.read(cx).value();
        let too_long = max.is_some_and(|max| typed.chars().count() > max);
        let label = if send.sending() {
            tr(keys::Q_MONEY_SENDING).to_string()
        } else {
            tr_with(
                if to.is_self {
                    keys::GIFT_SEND_BUTTON_SELF
                } else {
                    keys::GIFT_SEND_BUTTON
                },
                &[("cost", &cost)],
            )
        };
        let button = Button::new("send-gift-confirm")
            .primary()
            .w_full()
            .h(px(42.))
            .rounded(px(21.))
            .accessibility_label(label.clone())
            .child(star_text(label))
            .disabled(send.sending() || too_long)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.close_group_title_emoji(cx);
                // Not enough Stars: first the page that sells them.
                if too_poor {
                    this.open_stars(cx);
                    return;
                }
                match &picked {
                    Picked::Gift(gift) => this.submit_send_gift(gift.id, cx),
                    Picked::Premium(option) => {
                        let by_stars = this.payments.gift_inputs.by_stars && option.star_count > 0;
                        this.buy_premium_gift(option.clone(), by_stars, window, cx);
                    }
                }
            }));
        Some(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(9.))
                .children(
                    supply
                        .filter(|(left, total)| *left > 0 && total > left)
                        .map(|(left, total)| supply_bar(left, total, cx)),
                )
                .child(button)
                .into_any_element(),
        )
    }
}

fn choice_row(
    id: &'static str,
    title: String,
    on: bool,
    set: fn(&mut QiroApp, bool),
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let change = cx.listener(move |this, &on: &bool, _, cx| {
        set(this, on);
        cx.notify();
    });
    switch_row(id, title, None, on, change, cx)
}

/// The small text under a choice.
fn about_line(text: AnyElement, cx: &App) -> Div {
    div()
        .px_4()
        .text_size(px(12.))
        .line_height(px(16.))
        .text_color(cx.theme().muted_foreground)
        .child(text)
}

/// The service line over the card, with its star.
fn service_line(text: String, cx: &App) -> Div {
    div()
        .max_w_full()
        .px(px(12.))
        .py(px(3.))
        .rounded_xl()
        .bg(super::chat_palette::service_bg())
        .text_size(px(super::chat_palette::SERVICE_TEXT))
        .line_height(px(18.))
        .font_semibold()
        .text_center()
        .text_color(cx.theme().secondary_foreground)
        .child(star_text(text))
}

fn preview_card(
    look: &CardLook,
    sticker: AnyElement,
    title: String,
    text: AnyElement,
    view: &'static str,
    fg: Hsla,
    cx: &App,
) -> Div {
    div()
        .w(px(look.width))
        .rounded(px(CARD_RADIUS))
        .bg(cx.theme().secondary.opacity(0.85))
        .text_color(fg)
        .px_4()
        .pb(px(look.bottom))
        .flex()
        .flex_col()
        .items_center()
        .text_center()
        .child(div().flex_none().mt(px(look.top)).child(sticker))
        .child(
            div()
                .mt(px(look.title_gap))
                .text_size(px(look.title))
                .line_height(px(18.))
                .font_semibold()
                .child(title),
        )
        .child(
            div()
                .mt(px(look.subtitle_gap))
                .max_w_full()
                .text_size(px(12.))
                .line_height(px(16.))
                .child(text),
        )
        .child(
            div()
                .mt(px(look.button_gap))
                .h(px(30.))
                .px(px(16.))
                .rounded_full()
                .bg(fg.opacity(0.1))
                .flex()
                .items_center()
                .text_size(px(13.))
                .font_semibold()
                .child(view),
        )
}

/// How many are left and sold (tdesktop `AddSoldLeftSlider`): each part is
/// as wide as its words, the rest is shared by the numbers.
fn supply_bar(left: i32, total: i32, cx: &App) -> Div {
    let sold = total.saturating_sub(left);
    let part = |count: i32| div().flex_grow(count as f32).flex_shrink_0().px(px(10.));
    div()
        .w_full()
        .h(px(30.))
        .rounded_full()
        .bg(Hsla::from(super::chat_theme::bg_subtle()))
        .flex()
        .text_size(px(13.))
        .line_height(px(30.))
        .font_semibold()
        .child(
            part(left)
                .rounded_full()
                .bg(cx.theme().primary)
                .text_color(cx.theme().primary_foreground)
                .child(trn_decimal(keys::GIFT_SEND_LIMITED_LEFT, i64::from(left))),
        )
        .child(
            part(sold)
                .text_right()
                .text_color(cx.theme().muted_foreground)
                .child(trn_decimal(keys::GIFT_SEND_LIMITED_SOLD, i64::from(sold))),
        )
}
