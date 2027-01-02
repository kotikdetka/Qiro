//! The first page of "Send a gift" (tdesktop `GiftBox` in
//! `boxes/star_gift_box.cpp`): who gets it, the Premium lengths, then the
//! gifts under their tabs. The viewer's own collectibles are given away
//! right here.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::earn::{STAR_GOLD, star_text, stars_label};
use super::gift_manage_ui::stars;
use super::gift_market_ui::{GRID_TILE, collectible_tile};
use super::gift_send_ui::{TILE_RADIUS, tile_grid, waiting_tiles};
use super::shell::DialogKind;
use super::status_note::StatusNote;
use crate::ui::gift_market_state::OpeningFrom;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::gift_manage::{
    AvailableGift, GiftRecipient, GiftTab, PremiumGiftOption, SendGate, SendPick, TransferGate,
};
use qiro::gift_market::{auction_tile, resale_tile_price};
use qiro::lang::format::Piece;
use qiro::lang::{keys, tr, tr_pieces, tr_with, trn_decimal};
use qiro::local_time::now_unix;
use qiro::premium_hub::{ReceivedGift, group_digits};
use qiro::state::Session;
use std::path::PathBuf;

/// tdesktop `giftBoxGiftHeight`, `giftBoxStickerSize`,
/// `giftBoxPremiumTextTop` and the places around them
/// (`ui/effects/credits.style`).
const TILE_H: f32 = 164.;
const TILE_STICKER: f32 = 80.;
const TILE_STICKER_TOP: f32 = 24.;
const PRICE_BOTTOM: f32 = 12.;
const PREMIUM_PRICE_BOTTOM: f32 = 22.;
const PREMIUM_TEXT_TOP: f32 = 78.;
/// `giftBoxUserpicSize` with its skips.
const PHOTO: f32 = 66.;

/// What stands in a text for one of its tags.
pub(super) enum Fill {
    Plain(String),
    Bold(String),
    /// A link; the whole text has one at most.
    Link(&'static str),
}

/// A centred or plain paragraph whose tags are names and a link. `**` marks
/// of the template are dropped: what stood between them is a bold tag.
pub(super) fn linked_text(
    id: &'static str,
    pieces: Vec<Piece<'static>>,
    fills: &[(&str, Fill)],
    on_link: impl Fn(&mut QiroApp, &mut Window, &mut Context<QiroApp>) + 'static,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let mut text = String::new();
    let mut marks = Vec::new();
    let mut link = None;
    for piece in pieces {
        let tag = match piece {
            Piece::Text(part) => {
                text.push_str(&part.replace("**", ""));
                continue;
            }
            Piece::Tag(tag) => tag,
        };
        let start = text.len();
        match fills.iter().find(|(name, _)| *name == tag) {
            Some((_, Fill::Plain(part))) => text.push_str(part),
            Some((_, Fill::Bold(part))) => {
                text.push_str(part);
                marks.push((
                    start..text.len(),
                    HighlightStyle {
                        font_weight: Some(FontWeight::SEMIBOLD),
                        ..Default::default()
                    },
                ));
            }
            Some((_, Fill::Link(part))) => {
                text.push_str(part);
                link = Some(start..text.len());
                marks.push((
                    start..text.len(),
                    HighlightStyle {
                        color: Some(cx.theme().primary),
                        ..Default::default()
                    },
                ));
            }
            None => {}
        }
    }
    let app = cx.entity().downgrade();
    InteractiveText::new(id, StyledText::new(text).with_highlights(marks))
        .on_click(link.into_iter().collect(), move |_, window, cx| {
            let _ = app.update(cx, |this, cx| on_link(this, window, cx));
        })
        .into_any_element()
}

/// A section's centred title and the text under it.
fn section_head(title: impl Into<SharedString>, about: AnyElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .px(px(6.))
        .text_center()
        .child(
            div()
                .text_size(px(17.))
                .line_height(px(22.))
                .font_semibold()
                .child(title.into()),
        )
        .child(div().text_size(px(13.)).line_height(px(18.)).child(about))
}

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
        .hover(move |s| s.bg(hover))
}

/// The price pill (tdesktop `giftBoxButtonPadding`, radius half its
/// height), `bottom` above the tile's edge: `tint` at 12% behind text in
/// `tint`.
fn price_pill(tint: Hsla, bottom: f32, content: impl IntoElement) -> Div {
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom(px(bottom))
        .flex()
        .justify_center()
        .child(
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
                .child(content),
        )
}

/// The corner badge (tdesktop `giftBoxGiftBadgeFont`).
fn tile_badge(text: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .absolute()
        .top(px(6.))
        .right(px(6.))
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

fn gold() -> Hsla {
    rgb(STAR_GOLD).into()
}

/// The badge of a gift sold here: its state first, then how rare it is.
fn gift_badge(gift: &AvailableGift, premium: bool, cx: &App) -> Option<Div> {
    if !gift.is_limited() {
        return gift
            .is_premium
            .then(|| tile_badge(tr(keys::GIFT_STARS_PREMIUM), gold()));
    }
    let accent = cx.theme().primary;
    Some(if gift.sold_out() {
        tile_badge(tr(keys::GIFT_STARS_SOLD_OUT), cx.theme().danger)
    } else if gift.is_premium && !premium {
        tile_badge(tr(keys::GIFT_STARS_PREMIUM), gold())
    } else {
        let tint = if gift.is_premium { gold() } else { accent };
        match gift.user_remaining {
            Some(left) if left > 0 => tile_badge(
                trn_decimal(keys::GIFT_STARS_YOUR_LEFT, i64::from(left)),
                tint,
            ),
            Some(_) => tile_badge(tr(keys::GIFT_STARS_YOUR_FINISHED), tint),
            None => tile_badge(tr(keys::GIFT_STARS_LIMITED), tint),
        }
    })
}

impl QiroApp {
    /// Nothing is picked yet: the lists.
    pub(super) fn gift_send_list(&mut self, dialog: Dialog, cx: &mut Context<Self>) -> Dialog {
        let roots = self.media_display_roots();
        let error = self.send_gift_error(cx);
        let Some(session) = self.session() else {
            return dialog;
        };
        let Some(to) = session.payments.gifts_manage.send.recipient() else {
            return dialog;
        };
        let app = cx.entity();
        let body = div()
            .debug_selector(|| "send-gift-list".to_string())
            .flex()
            .flex_col()
            .child(self.gift_recipient_head(session, to, cx))
            .children(error.map(|error| error.pb_3()))
            .children(self.premium_gifts(session, to, &roots, cx))
            .child(self.star_gifts(session, to, &roots, cx));
        dialog
            .close_button(false)
            .content(super::shell::one_shot_dialog_content(
                body.into_any_element(),
            ))
            .footer(
                Button::new("send-gift-back")
                    .label(tr(keys::CREATE_GROUP_BACK))
                    .on_click(move |_, window, cx| {
                        app.update(cx, |this, cx| {
                            this.close_send_gift_dialog(cx);
                            this.close_kit_dialog_if_done(DialogKind::SendGift, window, cx);
                        });
                    }),
            )
    }

    /// The recipient's photo among golden stars.
    fn gift_recipient_head(
        &self,
        session: &Session,
        to: &GiftRecipient,
        _cx: &mut Context<Self>,
    ) -> Div {
        div()
            .relative()
            .h(px(118.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(super::gift_box_plain::golden_stars())
            .child(
                div()
                    .relative()
                    .child(super::shared_media_profile::gift_sender_avatar_sized(
                        session, to.sender, PHOTO,
                    )),
            )
    }

    fn premium_gifts(
        &self,
        session: &Session,
        to: &GiftRecipient,
        roots: &[PathBuf],
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let send = &session.payments.gifts_manage.send;
        if to.is_self
            || to.is_channel
            || !(send.premium_loading() || !send.premium_options().is_empty())
        {
            return None;
        }
        let about = linked_text(
            "gift-premium-about",
            tr_pieces(keys::GIFT_PREMIUM_ABOUT),
            &[
                ("name", Fill::Bold(session.sender_short_name(to.sender))),
                ("features", Fill::Link(tr(keys::GIFT_PREMIUM_FEATURES))),
            ],
            |this, _, cx| this.open_premium(cx),
            cx,
        );
        let options = send.premium_options();
        let tiles: Vec<_> = options
            .iter()
            .enumerate()
            .map(|(ix, option)| self.premium_tile(ix, option, roots, cx))
            .collect();
        Some(
            section_head(tr(keys::PREMIUM_GIFT_TITLE), about).child(
                tile_grid()
                    .mx(px(-6.))
                    .pt(px(8.))
                    .pb(px(24.))
                    .text_left()
                    .when(options.is_empty(), |grid| {
                        grid.children(waiting_tiles(3, TILE_H))
                    })
                    .children(tiles),
            ),
        )
    }

    fn premium_tile(
        &self,
        ix: usize,
        option: &PremiumGiftOption,
        roots: &[PathBuf],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let months = option.month_count;
        let price = option.price_label();
        let by_stars = option.star_count > 0;
        let muted = cx.theme().muted_foreground;
        let accent = cx.theme().primary;
        tile_card(cx)
            .id(("premium-gift-option", ix as u64))
            .role(gpui_kit::Role::Button)
            .aria_label(tr_with(
                keys::Q_MONEY_GIFT_PREMIUM_FOR,
                &[("title", &option.title()), ("price", &price)],
            ))
            .cursor_pointer()
            .tab_index(0)
            .child(
                div()
                    .mt(px(if by_stars { -4. } else { 0. }))
                    .child(self.gift_sticker(
                        ("premium-gift-sticker", ix as u64),
                        option.sticker.as_ref(),
                        TILE_STICKER,
                        roots,
                        cx,
                    )),
            )
            .child(
                div()
                    .absolute()
                    .top(px(PREMIUM_TEXT_TOP))
                    .left_0()
                    .right_0()
                    .text_center()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .child(div().font_semibold().child(option.title()))
                    .child(tr(keys::GIFT_PREMIUM_LABEL)),
            )
            .child(price_pill(
                accent,
                if by_stars {
                    PREMIUM_PRICE_BOTTOM
                } else {
                    PRICE_BOTTOM
                },
                price,
            ))
            .when(by_stars, |tile| {
                tile.child(
                    div()
                        .absolute()
                        .bottom(px(5.))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .text_size(px(10.))
                        .line_height(px(14.))
                        .text_color(muted)
                        .child(star_text(tr_with(
                            keys::GIFT_PREMIUM_BY_STARS,
                            &[(
                                "amount",
                                &format!("\u{2605}{}", group_digits(option.star_count)),
                            )],
                        ))),
                )
            })
            .when(option.discount_percentage > 0, |tile| {
                tile.child(tile_badge(
                    format!("\u{2212}{}%", option.discount_percentage),
                    accent,
                ))
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                this.pick_send_gift(Some(SendPick::Premium(months)), window, cx);
            }))
            .into_any_element()
    }

    fn star_gifts(
        &self,
        session: &Session,
        to: &GiftRecipient,
        roots: &[PathBuf],
        cx: &mut Context<Self>,
    ) -> Div {
        let send = &session.payments.gifts_manage.send;
        let tab = send.tab();
        let name = session.sender_short_name(to.sender);
        let to_stars = |this: &mut QiroApp, _: &mut Window, cx: &mut Context<QiroApp>| {
            this.open_stars(cx);
        };
        let (title, about) = if to.is_self {
            (
                keys::GIFT_SELF_TITLE,
                linked_text(
                    "gift-self-about",
                    tr_pieces(keys::GIFT_SELF_ABOUT),
                    &[],
                    to_stars,
                    cx,
                ),
            )
        } else if to.is_channel {
            (
                keys::GIFT_CHANNEL_TITLE,
                linked_text(
                    "gift-channel-about",
                    tr_pieces(keys::GIFT_CHANNEL_ABOUT),
                    &[("name", Fill::Bold(name))],
                    to_stars,
                    cx,
                ),
            )
        } else {
            let about = if tab == GiftTab::Collectibles {
                keys::GIFT_STARS_ABOUT_COLLECTIBLES
            } else {
                keys::GIFT_STARS_ABOUT
            };
            (
                keys::GIFT_SEND_TITLE,
                linked_text(
                    "gift-stars-about",
                    tr_pieces(about),
                    &[
                        ("name", Fill::Bold(name)),
                        ("link", Fill::Link(tr(keys::GIFT_STARS_LINK))),
                    ],
                    to_stars,
                    cx,
                ),
            )
        };
        let waiting = send.gifts_loading() && send.gifts().is_empty();
        let tiles: Vec<AnyElement> = if tab == GiftTab::My {
            let mine = send.mine().iter().enumerate();
            mine.filter_map(|(ix, gift)| self.my_gift_tile(ix, gift, to, roots, cx))
                .collect()
        } else {
            let tiles = send.tiles(tab).into_iter().enumerate();
            tiles
                .map(|(ix, (gift, resale))| self.gift_tile(session, ix, gift, resale, roots, cx))
                .collect()
        };
        section_head(tr(title), about)
            .children(gift_tabs(send.tabs(), tab, cx))
            .when(send.gifts_answered_empty(), |col| {
                col.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(tr(keys::Q_MONEY_NO_GIFTS_ARE_AVAILABLE)),
                )
            })
            .child(
                tile_grid()
                    .mx(px(-6.))
                    .pt(px(8.))
                    .text_left()
                    .when(waiting, |grid| grid.children(waiting_tiles(12, TILE_H)))
                    .children(tiles),
            )
    }

    /// A gift sold by Telegram, or (`resale`) its collectibles sold by
    /// their owners.
    fn gift_tile(
        &self,
        session: &Session,
        ix: usize,
        gift: &AvailableGift,
        resale: bool,
        roots: &[PathBuf],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let now = now_unix();
        let premium = session.payments.premium_option == Some(true);
        let gate = session
            .payments
            .gifts_manage
            .send
            .recipient()
            .map_or(SendGate::SoldOut, |to| gift.gate(to, premium, now));
        // Auction bids go to people only (`placeGiftAuctionBid.user_id`).
        let to_channel = session
            .payments
            .gifts_manage
            .send
            .recipient()
            .is_some_and(|to| to.is_channel);
        let auction = gift.auction.as_ref().filter(|_| !resale && !to_channel);
        let (price, badge, label) = if resale {
            let price = resale_tile_price(gift.min_resale_star_count, gift.resale_count);
            (
                price_pill(gold(), PRICE_BOTTOM, stars_label(14., price.clone())),
                Some(tile_badge(
                    tr(keys::GIFT_STARS_RESALE),
                    super::chat_theme::success().into(),
                )),
                tr_with(
                    keys::Q_MONEY_GIFT_ON_RESALE_FROM_STARS,
                    &[("price", &price)],
                ),
            )
        } else if let Some(info) = auction {
            let (badge, line) = auction_tile(info.start_date, gift.sold_out(), now);
            (
                price_pill(cx.theme().warning, PRICE_BOTTOM, line),
                Some(tile_badge(badge, cx.theme().warning)),
                tr_with(
                    keys::Q_MONEY_GIFT_AUCTION,
                    &[("badge", badge), ("line", line)],
                ),
            )
        } else {
            let reason = match gate {
                SendGate::Auction => Some(tr(keys::Q_MONEY_NOT_FOR_CHANNELS)),
                gate => gate.reason(),
            };
            (
                price_pill(
                    gold(),
                    PRICE_BOTTOM,
                    stars_label(14., group_digits(gift.star_count)),
                ),
                gift_badge(gift, premium, cx),
                tr_with(
                    keys::Q_MONEY_GIFT_FOR,
                    &[
                        ("star_count", &stars(gift.star_count)),
                        (
                            "unwrap_or_default",
                            &reason.map(|r| format!(", {r}")).unwrap_or_default(),
                        ),
                    ],
                ),
            )
        };
        let id = gift.id;
        let title = gift.title.clone();
        let auction = auction.map(|info| info.id.clone());
        tile_card(cx)
            .id(("send-gift-tile", ix as u64))
            .role(gpui_kit::Role::Button)
            .aria_label(label)
            .cursor_pointer()
            .tab_index(0)
            .pt(px(TILE_STICKER_TOP))
            .child(self.gift_sticker(
                ("send-gift-sticker", ix as u64),
                gift.sticker.as_ref(),
                TILE_STICKER,
                roots,
                cx,
            ))
            .child(price)
            .children(badge)
            .on_click(cx.listener(move |this, _, window, cx| {
                if resale {
                    this.open_gift_resale(id, &title, cx);
                } else if let Some(auction) = auction.as_deref() {
                    this.open_gift_auction(id, auction, OpeningFrom::SendBox, cx);
                } else {
                    match gate {
                        SendGate::Ready => {
                            this.pick_send_gift(Some(SendPick::Gift(id)), window, cx);
                        }
                        SendGate::Later(_) => this.check_send_gift(id, window, cx),
                        SendGate::PremiumOnly => this.open_premium(cx),
                        gate => {
                            let reason = gate
                                .reason()
                                .unwrap_or_else(|| tr(keys::Q_MONEY_NOT_FOR_CHANNELS));
                            this.set_note(StatusNote::silent(reason));
                            cx.notify();
                        }
                    }
                }
            }))
            .into_any_element()
    }

    /// One of the viewer's collectibles, to give away.
    fn my_gift_tile(
        &self,
        ix: usize,
        gift: &ReceivedGift,
        to: &GiftRecipient,
        roots: &[PathBuf],
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let unique = gift.gift.collectible.as_ref()?;
        let name = unique.full_name();
        let gate = gift.transfer_gate(true, now_unix());
        let (id, recipient, gift_name) = (gift.id.clone(), to.name.clone(), name.clone());
        Some(
            collectible_tile(
                self,
                ("send-gift-mine-sticker", ix as u64),
                unique,
                roots,
                GRID_TILE,
                cx,
            )
            .w_full()
            .h(px(TILE_H))
            .pt(px(32.))
            .id(("send-gift-mine", ix as u64))
            .role(gpui_kit::Role::Button)
            .aria_label(name)
            .cursor_pointer()
            .tab_index(0)
            .child(
                div()
                    .absolute()
                    .bottom(px(PRICE_BOTTOM))
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .h(px(26.))
                            .px(px(10.))
                            .rounded_full()
                            .bg(gpui_kit::white().opacity(0.2))
                            .text_color(gpui_kit::white())
                            .text_size(px(13.))
                            .font_semibold()
                            .flex()
                            .items_center()
                            .child(tr(keys::GIFT_TRANSFER_BUTTON)),
                    ),
            )
            .on_click(cx.listener(move |this, _, window, cx| match gate {
                TransferGate::Ready { star_count } => {
                    this.confirm_give(&id, &gift_name, &recipient, star_count, window, cx);
                }
                _ => {
                    this.set_note(StatusNote::silent(tr(
                        keys::Q_MONEY_GIFT_SEND_NOT_AVAILABLE,
                    )));
                    cx.notify();
                }
            }))
            .into_any_element(),
        )
    }

    /// "Transfer ownership?": the only way an own collectible leaves.
    fn confirm_give(
        &mut self,
        id: &str,
        name: &str,
        recipient: &str,
        star_count: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let price = stars(star_count);
        let (question, button) = if star_count > 0 {
            (
                tr_with(
                    keys::GIFT_TRANSFER_SURE_FOR,
                    &[("name", name), ("recipient", recipient), ("price", &price)],
                ),
                tr_with(keys::GIFT_TRANSFER_BUTTON_FOR, &[("price", &price)]),
            )
        } else {
            (
                tr_with(
                    keys::GIFT_TRANSFER_SURE,
                    &[("name", name), ("recipient", recipient)],
                ),
                tr(keys::GIFT_TRANSFER_BUTTON).to_string(),
            )
        };
        let title = tr_with(keys::GIFT_TRANSFER_TITLE, &[("name", name)]);
        let app = self.scoped_app(cx);
        let id = id.to_string();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (app, id) = (app.clone(), id.clone());
            alert
                .title(title.clone())
                .description(question.clone())
                .ok_text(button.clone())
                .show_cancel(true)
                .on_ok(move |_, _, cx| {
                    let _ = app.update(cx, |this, cx| {
                        let sent = this
                            .live
                            .as_mut()
                            .map(|live| live.driver.give_my_collectible(&id));
                        if let Some(Err(_)) = sent {
                            this.set_note(StatusNote::error(tr(
                                keys::Q_MONEY_COULD_NOT_SEND_THE_GIFT,
                            )));
                        }
                        cx.notify();
                    });
                    true
                })
        });
    }

    fn set_gift_tab(&mut self, tab: GiftTab, cx: &mut Context<Self>) {
        let session = match self.live.as_mut() {
            Some(live) => Some(&mut live.driver.session),
            None => self.demo_session.as_deref_mut(),
        };
        if let Some(session) = session {
            session.payments.gifts_manage.send.set_tab(tab);
        }
        cx.notify();
    }
}

/// The centred tabs over the gifts (tdesktop `MakeGiftsPriceTabs`).
fn gift_tabs(tabs: Vec<GiftTab>, shown: GiftTab, cx: &mut Context<QiroApp>) -> Option<Div> {
    if tabs.is_empty() {
        return None;
    }
    let (ink, muted) = (cx.theme().foreground, cx.theme().muted_foreground);
    let (active, hover) = (
        cx.theme().secondary,
        Hsla::from(super::chat_theme::bg_subtle()),
    );
    Some(
        div()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(px(2.))
            .pt(px(4.))
            .children(tabs.into_iter().map(|tab| {
                let (id, label) = match tab {
                    GiftTab::All => ("send-gift-tab-all", keys::GIFT_STARS_TABS_ALL),
                    GiftTab::My => ("send-gift-tab-my", keys::GIFT_STARS_TABS_MY),
                    GiftTab::Collectibles => (
                        "send-gift-tab-collectibles",
                        keys::GIFT_STARS_TABS_COLLECTIBLES,
                    ),
                };
                let on = tab == shown;
                div()
                    .id(id)
                    .debug_selector(move || id.to_string())
                    .role(gpui_kit::Role::Tab)
                    .aria_selected(on)
                    .h(px(24.))
                    .px(px(10.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .text_size(px(13.))
                    .font_semibold()
                    .text_color(if on { ink } else { muted })
                    .when(on, |tab| tab.bg(active))
                    .when(!on, |tab| tab.hover(move |s| s.bg(hover)))
                    .cursor_pointer()
                    .tab_index(0)
                    .child(tr(label))
                    .on_click(cx.listener(move |this, _, _, cx| this.set_gift_tab(tab, cx)))
            })),
    )
}
