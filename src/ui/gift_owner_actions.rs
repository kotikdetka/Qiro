//! The owner's actions on one received gift: pin, upgrade, transfer, resale
//! price, crafting and collection membership (tdesktop's gift view box). Upgrade
//! spends Stars, so it opens an inline confirmation that names the price; the
//! handlers are in `gift_manage_ui`. Transfer opens the transfer picker
//! (`gift_transfer_ui`).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::gift_manage_ui::{hint as plain_hint, stars};
use super::message_text::format_unix_date_time;
use super::pressable::action_row;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::gift_manage::{PinGate, ResaleGate, TransferGate, parse_stars_input, pinned_ids};
use qiro::lang::{keys, tr, tr_with};
use qiro::local_time::now_unix;
use qiro::premium_hub::ReceivedGift;
use qiro::premium_hub::gift_view::GiftForm;
use qiro::state::Session;

/// One action row of the gift's card; it fades and stays inert while
/// another change is on its way.
pub(super) fn gift_action(
    id: &'static str,
    icon: IconName,
    label: impl Into<SharedString>,
    destructive: bool,
    busy: bool,
    on_click: impl Fn(&mut QiroApp, &mut Window, &mut Context<QiroApp>) + 'static,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let row = action_row(id, Some(icon), label, destructive, cx).px_4();
    if busy {
        return row.opacity(0.4).into_any_element();
    }
    row.on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
        .into_any_element()
}

/// The place of a question or a form between the rows of the gift's card.
pub(super) fn gift_form() -> Div {
    div().flex().flex_col().gap_2().px(px(14.)).py_2()
}

/// A muted line between the rows, set in like their labels.
fn hint(text: impl Into<SharedString>, cx: &App) -> Div {
    plain_hint(text, cx).px_4().py_1()
}

/// The owner's actions for the gift on screen, below the show/hide and
/// convert buttons of the gift page. `price_text` is what the resale price
/// field holds right now.
pub(super) fn gift_owner_actions(
    session: &Session,
    gift: &ReceivedGift,
    mine: bool,
    price_input: &Entity<InputState>,
    price_text: &str,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let hub = &session.payments.hub;
    let manage = &session.payments.gifts_manage;
    let busy = hub.received.op.is_mutating();
    let now = now_unix();
    let balance = hub.balance;
    let poor = |cost: i64| balance.is_some_and(|b| b.stars < cost);
    let balance_line = || {
        tr_with(
            keys::Q_MONEY_YOUR_BALANCE_IS_TOO_LOW_3,
            &[(
                "unwrap_or_default",
                &(balance.map(|b| stars(b.stars)).unwrap_or_default()).to_string(),
            )],
        )
    };
    let mut col = div().flex().flex_col();
    col = pin_section(col, gift, mine, manage, &hub.received.rows, busy, cx);
    if let Some(cost) = gift.upgrade_cost(mine) {
        col = upgrade_section(
            col,
            gift,
            hub.received.view.form_of(&gift.id),
            cost,
            poor(cost),
            &balance_line(),
            busy,
            cx,
        );
    }
    match gift.transfer_gate(mine, now) {
        TransferGate::Later(date) => {
            col = col.child(hint(
                tr_with(
                    keys::Q_MONEY_YOU_CAN_TRANSFER_THIS_GIFT,
                    &[(
                        "format_unix_date_time",
                        &(format_unix_date_time(i64::from(date))).to_string(),
                    )],
                ),
                cx,
            ));
        }
        TransferGate::Ready { .. } => col = col.child(transfer_button(gift, busy, cx)),
        // tdesktop offers Transfer for a collectible in a TON wallet too;
        // it opens "Action Locked".
        TransferGate::Unavailable if mine && gift.held_outside_telegram() && !gift.was_refunded => {
            col = col.child(transfer_button(gift, busy, cx));
        }
        TransferGate::Unavailable => {}
    }
    match gift.resale_gate(mine, now) {
        ResaleGate::Later(date) => {
            col = col.child(hint(
                tr_with(
                    keys::Q_MONEY_YOU_CAN_SELL_THIS_GIFT,
                    &[(
                        "format_unix_date_time",
                        &(format_unix_date_time(i64::from(date))).to_string(),
                    )],
                ),
                cx,
            ));
        }
        ResaleGate::TonOnly => {
            col = col.child(hint(tr(keys::Q_MONEY_THIS_GIFT_IS_LISTED_FOR), cx));
        }
        ResaleGate::Ready => {
            let form = hub.received.view.form_of(&gift.id);
            col = resale_section(col, gift, manage, form, price_input, price_text, busy, cx);
        }
        ResaleGate::Unavailable => {}
    }
    // tdesktop's "Craft" in the gift's menu (`CanCraftGift`).
    if let Some(craft) = super::gift_craft_ui::craft_gift_of(gift).filter(|_| mine) {
        col = col.child(gift_action(
            "gift-craft",
            IconName::Sparkles,
            tr(keys::GIFT_CRAFT_MENU_BUTTON),
            false,
            busy,
            move |this, _, cx| this.open_craft_info(craft.clone(), cx),
            cx,
        ));
    }
    if gift.can_delete(session.gifts_deletable()) {
        let id = gift.id.clone();
        col = col.child(
            div()
                .debug_selector(|| "gift-delete".into())
                .child(gift_action(
                    "gift-delete",
                    IconName::Trash,
                    tr(keys::GIFT_MENU_DELETE),
                    true,
                    busy,
                    move |this, window, cx| this.ask_delete_gift(&id, window, cx),
                    cx,
                )),
        );
    }
    if mine && !manage.collections().is_empty() {
        let mut chips = div().flex().flex_wrap().gap_1().px_4().pb_2();
        for collection in manage.collections() {
            let cid = collection.id;
            let gid = gift.id.clone();
            let inside = gift.in_collection(cid);
            chips = chips.child(
                Button::new(format!("gift-in-collection-{cid}"))
                    .label(if inside {
                        format!("\u{2713} {}", collection.name)
                    } else {
                        collection.name.clone()
                    })
                    .small()
                    .secondary()
                    .rounded_full()
                    .selected(inside)
                    .disabled(busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.change_collection_membership(cid, &gid, !inside, cx)
                    })),
            );
        }
        col = col
            .child(hint(tr(keys::Q_MONEY_COLLECTIONS), cx))
            .child(chips);
    }
    col.into_any_element()
}

fn pin_section(
    col: Div,
    gift: &ReceivedGift,
    mine: bool,
    manage: &qiro::gift_manage::GiftManageState,
    gifts: &[ReceivedGift],
    busy: bool,
    cx: &mut Context<QiroApp>,
) -> Div {
    // Only the unfiltered list has every pin loaded.
    if manage.active_collection != 0 {
        return col;
    }
    let id = gift.id.clone();
    let limit = manage.limits.pinned();
    match gift.pin_gate(mine, pinned_ids(gifts).len(), limit) {
        PinGate::Pin => col.child(gift_action(
            "gift-pin",
            IconName::Pin,
            tr(keys::Q_MONEY_PIN_TO_THE_TOP_OF),
            false,
            busy,
            move |this, _, cx| this.pin_received_gift(&id, true, cx),
            cx,
        )),
        PinGate::Unpin => col.child(gift_action(
            "gift-unpin",
            IconName::PinOff,
            tr(keys::Q_MONEY_UNPIN_FROM_THE_TOP),
            false,
            busy,
            move |this, _, cx| this.pin_received_gift(&id, false, cx),
            cx,
        )),
        PinGate::Full => col.child(hint(
            tr_with(
                keys::Q_MONEY_YOU_CAN_PIN_UP_TO,
                &[("limit", &limit.to_string())],
            ),
            cx,
        )),
        PinGate::Unavailable => col,
    }
}

#[allow(clippy::too_many_arguments)]
fn upgrade_section(
    col: Div,
    gift: &ReceivedGift,
    form: Option<&GiftForm>,
    cost: i64,
    too_poor: bool,
    balance_line: &str,
    busy: bool,
    cx: &mut Context<QiroApp>,
) -> Div {
    let id = gift.id.clone();
    let Some(GiftForm::Upgrade { keep_details, .. }) = form else {
        return col.child(gift_action(
            "gift-upgrade",
            IconName::Sparkles,
            if cost == 0 {
                tr(keys::Q_MONEY_UPGRADE_TO_A_COLLECTIBLE_FREE).to_string()
            } else {
                tr_with(
                    keys::Q_MONEY_UPGRADE_TO_A_COLLECTIBLE,
                    &[("stars", &(stars(cost)).to_string())],
                )
            },
            false,
            busy,
            move |this, window, cx| this.set_gift_form(Some(GiftForm::upgrade(false)), window, cx),
            cx,
        ));
    };
    let keep = *keep_details;
    let mut p = gift_form().child(div().text_sm().child(crate::ui::earn::star_text(
        if cost == 0 {
            tr(keys::Q_MONEY_UPGRADE_THIS_GIFT_TO_A).to_string()
        } else {
            tr_with(
                keys::Q_MONEY_UPGRADE_THIS_GIFT_TO_A_2,
                &[("stars", &(stars(cost)).to_string())],
            )
        },
    )));
    p = p.child(
        Checkbox::new("gift-upgrade-keep")
            .label(tr(keys::Q_MONEY_KEEP_THE_ORIGINAL_SENDER_AND))
            .checked(keep)
            .on_click(cx.listener(|this, _, _, cx| this.toggle_keep_details(cx))),
    );
    if too_poor {
        p = p.child(plain_hint(balance_line.to_string(), cx));
    }
    col.child(
        p.child(
            div()
                .flex()
                .gap_2()
                .child(
                    Button::new("gift-upgrade-yes")
                        .label(if cost == 0 {
                            tr(keys::GIFT_UNIQUE_UPGRADE).to_string()
                        } else {
                            tr_with(
                                keys::GIFT_UPGRADE_BUTTON,
                                &[("price", &(stars(cost)).to_string())],
                            )
                        })
                        .primary()
                        .h(px(44.))
                        .flex_1()
                        .rounded_full()
                        .disabled(busy || too_poor)
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.confirm_upgrade(&id, keep, cx)),
                        ),
                )
                .child(
                    Button::new("gift-upgrade-no")
                        .label(tr(keys::CANCEL))
                        .secondary()
                        .h(px(44.))
                        .flex_1()
                        .rounded_full()
                        .on_click(
                            cx.listener(|this, _, window, cx| this.set_gift_form(None, window, cx)),
                        ),
                ),
        ),
    )
}

/// "Transfer": opens the transfer picker (tdesktop `ShowTransferGiftBox`).
fn transfer_button(gift: &ReceivedGift, busy: bool, cx: &mut Context<QiroApp>) -> AnyElement {
    let id = gift.id.clone();
    gift_action(
        "gift-transfer",
        IconName::Send,
        tr(keys::GIFT_TRANSFER_BUTTON),
        false,
        busy,
        move |this, window, cx| this.open_gift_transfer(&id, window, cx),
        cx,
    )
}

fn resale_section(
    col: Div,
    gift: &ReceivedGift,
    manage: &qiro::gift_manage::GiftManageState,
    form: Option<&GiftForm>,
    price_input: &Entity<InputState>,
    price_text: &str,
    busy: bool,
    cx: &mut Context<QiroApp>,
) -> Div {
    let id = gift.id.clone();
    let listed = gift.manage.listed;
    let open = matches!(form, Some(GiftForm::Resale { .. }));
    if !open {
        let edit = gift_action(
            "gift-resale",
            IconName::Tag,
            if listed {
                tr(keys::Q_MONEY_CHANGE_THE_PRICE)
            } else {
                tr(keys::Q_MONEY_SELL_ON_THE_MARKETPLACE)
            },
            false,
            busy,
            move |this, window, cx| this.set_gift_form(Some(GiftForm::resale()), window, cx),
            cx,
        );
        if !listed {
            return col.child(edit);
        }
        return col
            .child(hint(
                tr_with(
                    keys::Q_MONEY_ON_SALE_FOR,
                    &[(
                        "resale_star_count",
                        &(stars(gift.manage.resale_star_count)).to_string(),
                    )],
                ),
                cx,
            ))
            .child(edit)
            .child(gift_action(
                "gift-resale-remove",
                IconName::X,
                tr(keys::Q_MONEY_REMOVE_FROM_SALE),
                false,
                busy,
                move |this, _, cx| this.confirm_resale(&id, None, cx),
                cx,
            ));
    }
    let (min, max) = manage.limits.resale_range();
    let price = parse_stars_input(price_text).filter(|p| manage.limits.resale_price_ok(*p));
    col.child(
        gift_form()
            .child(
                div()
                    .text_sm()
                    .child(tr(keys::Q_MONEY_PUT_THIS_GIFT_ON_THE)),
            )
            .child(Input::new(price_input).aria_label(tr(keys::Q_MONEY_RESALE_PRICE_IN_STARS)))
            .child(plain_hint(
                tr_with(
                    keys::Q_MONEY_BETWEEN_AND,
                    &[
                        ("stars", &(stars(min)).to_string()),
                        ("stars_2", &(stars(max)).to_string()),
                    ],
                ),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("gift-resale-yes")
                            .label(match price {
                                Some(p) if listed => tr_with(
                                    keys::Q_MONEY_CHANGE_PRICE_TO,
                                    &[("stars", &(stars(p)).to_string())],
                                ),
                                Some(p) => tr_with(
                                    keys::Q_MONEY_LIST_FOR,
                                    &[("stars", &(stars(p)).to_string())],
                                ),
                                None => tr(keys::Q_MONEY_LIST_FOR_SALE).to_string(),
                            })
                            .primary()
                            .h(px(44.))
                            .flex_1()
                            .rounded_full()
                            .disabled(busy || price.is_none())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let typed =
                                    this.payments.gift_price_input.read(cx).value().to_string();
                                this.confirm_resale(&id, parse_stars_input(&typed), cx)
                            })),
                    )
                    .child(
                        Button::new("gift-resale-no")
                            .label(tr(keys::CANCEL))
                            .secondary()
                            .h(px(44.))
                            .flex_1()
                            .rounded_full()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.set_gift_form(None, window, cx)
                            })),
                    ),
            ),
    )
}
