#![deny(clippy::indexing_slicing)]
use super::app::QiroApp;
use super::shell::{DialogKind, QiroShell};
use crate::ui::settings_window::rows;
use crate::ui::status_note::StatusNote;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, tr_with};
use qiro::telegram::envelope::MessageSender;

impl QiroApp {
    /// Open "Buy a collectible by name" for `chat`, the chat it buys for
    /// until it closes (`PaymentUi::marketplace`).
    pub(super) fn open_marketplace_for(
        &mut self,
        chat: Option<ChatId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(chat) = chat else {
            self.set_note(StatusNote::silent(tr(
                keys::Q_NAVIGATION_OPEN_A_PRIVATE_CHAT_OR,
            )));
            cx.notify();
            return;
        };
        let running = self
            .session()
            .and_then(|s| s.payments.marketplace_gift.as_ref())
            .filter(|g| g.is_loading() || g.is_sending())
            .map(|g| g.chat_id);
        // A purchase on its way is for the chat it started in: another
        // chat's box waits for it instead of taking it over.
        if running.is_some_and(|started_in| started_in != chat) {
            self.set_note(StatusNote::silent(tr(
                keys::Q_PEOPLE_REQUEST_ALREADY_IN_FLIGHT,
            )));
            cx.notify();
            return;
        }
        // The kept draft resumes when the session's purchase is the one it
        // asked for, whatever stage that is in and however the box closed
        // (the window, the chat left or blocked): a failure that landed
        // meanwhile shows.
        let resume = self.payments.marketplace.resumes(
            self.session()
                .and_then(|s| s.payments.marketplace_gift.as_ref()),
        );
        if self.payments.marketplace.open_for(chat, resume) {
            self.reset_marketplace_inputs(window, cx);
        }
        if running.is_some() {
            // The box is shown again over the purchase it closed on.
            if let Some(live) = self.live.as_mut()
                && let Some(gift) = live.driver.session.payments.marketplace_gift.as_mut()
            {
                gift.reopen();
            } else if let Some(gift) = self
                .demo_session
                .as_mut()
                .and_then(|session| session.payments.marketplace_gift.as_mut())
            {
                gift.reopen();
            }
        }
        self.open_box(DialogKind::Marketplace);
        cx.notify();
    }

    /// The Marketplace box closed: a purchase on its way carries on and tells
    /// its outcome in a notice.
    fn close_marketplace_box(&mut self) {
        self.payments.marketplace.close();
        if let Some(live) = self.live.as_mut()
            && let Some(gift) = live.driver.session.payments.marketplace_gift.as_mut()
        {
            gift.close();
        } else if let Some(gift) = self
            .demo_session
            .as_mut()
            .and_then(|session| session.payments.marketplace_gift.as_mut())
        {
            gift.close();
        }
    }

    /// A fresh draft starts with empty inputs: the one reset, tied to
    /// `MarketplaceBox::open_for`'s fresh branch.
    fn reset_marketplace_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for input in [
            &self.payments.marketplace_name_input,
            &self.payments.marketplace_comment_input,
        ] {
            input.update(cx, |input, cx| input.set_value("", window, cx));
        }
    }

    /// The Send Gift box's recipient, as the chat a purchase for it goes
    /// to (a user's private chat has the user's id).
    pub(super) fn send_gift_recipient_chat(&self) -> Option<ChatId> {
        let send = &self.session()?.payments.gifts_manage.send;
        let recipient = send.recipient().filter(|_| send.is_open())?;
        Some(match recipient.sender {
            MessageSender::User { user_id } => ChatId(user_id),
            MessageSender::Chat { chat_id } => ChatId(chat_id),
        })
    }

    fn load_marketplace_gift(&mut self, cx: &mut Context<Self>) {
        let name = self
            .payments
            .marketplace_name_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        // Each cause says its own reason: no chat to buy for, no connection
        // (a demo, or signed out), a request that could not be sent.
        let asked = match (self.payments.marketplace.chat(), self.live.as_mut()) {
            (None, _) => Err(tr(keys::Q_OPS_CHOOSE_A_PRIVATE_CHAT_OR)),
            (Some(_), None) => Err(tr(keys::Q_MONEY_BUYING_GIFTS_NEEDS_A_SIGNED)),
            (Some(chat), Some(live)) => live
                .driver
                .fetch_marketplace_gift(chat, &name)
                .map_err(|_| tr(keys::Q_MONEY_COULD_NOT_LOAD_GIFTS)),
        };
        match asked {
            Ok(request) => self.payments.marketplace.asked(request),
            Err(text) => self.payments.marketplace.set_error(Some(text.to_string())),
        }
        cx.notify();
    }
    pub(super) fn build_marketplace_dialog(
        app: &Entity<Self>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let close = QiroShell::on_close_kind(app, shell, DialogKind::Marketplace, |this, _, cx| {
            this.close_marketplace_box();
            cx.notify();
        });
        app.update(cx, |this, cx| {
            // The quote is the one this box's draft asked for, for its chat:
            // a purchase of another chat or an earlier box never shows here.
            let draft = this.payments.marketplace.draft().cloned();
            let gift = this
                .session()
                .and_then(|s| s.payments.marketplace_gift.clone())
                .filter(|gift| draft.as_ref().is_some_and(|d| d.shows(gift)));
            let limit = this.session().and_then(|s| s.payments.gift_text_length_max);
            let marketplace_private = this.payments.marketplace.draft().is_none_or(|d| d.private);
            let busy = gift
                .as_ref()
                .is_some_and(|g| g.is_loading() || g.is_sending());
            let mut body = div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .id("gift-instructions")
                        .role(Role::Label)
                        .aria_label(tr(keys::Q_OPS_LOAD_A_COLLECTIBLE_BY_ITS))
                        .px_4()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(tr(keys::Q_OPS_LOAD_A_COLLECTIBLE_BY_ITS)),
                )
                .child(
                    Textarea::new(&this.payments.marketplace_name_input)
                        .disabled(busy)
                        .aria_label(tr(keys::Q_OPS_COLLECTIBLE_GIFT_NAME)),
                )
                .child(
                    Button::new("gift-load")
                        .secondary()
                        .w_full()
                        .h(px(44.))
                        .rounded_full()
                        .label(tr(keys::Q_OPS_LOAD_GIFT))
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, _, cx| this.load_marketplace_gift(cx))),
                );
            // This box's own refusal (nothing was sent), apart from the
            // note a purchase's own try leaves.
            if let Some(error) = draft.as_ref().and_then(|d| d.error.clone()) {
                body = body.child(
                    div()
                        .id("gift-error")
                        .role(Role::Label)
                        .aria_label(error.clone())
                        .px_4()
                        .text_sm()
                        .text_color(crate::ui::chat_theme::danger())
                        .child(error),
                );
            }
            if let Some(gift) = gift {
                let muted = cx.theme().muted_foreground;
                let mut card = rows::card(cx).px_4().py_3().gap_1().text_sm();
                if let Some(quote) = gift.quote() {
                    let title = format!("{} — {}", quote.title, quote.name);
                    card = card.child(
                        div()
                            .id("gift-title")
                            .role(Role::Label)
                            .aria_label(title.clone())
                            .text_size(px(15.))
                            .font_semibold()
                            .child(title),
                    );
                }
                card = card.child(
                    div()
                        .id("gift-recipient")
                        .role(Role::Label)
                        .aria_label(tr_with(
                            keys::Q_OPS_RECIPIENT,
                            &[("recipient_name", &gift.recipient_name.to_string())],
                        ))
                        .child(tr_with(
                            keys::Q_OPS_RECIPIENT,
                            &[("recipient_name", &gift.recipient_name.to_string())],
                        )),
                );
                if gift.is_loading() {
                    card = card.children(crate::ui::gift_send_ui::waiting_rows(1));
                }
                if let Some(note) = gift.note() {
                    card = card.child(
                        div()
                            .id("gift-result")
                            .role(Role::Label)
                            .aria_label(note.clone())
                            .text_color(muted)
                            .child(note),
                    );
                }
                body = body.child(card);
                if let Some(quote) = gift.quote().cloned() {
                    let locked = busy || gift.is_completed();
                    let mut prices = div().flex().gap_2();
                    for price in [quote.stars, quote.ton].into_iter().flatten() {
                        prices = prices.child(
                            Button::new(format!("gift-price-{}", price.label()))
                                .map(|button| {
                                    if gift.price() == Some(price) {
                                        button.primary()
                                    } else {
                                        button.secondary()
                                    }
                                })
                                .flex_1()
                                .rounded_full()
                                .label(price.label())
                                .selected(gift.price() == Some(price))
                                .disabled(busy || gift.is_completed())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(live) = this.live.as_mut()
                                        && let Some(g) =
                                            live.driver.session.payments.marketplace_gift.as_mut()
                                    {
                                        g.select_price(price);
                                    }
                                    cx.notify();
                                })),
                        );
                    }
                    body = body
                        .child(prices)
                        .child(
                            Textarea::new(&this.payments.marketplace_comment_input)
                                .disabled(busy || gift.is_completed())
                                .aria_label(tr(keys::Q_OPS_PERSONAL_COMMENT)),
                        )
                        .child(
                            div().px_4().text_xs().text_color(muted).child(
                                limit
                                    .map(|l| {
                                        tr_with(
                                            keys::Q_OPS_UP_TO_CHARACTERS_PAID_MESSAGE,
                                            &[("l", &l.to_string())],
                                        )
                                    })
                                    .unwrap_or(
                                        tr(keys::Q_OPS_COMMENT_LIMIT_UNAVAILABLE_RELOAD_THE).into(),
                                    ),
                            ),
                        )
                        .child(
                            rows::card(cx)
                                .p_1()
                                .child(rows::switch_row(
                                    "gift-private",
                                    tr(keys::Q_OPS_COMMENT_AND_SENDER_RECEIVER_ONLY),
                                    None,
                                    marketplace_private,
                                    cx.listener(move |this, _: &bool, _, cx| {
                                        if locked {
                                            return;
                                        }
                                        if let Some(draft) =
                                            this.payments.marketplace.open_draft_mut()
                                        {
                                            draft.private.toggle();
                                        }
                                        cx.notify();
                                    }),
                                    cx,
                                ))
                                .when(locked, |card| card.opacity(0.4)),
                        );
                    if let Some(price) = gift.price() {
                        let quoted_name = quote.name.clone();
                        body = body.child(
                            Button::new("gift-buy")
                                .primary()
                                .w_full()
                                .h(px(44.))
                                .rounded_full()
                                .label(tr_with(
                                    keys::Q_OPS_BUY_FOR_AND_SEND_TO,
                                    &[
                                        ("label", &(price.label()).to_string()),
                                        ("recipient_name", &gift.recipient_name.to_string()),
                                    ],
                                ))
                                .disabled(busy || gift.is_completed())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.payments.marketplace_name_input.read(cx).value().trim()
                                        != quoted_name
                                    {
                                        this.payments.marketplace.set_error(Some(
                                            tr(keys::Q_OPS_LOAD_THE_NEWLY_ENTERED_GIFT).into(),
                                        ));
                                        cx.notify();
                                        return;
                                    }
                                    let comment = this
                                        .payments
                                        .marketplace_comment_input
                                        .read(cx)
                                        .value()
                                        .to_string();
                                    let private =
                                        this.payments.marketplace.draft().is_none_or(|d| d.private);
                                    // A refusal says why in the purchase's note.
                                    this.payments.marketplace.set_error(None);
                                    if let Some(live) = this.live.as_mut() {
                                        let _ = live
                                            .driver
                                            .buy_marketplace_gift(price, &comment, private);
                                    }
                                    cx.notify();
                                })),
                        );
                    }
                }
            }
            dialog
                .overlay(true)
                .title(crate::ui::shell::dialog_title(tr(
                    keys::Q_OPS_MARKETPLACE_COLLECTIBLE_GIFT,
                )))
                .child(body)
                .on_close(close)
                // A quote or a purchase on its way: the box stays until the
                // answer, whatever way closes it.
                .close_button(!busy)
                .overlay_closable(!busy)
                .keyboard(!busy)
        })
    }
}

crate::ui::shell::register_dialogs! {
    Marketplace => DialogSpec::new(
        4100,
        |app| app.payments.marketplace.is_open(),
        QiroApp::build_marketplace_dialog,
    )
    .close(|app, _, cx| { app.close_marketplace_box(); cx.notify(); }),
}
