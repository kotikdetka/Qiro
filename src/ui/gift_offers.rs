//! Offers to buy a collectible (Telegram Desktop `ShowOfferBuyBox`,
//! `ConfirmOfferBuyGift`, `ShowGiftSaleAcceptBox`, `ShowGiftSaleRejectBox`):
//! naming a price for someone's gift, and the seller's answer to an offer.
//! One dialog shows the current step. Only the Pay button and the two
//! answers send anything.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::dialogs::checklist::DialogSend;
use super::gift_craft_ui::with_bold;
use super::gift_market_ui::collectible_tile;
use super::gift_resale_buy::price_text;
use super::gift_transfer_view::StageView;
use super::message_text::kit_avatar_element;
use super::profile_gift_box::{gift_table, trait_rows};
use super::shell::{DialogKind, QiroShell};
use super::suggested_posts_state::BalanceFor;
use super::suggested_posts_ui::{price_amount, sender_short_name};
use crate::ui::status_note::StatusNote;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::gift_market::{
    GiftMarketPurpose, OFFER_HOURS, OFFER_HOURS_DEFAULT, compare_offer, error_note, offer_share,
};
use qiro::ids::{ChatId, MessageId};
use qiro::lang::{keys, tr, tr_with, trn};
use qiro::marketplace::GiftPrice;
use qiro::premium_hub::upgraded::Collectible;
use qiro::state::Answer;
use qiro::suggested_posts::{
    PriceCheck, SuggestedPostLimits, SuggestedPrice, currency_tabs, price_section_title,
};
use qiro::telegram::envelope::{MessageContent, MessageSender};
use std::cell::Cell;
use std::rc::Rc;

/// Side of the gift and of the avatar in the "gift → buyer" picture.
const PAIR_SIDE: f32 = 64.;

/// What the offers' dialog shows.
#[derive(Default)]
pub(super) enum GiftOffersUi {
    #[default]
    None,
    /// The seller accepts or rejects an offer.
    Answer(Box<AnswerBox>),
    /// The buyer makes one.
    Make(Box<OfferBox>),
}

impl crate::ui::on_screen::Farewell for GiftOffersUi {}

pub(super) struct AnswerBox {
    chat_id: ChatId,
    message_id: MessageId,
    accept: bool,
    gift: Collectible,
    price: GiftPrice,
    buyer: Option<MessageSender>,
    send: DialogSend,
}

pub(super) struct OfferBox {
    gift: Collectible,
    owner: i64,
    ton: bool,
    input: Entity<InputState>,
    hours: i32,
    page: OfferPage,
}

/// Where the buyer is. Duration and Confirm return to Price.
enum OfferPage {
    Price { error: Option<String> },
    Duration,
    Confirm { price: GiftPrice, send: DialogSend },
}

impl GiftOffersUi {
    fn is_open(&self) -> bool {
        !matches!(self, Self::None)
    }

    fn make_mut(&mut self) -> Option<&mut OfferBox> {
        match self {
            Self::Make(offer) => Some(offer),
            _ => None,
        }
    }

    fn send_mut(&mut self) -> Option<&mut DialogSend> {
        match self {
            Self::None => None,
            Self::Answer(answer) => Some(&mut answer.send),
            Self::Make(offer) => match &mut offer.page {
                OfferPage::Confirm { send, .. } => Some(send),
                _ => None,
            },
        }
    }
}

/// The same amount where the shared price widgets take it.
fn amount(price: GiftPrice) -> SuggestedPrice {
    match price {
        GiftPrice::Stars(n) => SuggestedPrice::Stars(n),
        GiftPrice::TonCents(n) => SuggestedPrice::TonCents(n),
    }
}

/// "50 Stars" / "12.5 Grams", for a sentence.
pub(super) fn offer_cost(price: GiftPrice) -> String {
    amount(price).label()
}

/// An offer the open account can still answer.
fn answerable(
    message: &qiro::state::HistoryMessage,
    now: i64,
) -> Option<&qiro::telegram::envelope::GiftOffer> {
    let MessageContent::Action(action) = &message.content else {
        return None;
    };
    action
        .waiting_offer()
        .filter(|offer| !message.is_outgoing && offer.ends > now)
}

/// Reject and Accept under an incoming offer that still waits.
pub(super) fn offer_buttons(
    row_id: u64,
    message: &qiro::state::HistoryMessage,
    cx: &mut Context<QiroApp>,
) -> Option<Div> {
    answerable(message, qiro::local_time::now_unix())?;
    let (chat_id, message_id) = (message.chat_id, message.id);
    let button = |accept: bool, name: &str, label, cx: &mut Context<QiroApp>| {
        Button::new(format!("gift-offer-{name}-{row_id}"))
            .label(tr(label))
            .small()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.open_gift_offer_answer(chat_id, message_id, accept, cx);
            }))
    };
    Some(
        div()
            .flex()
            .gap_2()
            .child(button(false, "reject", keys::ACTION_GIFT_OFFER_DECLINE, cx).ghost())
            .child(button(true, "accept", keys::ACTION_GIFT_OFFER_ACCEPT, cx).primary()),
    )
}

impl QiroApp {
    fn ensure_offer_limits(&mut self) {
        if let Some(live) = self.live.as_mut() {
            live.driver.ensure_gift_limits();
        }
    }

    fn show_gift_offers(&mut self, view: GiftOffersUi, cx: &mut Context<Self>) {
        self.close_gift_offer(cx);
        self.ensure_offer_limits();
        self.gift_offers = view;
        self.open_box(DialogKind::GiftOffer);
        cx.notify();
    }

    /// Accept or Reject on an offer's card.
    pub(super) fn open_gift_offer_answer(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        accept: bool,
        cx: &mut Context<Self>,
    ) {
        let found = self
            .session()
            .and_then(|s| s.histories.get(&chat_id.0)?.messages.get(&message_id.0))
            .and_then(|message| {
                let offer = answerable(message, qiro::local_time::now_unix())?;
                Some((offer.gift.clone(), offer.price, message.sender))
            });
        let Some((gift, price, buyer)) = found else {
            return;
        };
        self.show_gift_offers(
            GiftOffersUi::Answer(Box::new(AnswerBox {
                chat_id,
                message_id,
                accept,
                gift,
                price,
                buyer,
                send: DialogSend::Editing,
            })),
            cx,
        );
    }

    /// The account that can be offered a price for `gift`.
    pub(super) fn offer_owner(&self, gift: &Collectible) -> Option<i64> {
        let Some(MessageSender::User { user_id }) = gift.owner else {
            return None;
        };
        let me = self.session()?.my_user_id;
        (gift.can_send_purchase_offer && gift.resale.is_none() && Some(user_id) != me)
            .then_some(user_id)
    }

    /// "Offer to Buy" on someone's collectible.
    pub(super) fn open_gift_offer(
        &mut self,
        gift: &Collectible,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(owner) = self.offer_owner(gift) else {
            return;
        };
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(tr(keys::Q_MONEY_PRICE))
                .submit_on_enter(false)
        });
        cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            this.in_window_of(window, cx, |this, _, cx| match event {
                InputEvent::PressEnter { .. } => this.submit_offer_price(cx),
                InputEvent::Change => {
                    if let Some(OfferPage::Price { error }) =
                        this.gift_offers.make_mut().map(|offer| &mut offer.page)
                    {
                        *error = None;
                    }
                    cx.notify();
                }
                _ => {}
            });
        })
        .detach();
        let gift = gift.clone();
        self.show_gift_offers(
            GiftOffersUi::Make(Box::new(OfferBox {
                gift,
                owner,
                ton: false,
                input,
                hours: OFFER_HOURS_DEFAULT,
                page: OfferPage::Price { error: None },
            })),
            cx,
        );
    }

    fn close_gift_offer(&mut self, cx: &mut Context<Self>) {
        let mut closed = std::mem::take(&mut self.gift_offers);
        let waiting = closed.send_mut().and_then(|send| send.request());
        self.forget_dialog_request(waiting);
        cx.notify();
    }

    /// Escape, ✕ or Cancel: a later page goes back to the price.
    fn gift_offer_back(&mut self, cx: &mut Context<Self>) {
        let waiting = self.gift_offers.send_mut().and_then(|send| send.request());
        match self.gift_offers.make_mut() {
            Some(offer) if !matches!(offer.page, OfferPage::Price { .. }) => {
                offer.page = OfferPage::Price { error: None };
                self.forget_dialog_request(waiting);
                cx.notify();
            }
            _ => self.close_gift_offer(cx),
        }
    }

    fn turn_offer_page(&mut self, page: OfferPage, cx: &mut Context<Self>) {
        if let Some(offer) = self.gift_offers.make_mut() {
            offer.page = page;
        }
        cx.notify();
    }

    /// The price limits of a sale, where the price field checks them.
    fn offer_limits(&self) -> SuggestedPostLimits {
        let limits = self
            .session()
            .map(|s| s.payments.gifts_manage.limits)
            .unwrap_or_default();
        let (star_min, star_max) = limits.resale_range();
        let (ton_cent_min, ton_cent_max) = limits.resale_gram_range();
        SuggestedPostLimits {
            star_min,
            star_max,
            ton_cent_min,
            ton_cent_max,
            ..Default::default()
        }
    }

    /// Stars the owner charges for a message; an offer is one.
    fn offer_fee(&self, owner: i64) -> i64 {
        self.session()
            .map_or(0, |s| s.paid_send_price(ChatId(owner)))
    }

    /// Checks the field and turns to the confirmation.
    fn submit_offer_price(&mut self, cx: &mut Context<Self>) {
        let limits = self.offer_limits();
        let Some(offer) = self.gift_offers.make_mut() else {
            return;
        };
        if !matches!(offer.page, OfferPage::Price { .. }) {
            return;
        }
        let (ton, owner) = (offer.ton, offer.owner);
        let text = offer.input.read(cx).value().to_string();
        let error = match limits.check_price(&text, ton) {
            PriceCheck::Ok(Some(price)) => {
                let (price, full) = match price {
                    SuggestedPrice::Stars(n) => (
                        GiftPrice::Stars(n),
                        SuggestedPrice::Stars(n.saturating_add(self.offer_fee(owner))),
                    ),
                    SuggestedPrice::TonCents(n) => (GiftPrice::TonCents(n), price),
                };
                match self.suggest_shortfall(full) {
                    Some(short) => self.ask_for_balance(short, BalanceFor::Offer, cx),
                    None => self.turn_offer_page(
                        OfferPage::Confirm {
                            price,
                            send: DialogSend::Editing,
                        },
                        cx,
                    ),
                }
                return;
            }
            PriceCheck::Ok(None) | PriceCheck::Invalid => tr(keys::Q_MONEY_ENTER_A_NUMBER).into(),
            PriceCheck::TooSmall => limits.min_price_toast(ton),
            PriceCheck::TooLarge => {
                let max = if ton {
                    SuggestedPrice::TonCents(limits.ton_cent_max)
                } else {
                    SuggestedPrice::Stars(limits.star_max)
                };
                tr_with(keys::Q_MONEY_MAXIMUM_PRICE_IS, &[("label", &max.label())])
            }
        };
        self.turn_offer_page(OfferPage::Price { error: Some(error) }, cx);
    }

    /// Pay, Sell for or Reject.
    fn send_gift_offer_step(&mut self, cx: &mut Context<Self>) {
        let fee = match &self.gift_offers {
            GiftOffersUi::Make(offer) => self.offer_fee(offer.owner),
            _ => 0,
        };
        let view = &mut self.screen.gift_offers;
        if view.send_mut().is_none_or(|send| send.request().is_some()) {
            return;
        }
        let Some(live) = self.live.as_mut() else {
            self.set_note(StatusNote::info(tr(keys::Q_MONEY_DEMO_MODE_THIS_NEEDS_A)));
            cx.notify();
            return;
        };
        let (sent, purpose) = match view {
            GiftOffersUi::Answer(answer) => (
                live.driver
                    .answer_gift_offer(answer.chat_id, answer.message_id, answer.accept),
                GiftMarketPurpose::AnswerOffer,
            ),
            GiftOffersUi::Make(offer) => {
                let OfferPage::Confirm { price, .. } = &offer.page else {
                    return;
                };
                (
                    live.driver.send_gift_offer(
                        offer.owner,
                        &offer.gift.name,
                        *price,
                        offer.hours,
                        fee,
                    ),
                    GiftMarketPurpose::SendOffer,
                )
            }
            GiftOffersUi::None => return,
        };
        match sent {
            Ok(request) => {
                if let Some(send) = view.send_mut() {
                    *send = DialogSend::Sending { request };
                }
            }
            Err(_) => {
                let why = tr(keys::Q_MEDIA_COULDNT_REACH_TELEGRAM_TRY_AGAIN);
                self.set_note(StatusNote::error(error_note(purpose, why)));
            }
        }
        cx.notify();
    }

    /// Frame upkeep: the answer closes the box; a refusal, toasted by the
    /// gift market's own notes, leaves it open to try again.
    pub(in crate::ui) fn settle_gift_offer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(live) = self.live.as_mut() else {
            return;
        };
        let answer = self
            .screen
            .gift_offers
            .send_mut()
            .and_then(|send| send.settle(&mut live.driver.session.acks));
        match answer {
            None => return,
            Some(Answer::Failed(_)) => {}
            Some(Answer::Done) => {
                let made = match std::mem::take(&mut self.gift_offers) {
                    GiftOffersUi::Make(offer) => Some(offer.owner),
                    _ => None,
                };
                if let Some(owner) = made {
                    self.close_profile_gift(cx);
                    self.close_gifts(cx);
                    self.open_user_chat(owner, window, cx);
                }
            }
        }
        cx.notify();
    }

    fn gift_offer_view(&self, cx: &mut Context<Self>) -> Option<StageView> {
        match &self.gift_offers {
            GiftOffersUi::None => None,
            GiftOffersUi::Answer(answer) if answer.accept => Some(self.accept_view(answer, cx)),
            GiftOffersUi::Answer(answer) => Some(self.reject_view(answer, cx)),
            GiftOffersUi::Make(offer) => Some(match &offer.page {
                OfferPage::Price { error } => self.offer_price_view(offer, error.as_deref(), cx),
                OfferPage::Duration => self.offer_duration_view(offer, cx),
                OfferPage::Confirm { price, send } => {
                    self.offer_confirm_view(offer, *price, *send, cx)
                }
            }),
        }
    }

    fn short_name(&self, who: Option<MessageSender>) -> String {
        self.session()
            .map(|session| sender_short_name(session, who))
            .unwrap_or_default()
    }

    fn accept_view(&self, answer: &AnswerBox, cx: &mut Context<Self>) -> StageView {
        let gift = &answer.gift;
        let user = self.short_name(answer.buyer);
        let limits = self
            .session()
            .map(|s| s.payments.gifts_manage.limits)
            .unwrap_or_default();
        let share = offer_share(answer.price, &limits);
        let (name, cost, get) = (
            gift.full_name(),
            offer_cost(answer.price),
            offer_cost(share),
        );
        let ask = tr_with(
            keys::GIFT_OFFER_CONFIRM_ACCEPT,
            &[("name", &name), ("user", &user), ("cost", &cost)],
        );
        let receive = tr_with(keys::GIFT_OFFER_YOU_GET, &[("cost", &get)]);
        let compared = compare_offer(
            share,
            gift.value_usd_amount,
            self.session().and_then(|s| s.ton_wallet.ton_usd_rate),
        )
        .map(|compared| {
            let percent = format!("{}%", compared.percent);
            let key = if compared.higher {
                keys::GIFT_OFFER_HIGHER
            } else {
                keys::GIFT_OFFER_LOWER
            };
            let line = tr_with(key, &[("percent", &percent), ("name", &gift.title)]);
            let ink = if compared.good {
                cx.theme().success
            } else {
                cx.theme().danger
            };
            div()
                .text_sm()
                .text_center()
                .text_color(ink)
                .child(with_bold(line, &[&percent]))
        });
        let roots = self.media_display_roots();
        let photo = match answer.buyer {
            Some(MessageSender::User { user_id }) => self
                .session()
                .and_then(|s| s.user_photo_path(user_id))
                .and_then(|path| qiro::local_path::sandboxed_display_path(path, &roots)),
            _ => None,
        };
        let pair = h_flex()
            .justify_center()
            .items_center()
            .gap_4()
            .child(collectible_tile(
                self,
                ("gift-offer-cover", 0),
                gift,
                &roots,
                PAIR_SIDE,
                cx,
            ))
            .child(
                Icon::new(IconName::ArrowRight)
                    .with_size(px(20.))
                    .text_color(cx.theme().muted_foreground),
            )
            .child(kit_avatar_element(&user, photo.as_deref(), px(PAIR_SIDE)));
        let body = v_flex()
            .gap_3()
            .child(pair)
            .child(
                div()
                    .text_sm()
                    .child(with_bold(ask, &[&name, &user, &cost])),
            )
            .child(div().text_sm().child(with_bold(receive, &[&get])))
            .child(gift_table(trait_rows(gift, cx)))
            .children(compared)
            .into_any_element();
        let label = tr_with(keys::GIFT_OFFER_SELL_FOR, &[("price", &price_text(share))]);
        StageView {
            title: None,
            body,
            footer: self.offer_footer(send_button(answer.send, &label, cx).primary(), cx),
        }
    }

    fn reject_view(&self, answer: &AnswerBox, cx: &mut Context<Self>) -> StageView {
        let user = self.short_name(answer.buyer);
        let ask = tr_with(keys::GIFT_OFFER_CONFIRM_REJECT, &[("user", &user)]);
        let label = tr(keys::ACTION_GIFT_OFFER_DECLINE);
        StageView {
            title: Some(tr(keys::GIFT_OFFER_REJECT_TITLE).into()),
            body: div()
                .text_sm()
                .child(with_bold(ask, &[&user]))
                .into_any_element(),
            footer: self.offer_footer(send_button(answer.send, label, cx).danger(), cx),
        }
    }

    fn offer_footer(&self, confirm: Button, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .justify_end()
            .gap_2()
            .child(
                Button::new("gift-offer-cancel")
                    .label(tr(keys::CANCEL))
                    .ghost()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.gift_offer_back(cx);
                        this.close_kit_dialog_if_done(DialogKind::GiftOffer, window, cx);
                    })),
            )
            .child(confirm)
            .into_any_element()
    }

    fn offer_price_view(
        &self,
        offer: &OfferBox,
        error: Option<&str>,
        cx: &mut Context<Self>,
    ) -> StageView {
        let muted = cx.theme().muted_foreground;
        let ton = offer.ton;
        let (stars_tab, grams_tab) = currency_tabs(false);
        let tabs = TabBar::new("gift-offer-tabs")
            .pill()
            .child(Tab::new().label(stars_tab))
            .child(Tab::new().label(grams_tab))
            .selected_index(usize::from(ton))
            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                if let Some(offer) = this.gift_offers.make_mut() {
                    offer.ton = *ix == 1;
                    offer.page = OfferPage::Price { error: None };
                }
                cx.notify();
            }));
        let price = match self
            .offer_limits()
            .check_price(offer.input.read(cx).value().as_ref(), ton)
        {
            PriceCheck::Ok(price) => price,
            _ => None,
        };
        let usd = price
            .filter(|price| price.is_ton())
            .zip(self.session().and_then(|s| s.ton_wallet.ton_usd_rate))
            .map(|(price, rate)| format!("\u{2248}${:.2}", price.nanos() as f64 / 1e9 * rate));
        let prefix = if ton {
            super::earn::ton_icon(16., cx.theme().foreground)
        } else {
            super::earn::star_icon(16.)
        };
        let about = tr_with(
            if ton {
                keys::GIFT_OFFER_TON_ABOUT
            } else {
                keys::GIFT_OFFER_STARS_ABOUT
            },
            &[("name", &offer.gift.full_name())],
        );
        let user = self.short_name(offer.gift.owner);
        let mut submit = Button::new("gift-offer-submit")
            .primary()
            .label(tr(keys::GIFT_OFFER_BUTTON))
            .on_click(cx.listener(|this, _, _, cx| this.submit_offer_price(cx)));
        if let Some(price) = price {
            submit = submit.child(price_amount(price, 14., cx));
        }
        let title = tr(keys::GIFT_OFFER_DURATION);
        let body = v_flex()
            .gap_3()
            .children(self.suggest_balance(ton, cx))
            .child(div().flex().justify_center().child(tabs))
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .child(price_section_title(ton)),
            )
            .child(
                Input::new(&offer.input)
                    .prefix(prefix)
                    .aria_label(price_section_title(ton)),
            )
            .children(usd.map(|usd| div().text_sm().text_color(muted).child(usd)))
            .children(error.map(|error| {
                div()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(error.to_string())
            }))
            .child(div().text_sm().text_color(muted).child(about))
            .child(
                Button::new("gift-offer-duration")
                    .ghost()
                    .w_full()
                    .accessibility_label(title)
                    .child(
                        div().flex().w_full().justify_between().child(title).child(
                            div()
                                .text_color(super::chat_theme::accent())
                                .child(trn(keys::HOURS, offer.hours)),
                        ),
                    )
                    .on_click(
                        cx.listener(|this, _, _, cx| this.turn_offer_page(OfferPage::Duration, cx)),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(tr_with(keys::GIFT_OFFER_DURATION_ABOUT, &[("user", &user)])),
            )
            .into_any_element();
        StageView {
            title: Some(tr(keys::GIFT_OFFER_TITLE).into()),
            body,
            footer: self.offer_footer(submit, cx),
        }
    }

    fn offer_duration_view(&self, offer: &OfferBox, cx: &mut Context<Self>) -> StageView {
        let body = RadioGroup::vertical("gift-offer-hours")
            .selected_index(OFFER_HOURS.iter().position(|hours| *hours == offer.hours))
            .children(OFFER_HOURS.map(|hours| {
                Radio::new(format!("gift-offer-hours-{hours}")).label(trn(keys::HOURS, hours))
            }))
            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                if let (Some(offer), Some(hours)) =
                    (this.gift_offers.make_mut(), OFFER_HOURS.get(*ix))
                {
                    offer.hours = *hours;
                    offer.page = OfferPage::Price { error: None };
                }
                cx.notify();
            }))
            .into_any_element();
        StageView {
            title: Some(tr(keys::GIFT_OFFER_DURATION).into()),
            body,
            footer: div()
                .flex()
                .justify_end()
                .child(
                    Button::new("gift-offer-cancel")
                        .label(tr(keys::CANCEL))
                        .ghost()
                        .on_click(cx.listener(|this, _, _, cx| this.gift_offer_back(cx))),
                )
                .into_any_element(),
        }
    }

    fn offer_confirm_view(
        &self,
        offer: &OfferBox,
        price: GiftPrice,
        send: DialogSend,
        cx: &mut Context<Self>,
    ) -> StageView {
        let fee = self.offer_fee(offer.owner);
        let user = self.short_name(offer.gift.owner);
        let (name, cost) = (offer.gift.full_name(), offer_cost(price));
        let ask = tr_with(
            keys::GIFT_OFFER_CONFIRM_TEXT,
            &[("cost", &cost), ("user", &user), ("name", &name)],
        );
        let mut rows = vec![(
            tr(keys::GIFT_OFFER_TABLE_OFFER).to_string(),
            price_amount(amount(price), 14., cx),
        )];
        if fee > 0 {
            rows.push((
                tr(keys::GIFT_OFFER_TABLE_FEE).to_string(),
                price_amount(SuggestedPrice::Stars(fee), 14., cx),
            ));
        }
        rows.push((
            tr(keys::GIFT_OFFER_TABLE_DURATION).to_string(),
            div()
                .child(trn(keys::HOURS, offer.hours))
                .into_any_element(),
        ));
        let total = match price {
            GiftPrice::Stars(n) => GiftPrice::Stars(n.saturating_add(fee)),
            grams => grams,
        };
        let label = tr_with(keys::PAYMENTS_PAY_AMOUNT, &[("amount", &price_text(total))]);
        StageView {
            title: Some(tr(keys::GIFT_OFFER_CONFIRM_TITLE).into()),
            body: v_flex()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .child(with_bold(ask, &[&cost, &user, &name])),
                )
                .child(gift_table(rows))
                .into_any_element(),
            footer: self.offer_footer(send_button(send, &label, cx).primary(), cx),
        }
    }

    fn build_gift_offer_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::GiftOffer, |this, _, cx| {
                this.gift_offer_back(cx);
            });
        app.update(cx, |this, cx| {
            let Some(StageView {
                title,
                body,
                footer,
            }) = this.gift_offer_view(cx)
            else {
                return dialog.overlay(true).on_close(on_close);
            };
            let body = Rc::new(Cell::new(Some(body)));
            let dialog = dialog.overlay(true).w(px(420.));
            let dialog = match title {
                Some(title) => dialog.title(crate::ui::shell::dialog_title(title)),
                None => dialog,
            };
            dialog
                .content(crate::ui::shell::scrollable_dialog_content(
                    move |content, _, _| {
                        let body = body.take().unwrap_or_else(|| div().into_any_element());
                        content.child(body)
                    },
                ))
                .footer(footer)
                .on_close(on_close)
        })
    }
}

/// The step's sending button; it spins until the answer.
fn send_button(send: DialogSend, label: &str, cx: &mut Context<QiroApp>) -> Button {
    let busy = send.request().is_some();
    Button::new("gift-offer-send")
        .accessibility_label(label.to_string())
        .child(super::earn::star_text(label.to_string()))
        .loading(busy)
        .disabled(busy)
        .on_click(cx.listener(|this, _, _, cx| this.send_gift_offer_step(cx)))
}

crate::ui::shell::register_dialogs! {
    /// Making or answering an offer to buy a collectible, over the gift's
    /// own box it opens from.
    GiftOffer => DialogSpec::new(
        3861,
        |app| app.gift_offers.is_open(),
        QiroApp::build_gift_offer_dialog,
    )
    .close(|app, _, cx| app.close_gift_offer(cx)),
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "gift_offers_tests.rs"]
mod tests;
