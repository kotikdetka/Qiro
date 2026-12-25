//! Opens the payment checkout for any invoice: an invoice message, an
//! invoice link, a Stars pack, a Premium gift or a new giveaway.
//!
//! Telegram Desktop starts one `CheckoutProcess` per invoice id
//! (`payments/payments_checkout_process.cpp`). Here the same checkout
//! dialog (`ui/payments`) serves all of them: this module only builds the
//! invoice and fetches its form. Nothing is paid until the user presses Pay
//! in the checkout.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::navigation::NavigationAction;
use crate::ui::earn::star_text;
use crate::ui::os_open::open_link_in;
use crate::ui::screen_chooser::bold_marked;
use crate::ui::status_note::StatusNote;
use gpui_base::{Disableable, StyledExt};
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::gift_manage::PremiumGiftOption;
use qiro::ids::{ChatId, MessageId};
use qiro::lang::{keys, tr, tr_with, trn, trn_with};
use qiro::payment_invoice::{
    InputInvoice, giveaway_invoice, invoice_link_invoice, premium_gift_invoice,
    premium_gift_stars_invoice, stars_pack_invoice,
};
use qiro::premium_hub::group_digits;
use qiro::state::Session;
use qiro::telegram::envelope::{PaymentFormData, PaymentFormTypeData};

impl QiroApp {
    /// The checkout dialog is on screen: it was opened, and its form is
    /// loading, loaded, or failed with a note to show.
    pub(super) fn payment_dialog_visible(&self) -> bool {
        self.payments.dialog.is_some()
            && self.session().is_some_and(|s| {
                s.payments.checkout.form().is_some()
                    || s.payments.checkout.is_loading()
                    || s.payments.checkout.note().is_some()
            })
    }

    /// Fetch the `paymentForm` of `invoice` (`getPaymentForm`) and open
    /// the checkout dialog, which shows a spinner until the form lands.
    pub(super) fn start_invoice_checkout(
        &mut self,
        invoice: InputInvoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The driver replaces the checkout (and its note) only when the
        // form's request went out: a refused one, such as a new form while
        // a payment waits on its verification step, leaves the checkout
        // on screen as it was.
        let sent = self
            .live
            .as_mut()
            .map(|live| live.driver.send_payment_form_request(invoice));
        match sent {
            Some(Ok(_)) => self.open_payment_dialog(window, cx),
            _ => {
                // Nothing was asked: the checkout that was on screen, and
                // its dialog, stay as they were.
                self.set_note(StatusNote::error(tr(
                    keys::Q_MONEY_COULD_NOT_LOAD_THE_PAYMENT,
                )));
            }
        }
        cx.notify();
    }

    /// A Buy button press on an invoice message.
    pub(super) fn press_buy_button(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let invoice = InputInvoice::Message {
            chat_id,
            message_id,
        };
        self.start_invoice_checkout(invoice, window, cx);
    }

    /// An invoice link (`t.me/$slug`, `t.me/invoice/slug`).
    pub(super) fn open_invoice_link(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match invoice_link_invoice(name) {
            Some(invoice) => self.start_invoice_checkout(invoice, window, cx),
            None => self.set_status_note(
                StatusNote::info(tr(keys::Q_MONEY_THIS_INVOICE_LINK_IS_BROKEN)),
                cx,
            ),
        }
    }

    /// A pack in the Stars dialog's "Buy more Stars" list.
    pub(super) fn buy_stars_pack(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pack = self
            .session()
            .and_then(|s| s.payments.star_packs.options.items().get(index).cloned());
        match pack {
            Some(pack) => self.start_invoice_checkout(stars_pack_invoice(&pack), window, cx),
            None => self.set_status_note(
                StatusNote::silent(tr(keys::Q_MONEY_THAT_STARS_OPTION_IS_NO)),
                cx,
            ),
        }
    }

    /// A Premium option in the send-gift dialog. The message is the gift
    /// dialog's message field.
    pub(super) fn buy_premium_gift(
        &mut self,
        option: PremiumGiftOption,
        by_stars: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (recipient, limit) = match self.session() {
            Some(session) => (
                session.payments.gifts_manage.send.recipient().cloned(),
                session.payments.gift_text_length_max,
            ),
            None => (None, None),
        };
        let text = self
            .payments
            .gift_message_input
            .read(cx)
            .value()
            .to_string();
        let invoice = recipient.and_then(|recipient| {
            if by_stars {
                premium_gift_stars_invoice(&option, &recipient, &text, limit)
            } else {
                premium_gift_invoice(&option, &recipient, &text, limit)
            }
        });
        match invoice {
            Some(invoice) => self.start_invoice_checkout(invoice, window, cx),
            None => self.set_status_note(
                StatusNote::info(tr(keys::Q_MONEY_PREMIUM_CAN_ONLY_BE_GIFTED)),
                cx,
            ),
        }
    }

    /// "Start Giveaway" on a new giveaway: check the form, then open the
    /// checkout for the chosen option. The giveaway itself is created when
    /// the payment goes through.
    pub(super) fn pay_new_giveaway(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.giveaway_draft_now(cx) else {
            return;
        };
        // Its payment is out, or done: the giveaway is not bought twice.
        let settled = self.session().is_some_and(|s| {
            s.payments.giveaway_paying(draft.boosted_chat_id)
                || s.payments
                    .giveaway
                    .launches
                    .is_done_for(draft.boosted_chat_id)
        });
        if settled {
            return;
        }
        let options = self
            .session()
            .map(|s| s.payments.giveaway.options.clone())
            .unwrap_or_default();
        let note = match draft.validate(qiro::local_time::now_unix() as i32) {
            Err(error) => Some(error.text_for(&draft.limits)),
            Ok(()) => match giveaway_invoice(&draft, &options) {
                Some(invoice) => {
                    self.start_invoice_checkout(invoice, window, cx);
                    None
                }
                None => Some(tr(keys::Q_MONEY_PICK_ONE_OF_THE_OFFERED).to_string()),
            },
        };
        if let Some(form) = self.giveaway.form.as_mut() {
            form.note = note;
        }
        cx.notify();
    }

    /// "Pay" on a form paid in Stars, once or monthly: the Stars
    /// come from the balance, so there are no credentials.
    pub(super) fn submit_stars_payment(&mut self, cx: &mut Context<Self>) {
        let snapshot = self.session().map(|session| {
            (
                session.payments.checkout.form().cloned(),
                session.payments.checkout.invoice().cloned(),
                session.payments.checkout.is_paid(),
            )
        });
        let Some((Some(form), Some(request), false)) = snapshot else {
            return;
        };
        if !matches!(
            form.form_type,
            PaymentFormTypeData::Stars { .. } | PaymentFormTypeData::StarSubscription { .. }
        ) {
            return;
        }
        let sent = self.live.as_mut().map(|live| {
            live.driver.session.payments.checkout.set_note(None);
            live.driver.submit_payment_form(
                &request.invoice,
                form.id,
                "",
                "",
                serde_json::Value::Null,
                0,
            )
        });
        if !matches!(sent, Some(Ok(_))) {
            self.set_note(StatusNote::error(tr(
                keys::Q_MONEY_COULD_NOT_SUBMIT_THE_PAYMENT,
            )));
        }
        cx.notify();
    }

    /// The body of a form paid in Stars, a purchase or a monthly
    /// subscription (tdesktop `SendCreditsBox`): who sells it, what is asked
    /// and the button. The button is the only thing that sends
    /// `sendPaymentForm`; with too few Stars it leads to buying them.
    pub(super) fn stars_form_body(
        &self,
        body: Div,
        form: &PaymentFormData,
        star_count: i64,
        subscription: bool,
        session: &Session,
        cx: &mut Context<Self>,
    ) -> Div {
        let muted = cx.theme().muted_foreground;
        let seller_id = form.seller_bot_user_id;
        let seller = session
            .user(seller_id)
            .map(|user| user.display_name())
            .unwrap_or_else(|| form.product_title.clone());
        let title = if subscription {
            form.product_title.clone()
        } else {
            tr(keys::CREDITS_BOX_OUT_TITLE).to_string()
        };
        let balance = session.payments.hub.balance.map(|balance| balance.stars);
        let missing = balance.map_or(0, |balance| star_count.saturating_sub(balance));
        let digits = group_digits(star_count);
        let label = trn_with(
            if subscription {
                keys::CREDITS_BOX_OUT_SUBSCRIPTION_CONFIRM
            } else {
                keys::CREDITS_BOX_OUT_CONFIRM
            },
            star_count,
            &[("emoji", "⭐"), ("count", &digits)],
        );
        let button = Button::new("stars-payment-pay")
            .w_full()
            .h(px(44.))
            .rounded_full()
            .primary();
        let button = if session.payments.checkout_sending() {
            button.label(tr(keys::Q_MONEY_PROCESSING)).disabled(true)
        } else if session.payments.checkout.is_paid() {
            button
                .label(tr(keys::SR_MESSAGE_INVOICE_PAID))
                .disabled(true)
        } else if missing > 0 {
            button
                .label(tr(keys::CREDITS_BUY_BUTTON_SHORT))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.close_payment_dialog(cx);
                    this.navigate(NavigationAction::Stars, window, cx);
                }))
        } else {
            button
                .accessibility_label(label.clone())
                .child(star_text(label))
                .on_click(cx.listener(|this, _, _, cx| this.submit_stars_payment(cx)))
        };
        body.items_center()
            .child(self.user_avatar(seller_id, &seller, 80.))
            .child(div().text_lg().font_semibold().text_center().child(title))
            .child(bold_marked(&session.stars_confirm_text(form)).text_center())
            .when_some(balance, |body, balance| {
                body.child(div().text_xs().text_color(muted).child(star_text(tr_with(
                    keys::Q_MONEY_YOUR_BALANCE_3,
                    &[("group_digits", &group_digits(balance))],
                ))))
            })
            .when(missing > 0, |body| {
                body.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child(trn(keys::CREDITS_SMALL_BALANCE_TITLE, missing)),
                )
            })
            .child(button)
            .when(subscription, |body| body.child(self.stars_terms_line(cx)))
    }

    /// "By subscribing you agree to the Terms of Service" with its link.
    fn stars_terms_line(&self, cx: &mut Context<Self>) -> Div {
        let link = tr(keys::PAID_REACT_AGREE_LINK);
        let text = tr_with(keys::CHANNEL_INVITE_SUBSCRIPTION_TERMS, &[("link", link)]);
        let start = text.find(link).unwrap_or(text.len());
        let range = start..start.saturating_add(link.len()).min(text.len());
        let color = HighlightStyle {
            color: Some(cx.theme().link),
            ..Default::default()
        };
        let app = cx.weak_entity();
        div()
            .text_xs()
            .text_center()
            .text_color(cx.theme().muted_foreground)
            .child(
                InteractiveText::new(
                    "stars-payment-terms",
                    StyledText::new(text).with_highlights(vec![(range.clone(), color)]),
                )
                .on_click(vec![range], move |_, _, cx| {
                    open_link_in(&app, "https://telegram.org/tos/stars", cx)
                }),
            )
    }
}
