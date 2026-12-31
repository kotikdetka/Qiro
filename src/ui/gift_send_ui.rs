//! "Send a gift": the gifts `getAvailableGifts` lists for the open chat's
//! user or channel, a message, "hide my name" and the optional prepaid
//! upgrade (tdesktop `boxes/star_gift_box.cpp`, `GiftBox` / `SendGiftBox`).
//! A gift is paid with Stars from the balance, only by the button that names
//! the total. Telegram Premium gift options are paid in the payment
//! checkout (`ui/invoice_checkout.rs`), not from the Stars balance.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::earn::stars_label;
use super::gift_manage_ui::stars;
use super::payments_state::SendGiftInputs;
use super::settings_window::rows::{card, card_note, section_heading, switch_row};
use super::shell::{DialogKind, QiroShell};
use crate::ui::gift_market_state::OpeningFrom;
use crate::ui::status_note::StatusNote;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::gift_manage::{AvailableGift, SendGate};
use qiro::gift_market::{auction_tile, resale_tile_price};
use qiro::lang::{keys, tr, tr_with};
use qiro::local_time::now_unix;
use qiro::premium_hub::group_digits;
use qiro::state::Session;
use std::cell::Cell;
use std::rc::Rc;

/// Qiro `giftBoxGiftRadius`, `giftBoxGiftSkip`, `giftBoxGiftHeight`,
/// `giftBoxStickerSize` (`ui/effects/credits.style`).
const TILE_RADIUS: f32 = 16.0;
const TILE_GAP: f32 = 12.0;
const TILE_H: f32 = 164.0;
const TILE_STICKER: f32 = 80.0;

/// Three tiles a row, as Qiro's gift box.
pub(super) fn tile_grid() -> Div {
    div().grid().grid_cols(3).gap(px(TILE_GAP))
}

/// Blank tiles that hold a grid's place until its list answers, so the
/// window opens at its full size (DESIGN.md «Окно сразу в полный размер»).
pub(super) fn waiting_tiles(count: usize, height: f32) -> impl Iterator<Item = Skeleton> {
    (0..count).map(move |_| Skeleton::new().h(px(height)).rounded(px(TILE_RADIUS)))
}

/// The same for a list of price rows.
pub(super) fn waiting_rows(count: usize) -> impl Iterator<Item = Skeleton> {
    (0..count).map(|_| Skeleton::new().h(px(28.)).rounded(px(TILE_RADIUS)))
}

/// The Premium tile's picture, with its place above the length.
const PREMIUM_STICKER: f32 = 58.;

/// A gift tile's card: filled like a settings card, a hover step lighter.
fn tile_card(cx: &App) -> Div {
    // DESIGN.md step 4: hover.
    let hover: Hsla = super::chat_theme::bg_subtle().into();
    div()
        .relative()
        .h(px(TILE_H))
        .rounded(px(TILE_RADIUS))
        .bg(cx.theme().tokens.group_box)
        .overflow_hidden()
        .flex()
        .flex_col()
        .items_center()
        .pt(px(14.))
        .pb(px(12.))
        .px_2()
        .gap(px(6.))
        .hover(move |s| s.bg(hover))
}

/// The price pill under a tile's sticker (Qiro `giftBoxButtonPadding`,
/// radius half its height): `tint` at 12% behind text in `tint`.
fn price_pill(tint: Hsla, content: impl IntoElement) -> Div {
    div()
        .h(px(26.))
        .px(px(10.))
        .rounded_full()
        .bg(tint.opacity(0.12))
        .text_color(tint)
        .text_size(px(13.))
        .font_semibold()
        .flex()
        .items_center()
        .justify_center()
        .child(content)
}

/// The corner ribbon: a small round badge (Qiro `giftBoxGiftBadgeFont`).
fn tile_badge(text: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .absolute()
        .top(px(8.))
        .right(px(8.))
        .h(px(18.))
        .px(px(7.))
        .rounded_full()
        .bg(color)
        .text_size(px(10.))
        .font_semibold()
        .text_color(gpui_kit::white())
        .flex()
        .items_center()
        .child(text.into())
}

impl QiroApp {
    /// Open the dialog for the open chat's user or channel.
    pub(super) fn open_send_gift_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chat = self.session().and_then(|s| s.open_chat_id());
        self.open_send_gift_in(chat, window, cx);
    }

    /// Open the dialog for the user or channel of `chat` (a gift message's
    /// "Send Another Gift").
    pub(super) fn open_send_gift_for(
        &mut self,
        chat: qiro::ids::ChatId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_send_gift_in(Some(chat), window, cx);
    }

    fn open_send_gift_in(
        &mut self,
        chat: Option<qiro::ids::ChatId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sending = self.gift_send_out();
        let opened = chat.and_then(|chat| {
            self.live
                .as_mut()
                .map(|live| live.driver.open_send_gift(chat))
        });
        if matches!(opened, Some(Ok(()))) {
            // Reopening for the send that is out keeps what was typed.
            if !sending {
                self.reset_gift_inputs(false, window, cx);
            }
            self.open_box(DialogKind::SendGift);
        } else if sending && chat.is_some() {
            self.set_note(StatusNote::silent(tr(keys::Q_MONEY_GIFT_IS_BEING_SENT)));
        } else {
            self.set_note(StatusNote::silent(tr(keys::Q_MONEY_OPEN_A_CHAT_WITH_A)));
        }
        cx.notify();
    }

    /// Open the dialog for a user picked by id: the birthday suggestion and
    /// the gift recipient list (tdesktop `ShowStarGiftBox`).
    pub(super) fn open_send_gift_to_user(
        &mut self,
        user_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sending = self.gift_send_out();
        let opened = match self.live.as_mut() {
            Some(live) => live.driver.open_send_gift_to_user(user_id).is_ok(),
            None => self.demo_session.as_mut().is_some_and(|session| {
                let Some(recipient) = session.gift_recipient_user(user_id) else {
                    return false;
                };
                session.payments.gifts_manage.send =
                    qiro::gift_manage::SendGiftState::opened_for(recipient);
                true
            }),
        };
        if opened {
            if !sending {
                self.reset_gift_inputs(false, window, cx);
            }
            self.open_box(DialogKind::SendGift);
        } else if sending {
            self.set_note(StatusNote::silent(tr(keys::Q_MONEY_GIFT_IS_BEING_SENT)));
        } else {
            self.set_note(StatusNote::error(tr(keys::Q_MONEY_COULDNT_OPEN_THE_GIFTS)));
        }
        cx.notify();
    }

    /// While the box is open, fetch the gift stickers it draws. Derived
    /// from the state each frame; a download asked for or done is skipped.
    pub(in crate::ui) fn sync_send_gift_files(&mut self) {
        let downloads = self
            .session()
            .map(|s| send_gift_downloads(&s.payments.gifts_manage.send))
            .unwrap_or_default();
        if let Some(live) = self.live.as_mut() {
            for id in downloads {
                let _ = live.driver.download_file(id, 8);
            }
        }
    }

    /// A `sendGift` of the open dialog is out.
    fn gift_send_out(&self) -> bool {
        self.session()
            .is_some_and(|s| s.payments.gifts_manage.send.sending())
    }

    /// A send or buy step begins: the message is emptied and the choices
    /// beside it are replaced whole (`hide_name` preset for a gift to
    /// oneself).
    pub(super) fn reset_gift_inputs(
        &mut self,
        hide_name: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.payments.gift_message_input.update(cx, |input, cx| {
            input.set_value("", window, cx);
            // The field is made before the language loads; name it now.
            input.set_placeholder(tr(keys::Q_MONEY_ADD_A_MESSAGE_OPTIONAL), window, cx);
        });
        self.reset_gift_choices(hide_name);
    }

    /// The choices beside the message are replaced whole; the typed message
    /// stays (a buy step began from the send box and Back returns to it).
    pub(super) fn reset_gift_choices(&mut self, hide_name: bool) {
        self.payments.gift_inputs = SendGiftInputs {
            hide_name,
            ..SendGiftInputs::default()
        };
    }

    pub(super) fn close_send_gift_dialog(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            live.driver.close_send_gift();
        } else if let Some(session) = self.demo_session.as_mut() {
            session.payments.gifts_manage.send.close();
        }
        cx.notify();
    }

    fn pick_send_gift(&mut self, id: Option<i64>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            live.driver.select_send_gift(id);
        }
        let is_self = self
            .session()
            .and_then(|s| s.payments.gifts_manage.send.recipient())
            .is_some_and(|r| r.is_self);
        self.reset_gift_inputs(is_self, window, cx);
        cx.notify();
    }

    /// A gift that is held back: Telegram answers whether it can go, and the
    /// answer picks it or says why not (`gift_transfer_frame_upkeep`).
    fn check_send_gift(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .live
            .as_mut()
            .is_some_and(|live| live.driver.check_send_gift(id).is_ok())
        {
            let is_self = self
                .session()
                .and_then(|s| s.payments.gifts_manage.send.recipient())
                .is_some_and(|r| r.is_self);
            self.reset_gift_inputs(is_self, window, cx);
        }
        cx.notify();
    }

    fn retry_send_gift_lists(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut()
            && live.driver.retry_send_gift_lists().is_err()
        {
            self.set_note(StatusNote::error(tr(keys::Q_MONEY_COULDNT_OPEN_THE_GIFTS)));
        }
        cx.notify();
    }

    fn submit_send_gift(&mut self, gift_id: i64, cx: &mut Context<Self>) {
        let text = self
            .payments
            .gift_message_input
            .read(cx)
            .value()
            .to_string();
        let (hide, upgrade) = (
            self.payments.gift_inputs.hide_name,
            self.payments.gift_inputs.pay_upgrade,
        );
        let sent = self
            .live
            .as_mut()
            .map(|live| live.driver.send_star_gift(gift_id, &text, hide, upgrade));
        if let Some(Err(_)) = sent {
            self.set_note(StatusNote::error(tr(keys::Q_MONEY_COULD_NOT_SEND_THE_GIFT)));
        }
        cx.notify();
    }

    pub(super) fn build_send_gift_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close = QiroShell::on_close_kind(app, shell, DialogKind::SendGift, |this, _, cx| {
            this.close_send_gift_dialog(cx);
        });
        app.update(cx, |this, cx| {
            let roots = this.media_display_roots();
            let Some(session) = this.session() else {
                return dialog.overlay(true).on_close(on_close);
            };
            let send = &session.payments.gifts_manage.send;
            let title = match send.recipient() {
                Some(r) if r.is_self => tr(keys::Q_MONEY_SEND_A_GIFT_TO_YOURSELF).to_string(),
                Some(r) => tr_with(
                    keys::Q_MONEY_SEND_A_GIFT_TO_2,
                    &[("name", &r.name.to_string())],
                ),
                None => tr(keys::GIFT_SEND_TITLE).to_string(),
            };
            let dialog = dialog
                .overlay(true)
                .title(crate::ui::shell::dialog_title(title));
            let picked = send.selected_gift().is_some();
            let muted = cx.theme().muted_foreground;
            let mut body = div().flex().flex_col().gap_3();
            if let Some(done) = send.done_line() {
                body = body.child(
                    div()
                        .text_sm()
                        .text_color(super::chat_theme::success())
                        .child(done.to_string()),
                );
            }
            if let Some(error) = send.error_line() {
                let mut row = div().flex().items_center().justify_between().gap_2().child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child(error.to_string()),
                );
                if send.lists_failed() {
                    // A failed list is asked again from here, never from a draw.
                    row = row.child(
                        Button::new("gift-lists-retry")
                            .label(tr(keys::BOT_DOWNLOAD_RETRY))
                            .secondary()
                            .rounded_full()
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| this.retry_send_gift_lists(cx))),
                    );
                }
                body = body.child(row);
            }
            if let Some(selected) = send.selected_gift() {
                body = body.child(selected_gift_panel(this, session, selected, &roots, cx));
            } else {
                if send.premium_loading() || !send.premium_options().is_empty() {
                    body = body.child(premium_section(this, session, &roots, cx));
                }
                // Qiro: a heading over the grid, the balance at its right.
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pr_1()
                        .child(section_heading(tr(keys::Q_MONEY_GIFTS_FOR_STARS), cx))
                        .children(session.payments.hub.balance.map(|balance| {
                            stars_label(
                                12.,
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(muted)
                                    .child(group_digits(balance.stars)),
                            )
                        })),
                );
                if send.gifts_answered_empty() {
                    body = body.child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .child(tr(keys::Q_MONEY_NO_GIFTS_ARE_AVAILABLE)),
                    );
                }
                let grid = tile_grid().children(
                    send.gifts()
                        .iter()
                        .enumerate()
                        .map(|(ix, gift)| gift_tile(this, session, ix, gift, &roots, cx)),
                );
                let grid = grid.when(send.gifts_loading() && send.gifts().is_empty(), |grid| {
                    grid.children(waiting_tiles(12, TILE_H))
                });
                body = body.child(grid).child(
                    Button::new("gift-by-name")
                        .label(tr(keys::Q_MONEY_BUY_A_COLLECTIBLE_BY_NAME))
                        .w_full()
                        .on_click(cx.listener(|this, _, window, cx| {
                            // It buys for this box's recipient, not the
                            // chat open behind it.
                            let chat = this.send_gift_recipient_chat();
                            this.close_send_gift_dialog(cx);
                            this.open_marketplace_for(chat, window, cx);
                        })),
                );
            }
            dialog
                .content(crate::ui::shell::scrollable_dialog_content({
                    let body = Rc::new(Cell::new(Some(body.into_any_element())));
                    move |content, _, _| {
                        let body = body.take().unwrap_or_else(|| div().into_any_element());
                        content.child(body)
                    }
                }))
                // A picked gift is the list's next page: the arrow returns.
                .when(picked, |dialog| {
                    dialog.on_back(
                        cx.listener(|this, _, window, cx| this.pick_send_gift(None, window, cx)),
                    )
                })
                .on_close(on_close)
        })
    }
}

/// The sticker files the open box draws (none while it is closed).
fn send_gift_downloads(send: &qiro::gift_manage::SendGiftState) -> Vec<qiro::ids::FileId> {
    if !send.is_open() {
        return Vec::new();
    }
    send.gifts()
        .iter()
        .filter_map(|g| g.sticker.as_ref())
        .chain(
            send.premium_options()
                .iter()
                .filter_map(|option| option.sticker.as_ref()),
        )
        .filter_map(|s| s.display_file_id())
        .collect()
}

/// What a tile does besides sending: an auction or the resale list.
enum TileMarket {
    None,
    /// Badge ("auction" / "soon") and line ("Join" / "View").
    Auction(&'static str, &'static str),
    /// Sold out with listings on resale: the lowest price line.
    Resale(String),
}

fn gift_tile(
    app: &QiroApp,
    session: &Session,
    ix: usize,
    gift: &AvailableGift,
    roots: &[std::path::PathBuf],
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let send = &session.payments.gifts_manage.send;
    let now = now_unix();
    let gate = send
        .recipient()
        .map(|r| gift.gate(r, session.payments.premium_option == Some(true), now))
        .unwrap_or(SendGate::SoldOut);
    let to_channel = send.recipient().is_some_and(|r| r.is_channel);
    let market = match gift.auction.as_ref() {
        // Auction bids go to people only (`placeGiftAuctionBid.user_id`).
        Some(info) if !to_channel => {
            let (badge, line) = auction_tile(info.start_date, gift.sold_out(), now);
            TileMarket::Auction(badge, line)
        }
        Some(_) => TileMarket::None,
        None if gift.sold_out() && gift.resale_count > 0 => TileMarket::Resale(resale_tile_price(
            gift.min_resale_star_count,
            gift.resale_count,
        )),
        None => TileMarket::None,
    };
    let ready = gate == SendGate::Ready;
    let held_back = matches!(gate, SendGate::Later(_));
    let clickable = ready || held_back || !matches!(market, TileMarket::None);
    let id = gift.id;
    let reason = match (&market, gate) {
        (TileMarket::None, SendGate::Auction) => Some(tr(keys::Q_MONEY_NOT_FOR_CHANNELS)),
        (TileMarket::None, gate) => gate.reason(),
        _ => None,
    };
    let gold: Hsla = rgb(super::earn::STAR_GOLD).into();
    let (badge, price, line) = match &market {
        TileMarket::Auction(badge, line) => (
            Some((*badge, cx.theme().warning)),
            price_pill(cx.theme().warning, *line),
            String::new(),
        ),
        TileMarket::Resale(price) => (
            Some((
                tr(keys::GIFT_STARS_RESALE),
                super::chat_theme::success().into(),
            )),
            price_pill(gold, stars_label(14., price.clone())),
            String::new(),
        ),
        TileMarket::None => (
            None,
            price_pill(gold, stars_label(14., group_digits(gift.star_count))),
            reason
                .map(str::to_string)
                .or_else(|| gift.supply_label())
                .unwrap_or_default(),
        ),
    };
    let label = match &market {
        TileMarket::Auction(badge, line) => tr_with(
            keys::Q_MONEY_GIFT_AUCTION,
            &[("badge", badge), ("line", line)],
        ),
        TileMarket::Resale(price) => tr_with(
            keys::Q_MONEY_GIFT_ON_RESALE_FROM_STARS,
            &[("price", &price.to_string())],
        ),
        TileMarket::None => tr_with(
            keys::Q_MONEY_GIFT_FOR,
            &[
                ("star_count", &(stars(gift.star_count)).to_string()),
                (
                    "unwrap_or_default",
                    &(reason.map(|r| format!(", {r}")).unwrap_or_default()).to_string(),
                ),
            ],
        ),
    };
    let tile = tile_card(cx)
        .id(("send-gift-tile", ix as u64))
        .role(gpui_kit::Role::Button)
        .aria_label(label)
        .child(app.gift_sticker(
            ("send-gift-sticker", ix as u64),
            gift.sticker.as_ref(),
            TILE_STICKER,
            roots,
            cx,
        ))
        .child(price)
        .when(!line.is_empty(), |tile| {
            tile.child(
                div()
                    .max_w_full()
                    .truncate()
                    .text_size(px(11.))
                    .text_color(cx.theme().muted_foreground)
                    .child(line),
            )
        })
        .children(badge.map(|(text, color)| tile_badge(text, color)));
    if !clickable {
        // DESIGN.md: unavailable is 40% see-through.
        return tile.opacity(0.6).into_any_element();
    }
    let auction_id = gift.auction.as_ref().map(|info| info.id.clone());
    let title = gift.title.clone();
    let resale = matches!(market, TileMarket::Resale(_));
    tile.cursor_pointer()
        .tab_index(0)
        .on_click(cx.listener(move |this, _, window, cx| {
            if let Some(auction_id) = auction_id.as_deref() {
                this.open_gift_auction(id, auction_id, OpeningFrom::SendBox, cx);
            } else if resale {
                this.open_gift_resale(id, &title, cx);
            } else if held_back {
                this.check_send_gift(id, window, cx);
            } else {
                this.pick_send_gift(Some(id), window, cx);
            }
        }))
        .into_any_element()
}

fn selected_gift_panel(
    this: &QiroApp,
    session: &Session,
    gift: &AvailableGift,
    roots: &[std::path::PathBuf],
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let send = &session.payments.gifts_manage.send;
    let Some(recipient) = send.recipient() else {
        return div().into_any_element();
    };
    let pay_upgrade = this.payments.gift_inputs.pay_upgrade && gift.upgrade_star_count > 0;
    let total = gift.total_cost(pay_upgrade);
    let balance = session.payments.hub.balance;
    let too_poor = balance.is_some_and(|b| b.stars < total);
    let limit = session.payments.gift_text_length_max;
    let id = gift.id;
    let gold: Hsla = rgb(super::earn::STAR_GOLD).into();
    let mut col = div()
        .flex()
        .flex_col()
        .gap_3()
        // Qiro's preview: the sticker and its price on a card.
        .child(
            card(cx)
                .items_center()
                .gap(px(8.))
                .pt(px(16.))
                .pb(px(14.))
                .child(this.gift_sticker(
                    ("send-gift-detail", 0),
                    gift.sticker.as_ref(),
                    112.,
                    roots,
                    cx,
                ))
                .child(price_pill(
                    gold,
                    stars_label(14., group_digits(gift.star_count)),
                ))
                .children(gift.supply_label().map(|l| {
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(l)
                })),
        );
    if let Some(max) = limit {
        col = col.child(message_card(this, max, cx));
    }
    let mut toggles = card(cx).p_1().child(switch_row(
        "send-gift-hide-name",
        tr(keys::Q_MONEY_HIDE_MY_NAME_AND_MESSAGE),
        None,
        this.payments.gift_inputs.hide_name,
        cx.listener(|this, &on: &bool, _, cx| {
            this.payments.gift_inputs.hide_name = on;
            cx.notify();
        }),
        cx,
    ));
    let upgrade = gift.upgrade_star_count > 0 && !recipient.is_self;
    if upgrade {
        toggles = toggles.child(switch_row(
            "send-gift-upgrade",
            tr_with(
                keys::Q_LEFTOVERS_ALSO_PAY_FOR_UPGRADE,
                &[("price", &(stars(gift.upgrade_star_count)).to_string())],
            ),
            None,
            pay_upgrade,
            cx.listener(|this, &on: &bool, _, cx| {
                this.payments.gift_inputs.pay_upgrade = on;
                cx.notify();
            }),
            cx,
        ));
    }
    col = col.child(toggles);
    if upgrade {
        col = col.child(card_note(tr(keys::Q_MONEY_THE_RECEIVER_CAN_TURN_IT), cx));
    }
    let left = balance
        .map(|b| {
            tr_with(
                keys::Q_REST_LEFT_AFTER,
                &[("max", &(stars((b.stars - total).max(0))).to_string())],
            )
        })
        .unwrap_or_default();
    col = col.child(card_note(
        &tr_with(
            keys::Q_MONEY_THIS_TAKES_FROM_YOUR_BALANCE,
            &[
                ("stars", &(stars(total)).to_string()),
                ("unwrap_or_default", &left),
            ],
        ),
        cx,
    ));
    if too_poor {
        col = col.child(
            div()
                .px_4()
                .text_xs()
                .text_color(cx.theme().danger)
                .child(tr(keys::Q_MONEY_YOUR_BALANCE_IS_TOO_LOW)),
        );
    }
    col.child(
        Button::new("send-gift-confirm")
            .label(if send.sending() {
                tr(keys::Q_MONEY_SENDING).to_string()
            } else if recipient.is_self {
                tr_with(
                    keys::Q_MONEY_BUY_FOR_MYSELF,
                    &[("stars", &(stars(total)).to_string())],
                )
            } else {
                tr_with(
                    keys::Q_MONEY_SEND_FOR,
                    &[("stars", &(stars(total)).to_string())],
                )
            })
            .primary()
            .w_full()
            .h(px(42.))
            .disabled(send.sending() || too_poor)
            .on_click(cx.listener(move |this, _, _, cx| this.submit_send_gift(id, cx))),
    )
    .into_any_element()
}

fn premium_section(
    this: &QiroApp,
    session: &Session,
    roots: &[std::path::PathBuf],
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let send = &session.payments.gifts_manage.send;
    let can_pay = send
        .recipient()
        .is_some_and(|r| !r.is_self && !r.is_channel);
    let mut col = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(section_heading(tr(keys::PREMIUM_GIFT_TITLE), cx));
    if can_pay && let Some(max) = session.payments.gift_text_length_max {
        col = col.child(message_card(this, max, cx));
    }
    let stars_offered = can_pay && send.premium_options().iter().any(|o| o.star_count > 0);
    let by_stars = stars_offered && this.payments.gift_inputs.by_stars;
    if stars_offered {
        col = col.child(card(cx).p_1().child(switch_row(
            "premium-gift-by-stars",
            tr(keys::Q_MONEY_PAY_WITH_STARS_INSTEAD),
            None,
            by_stars,
            cx.listener(|this, &on: &bool, _, cx| {
                this.payments.gift_inputs.by_stars = on;
                cx.notify();
            }),
            cx,
        )));
    }
    let accent: Hsla = super::chat_theme::accent().into();
    let gold: Hsla = rgb(super::earn::STAR_GOLD).into();
    let mut grid = tile_grid().when(send.premium_options().is_empty(), |grid| {
        grid.children(waiting_tiles(3, TILE_H))
    });
    for (ix, option) in send.premium_options().iter().enumerate() {
        let paid_in_stars = by_stars && option.star_count > 0;
        let price = if paid_in_stars {
            price_pill(gold, stars_label(14., group_digits(option.star_count)))
        } else {
            price_pill(accent, option.price_label())
        };
        let price_text = if paid_in_stars {
            stars(option.star_count)
        } else {
            option.price_label()
        };
        // Telegram's picture of the gift, the length, the price pill.
        let tile = tile_card(cx)
            .id(("premium-gift-option", ix as u64))
            .child(this.gift_sticker(
                ("premium-gift-sticker", ix as u64),
                option.sticker.as_ref(),
                PREMIUM_STICKER,
                roots,
                cx,
            ))
            .child(div().text_sm().font_semibold().child(option.title()))
            .child(price)
            .when(option.discount_percentage > 0, |tile| {
                tile.child(tile_badge(
                    format!("-{}%", option.discount_percentage),
                    super::chat_theme::success().into(),
                ))
            });
        grid = grid.child(if can_pay {
            let option = option.clone();
            tile.cursor_pointer()
                .tab_index(0)
                .role(gpui_kit::Role::Button)
                .aria_label(tr_with(
                    keys::Q_MONEY_GIFT_PREMIUM_FOR,
                    &[
                        ("title", &(option.title()).to_string()),
                        ("price", &price_text),
                    ],
                ))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.buy_premium_gift(option.clone(), paid_in_stars, window, cx);
                }))
                .into_any_element()
        } else {
            tile.opacity(0.6).into_any_element()
        });
    }
    col.child(grid)
        .child(card_note(
            if can_pay {
                tr(keys::Q_MONEY_YOU_PAY_FOR_PREMIUM_IN)
            } else {
                tr(keys::Q_MONEY_PREMIUM_CAN_ONLY_BE_GIFTED)
            },
            cx,
        ))
        .into_any_element()
}

/// The gift message in its own card: the field, then how long it may be.
fn message_card(this: &QiroApp, max: usize, cx: &mut Context<QiroApp>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            card(cx).p_1().child(
                Textarea::new(&this.payments.gift_message_input)
                    .appearance(false)
                    .aria_label(tr(keys::Q_MONEY_GIFT_MESSAGE)),
            ),
        )
        .child(card_note(
            &tr_with(
                keys::Q_MONEY_OPTIONAL_UP_TO_CHARACTERS,
                &[("max", &max.to_string())],
            ),
            cx,
        ))
        .into_any_element()
}

crate::ui::shell::register_dialogs! {
    SendGift => DialogSpec::new(
        3950,
        |app| app.session().is_some_and(|s| s.payments.gifts_manage.send.is_open()),
        QiroApp::build_send_gift_dialog,
    )
    .close(|app, _, cx| app.close_send_gift_dialog(cx)),
}
