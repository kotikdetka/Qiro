//! The questions a gift's box asks as its next page: convert to Stars,
//! upgrade and the resale price. Each names what it costs or gives before
//! anything is sent; back returns to the gift.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::confirm_boxes::box_button;
use super::gift_manage_ui::{hint, stars};
use super::shell::{box_buttons, dialog_title, one_shot_dialog_content};
use gpui_kit::component::button::*;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::Input;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::gift_manage::parse_stars_input;
use qiro::lang::format::split_bold;
use qiro::lang::{keys, tr, tr_with, trn_with};
use qiro::premium_hub::ReceivedGift;
use qiro::premium_hub::gift_view::GiftForm;
use qiro::state::Session;

struct Page {
    title: &'static str,
    body: Div,
    done: Button,
}

/// `text` with its `**bold**` parts in bold.
fn marked(text: &str) -> StyledText {
    let (text, bold) = split_bold(text);
    let style = HighlightStyle {
        font_weight: Some(FontWeight::SEMIBOLD),
        ..Default::default()
    };
    StyledText::new(text).with_highlights(
        bold.into_iter()
            .map(|range| (range, style))
            .collect::<Vec<_>>(),
    )
}

impl QiroApp {
    /// The page open over the gift `gift` in its box, `None` for the gift
    /// itself.
    pub(super) fn gift_box_page(
        &self,
        gift: &ReceivedGift,
        dialog: Dialog,
        cx: &mut Context<Self>,
    ) -> Result<Dialog, Box<Dialog>> {
        let Some(session) = self.session() else {
            return Err(Box::new(dialog));
        };
        let view = &session.payments.hub.received.view;
        let page = if view.confirming() == Some(gift.id.as_str()) {
            convert_page(session, gift, cx)
        } else {
            match view.form_of(&gift.id) {
                Some(GiftForm::Upgrade { keep_details, .. }) => match gift.upgrade_cost(true) {
                    Some(cost) => upgrade_page(session, gift, *keep_details, cost, cx),
                    None => return Err(Box::new(dialog)),
                },
                Some(GiftForm::Resale { .. }) => self.resale_page(session, gift, cx),
                None => return Err(Box::new(dialog)),
            }
        };
        let refused = session.payments.hub.received.notice.clone();
        let buttons = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .child(
                box_button("gift-page-cancel", tr(keys::CANCEL), false)
                    .on_click(cx.listener(|this, _, window, cx| this.close_gift_page(window, cx))),
            )
            .child(page.done);
        let body = div()
            .debug_selector(|| "gift-box-page".to_string())
            .flex()
            .flex_col()
            .gap(px(12.))
            .text_size(px(14.))
            .child(page.body)
            .children(refused.map(|text| div().text_color(cx.theme().danger).child(text)))
            .child(box_buttons(buttons));
        Ok(dialog
            .title(dialog_title(page.title))
            .on_back(cx.listener(|this, _, window, cx| this.close_gift_page(window, cx)))
            .content(one_shot_dialog_content(body.into_any_element())))
    }

    /// Back from a page to its gift.
    fn close_gift_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_convert_gift(None, cx);
        self.set_gift_form(None, window, cx);
    }

    fn resale_page(&self, session: &Session, gift: &ReceivedGift, cx: &mut Context<Self>) -> Page {
        let input = &self.payments.gift_price_input;
        let limits = &session.payments.gifts_manage.limits;
        let typed = input.read(cx).value().to_string();
        let (min, max) = limits.resale_range();
        let price = parse_stars_input(&typed).filter(|p| limits.resale_price_ok(*p));
        let busy = session.payments.hub.received.op.is_mutating();
        let listed = gift.manage.listed;
        let id = gift.id.clone();
        let label = match price {
            Some(p) if listed => tr_with(keys::Q_MONEY_CHANGE_PRICE_TO, &[("stars", &stars(p))]),
            Some(p) => tr_with(keys::Q_MONEY_LIST_FOR, &[("stars", &stars(p))]),
            None => tr(keys::Q_MONEY_LIST_FOR_SALE).to_string(),
        };
        Page {
            title: tr(if listed {
                keys::GIFT_TRANSFER_UPDATE
            } else {
                keys::GIFT_TRANSFER_SELL
            }),
            body: div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(tr(keys::Q_MONEY_PUT_THIS_GIFT_ON_THE))
                .child(Input::new(input).aria_label(tr(keys::Q_MONEY_RESALE_PRICE_IN_STARS)))
                .child(hint(
                    tr_with(
                        keys::Q_MONEY_BETWEEN_AND,
                        &[("stars", &stars(min)), ("stars_2", &stars(max))],
                    ),
                    cx,
                )),
            done: box_button("gift-resale-yes", label, false)
                .disabled(busy || price.is_none())
                .on_click(cx.listener(move |this, _, _, cx| {
                    let typed = this.payments.gift_price_input.read(cx).value().to_string();
                    this.confirm_resale(&id, parse_stars_input(&typed), cx);
                })),
        }
    }
}

/// "Do you want to convert this gift from … to … Stars?"
fn convert_page(session: &Session, gift: &ReceivedGift, cx: &mut Context<QiroApp>) -> Page {
    let id = gift.id.clone();
    let from = match gift.sender {
        Some(sender) => session.sender_label(sender),
        None => tr(keys::Q_MONEY_HIDDEN_SENDER).to_string(),
    };
    Page {
        title: tr(keys::GIFT_CONVERT_SURE_TITLE),
        body: div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(marked(&trn_with(
                keys::GIFT_CONVERT_SURE_CONFIRM,
                gift.sell_star_count,
                &[("user", &from)],
            )))
            .child(tr(keys::GIFT_CONVERT_SURE_CAUTION)),
        done: box_button("gift-convert-yes", tr(keys::GIFT_CONVERT_SURE), false)
            .disabled(session.payments.hub.received.op.is_mutating())
            .on_click(cx.listener(move |this, _, _, cx| this.convert_gift(id.clone(), cx))),
    }
}

fn upgrade_page(
    session: &Session,
    gift: &ReceivedGift,
    keep: bool,
    cost: i64,
    cx: &mut Context<QiroApp>,
) -> Page {
    let hub = &session.payments.hub;
    let balance = hub.balance.map(|b| b.stars);
    let too_poor = balance.is_some_and(|have| have < cost);
    let id = gift.id.clone();
    let (text, label) = if cost == 0 {
        (
            tr(keys::Q_MONEY_UPGRADE_THIS_GIFT_TO_A).to_string(),
            tr(keys::GIFT_UNIQUE_UPGRADE).to_string(),
        )
    } else {
        let price = stars(cost);
        (
            tr_with(keys::Q_MONEY_UPGRADE_THIS_GIFT_TO_A_2, &[("stars", &price)]),
            tr_with(keys::GIFT_UPGRADE_BUTTON, &[("price", &price)]),
        )
    };
    Page {
        title: tr(keys::GIFT_UNIQUE_UPGRADE),
        body: div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(super::earn::star_text(text))
            .child(
                Checkbox::new("gift-upgrade-keep")
                    .label(tr(keys::Q_MONEY_KEEP_THE_ORIGINAL_SENDER_AND))
                    .checked(keep)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_keep_details(cx))),
            )
            .when(too_poor, |body| {
                body.child(hint(
                    tr_with(
                        keys::Q_MONEY_YOUR_BALANCE_IS_TOO_LOW_3,
                        &[("unwrap_or_default", &stars(balance.unwrap_or_default()))],
                    ),
                    cx,
                ))
            }),
        done: box_button("gift-upgrade-yes", label, false)
            .disabled(hub.received.op.is_mutating() || too_poor)
            .on_click(cx.listener(move |this, _, _, cx| this.confirm_upgrade(&id, keep, cx))),
    }
}
