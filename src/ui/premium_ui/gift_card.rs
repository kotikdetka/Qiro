//! The card under a gift or giveaway service message.

use super::*;
use crate::ui::gift_backdrop::{GiftLook, eighth_turn};
use std::sync::Arc;

/// The width of a card with a collectible's backdrop.
const COLLECTIBLE_WIDTH: f32 = 250.;
pub(in crate::ui) const CARD_RADIUS: f32 = 20.;
/// The rim of the service colour around a collectible's backdrop.
const RIM: f32 = 3.;
/// The gift's sender, beside their comment (`chatUniqueMessageBubble`).
const COMMENT_AVATAR: f32 = 20.;
const COMMENT_RADIUS: f32 = 10.;
/// Where the ribbon crosses the card's edges, from its top right corner.
const RIBBON_FAR: f32 = 66.;
const RIBBON_NEAR: f32 = 35.;
/// Pairs of symbols: how far from the card's middle, y of the centre, side
/// and opacity.
const SYMBOLS: [(f32, f32, f32, f32); 5] = [
    (57., 20., 18., 0.2),
    (72., 79., 23., 0.3),
    (113., 119., 19., 0.2),
    (108., 160., 22., 0.25),
    (100., 212., 17., 0.12),
];

/// A card's sizes, by what it shows.
pub(in crate::ui) struct CardLook {
    pub(in crate::ui) width: f32,
    pub(in crate::ui) sticker: f32,
    /// Above the sticker; below zero where the picture has its own margin.
    pub(in crate::ui) top: f32,
    pub(in crate::ui) title: f32,
    pub(in crate::ui) title_gap: f32,
    pub(in crate::ui) subtitle_gap: f32,
    pub(in crate::ui) button_gap: f32,
    pub(in crate::ui) bottom: f32,
}

/// Telegram Desktop's `msgServiceStarGift*`, `chatUnique*` and
/// `msgServiceGiftBox*`.
pub(in crate::ui) fn card_look(kind: GiftCardKind) -> CardLook {
    let gift = CardLook {
        width: 224.,
        sticker: 100.,
        top: 24.,
        title: 14.,
        title_gap: 24.,
        subtitle_gap: 7.,
        button_gap: 10.,
        bottom: 20.,
    };
    match kind {
        GiftCardKind::Regular => gift,
        GiftCardKind::Collectible | GiftCardKind::Offer => CardLook {
            width: COLLECTIBLE_WIDTH,
            sticker: 96.,
            top: 30.,
            title: 15.,
            title_gap: 17.,
            subtitle_gap: 2.,
            button_gap: 12.,
            bottom: 16.,
        },
        // Their picture has less empty room above it.
        GiftCardKind::Giveaway | GiftCardKind::GiveawayWinners => CardLook {
            width: 236.,
            sticker: 140.,
            top: -2.,
            title_gap: 14.,
            ..gift
        },
        _ => CardLook {
            width: 236.,
            sticker: 140.,
            top: -19.,
            ..gift
        },
    }
}

/// The inner action's (sender, receiver) of a gift card message.
fn card_parties(action: &ServiceAction) -> (Option<MessageSender>, Option<MessageSender>) {
    let user = |user_id| (user_id != 0).then_some(MessageSender::User { user_id });
    match action {
        ServiceAction::GiftedPremium {
            gifter, receiver, ..
        }
        | ServiceAction::GiftedStars {
            gifter, receiver, ..
        } => (user(*gifter), user(*receiver)),
        ServiceAction::PremiumGiftCode {
            creator,
            from_giveaway: false,
            ..
        } => (*creator, None),
        ServiceAction::Gift {
            sender, receiver, ..
        }
        | ServiceAction::UpgradedGift {
            sender, receiver, ..
        } => (*sender, *receiver),
        _ => (None, None),
    }
}

/// "Gift from Ann" / "Gift for Ann" over a star gift; other cards, gifts
/// to oneself and gifts from nobody known keep the card's own title.
fn party_title(inner: &ServiceAction, session: Option<&Session>) -> Option<String> {
    if !matches!(
        inner,
        ServiceAction::Gift { .. } | ServiceAction::UpgradedGift { .. }
    ) {
        return None;
    }
    let session = session?;
    let is_me = |who: MessageSender| matches!(who, MessageSender::User { user_id } if Some(user_id) == session.my_user_id);
    let (sender, receiver) = card_parties(inner);
    let sender = sender?;
    let (key, who) = if !is_me(sender) {
        (keys::ACTION_GIFT_GOT_SUBTITLE, sender)
    } else {
        let receiver = receiver.filter(|who| !is_me(*who))?;
        (keys::ACTION_GIFT_SENT_SUBTITLE, receiver)
    };
    Some(tr_with(key, &[("user", &session.sender_label(who))]))
}

/// An offer's card says it all under the picture: who offers what, then how
/// it stands. With the same text for a screen reader.
fn offer_lines(
    inner: &ServiceAction,
    outgoing: bool,
    card: &GiftCard,
    now: i64,
) -> Option<(String, Div)> {
    let (ServiceAction::GiftOffer { state, .. }, Some(offer)) = (inner, card.offer.as_deref())
    else {
        return None;
    };
    let cost = crate::ui::gift_offers::offer_cost(offer.price);
    let name = offer.gift.full_name();
    let what = if outgoing {
        tr_with(
            keys::ACTION_GIFT_OFFER_YOU,
            &[("cost", &cost), ("name", &name)],
        )
    } else {
        tr_with(keys::ACTION_GIFT_OFFER_INCOMING, &[("amount", &cost)])
    };
    let (stands, time) = qiro::gift_market::offer_state_line(*state, offer.ends, now);
    let label = format!("{what} {stands}");
    let lines = div()
        .mt(px(17.))
        .flex()
        .flex_col()
        .gap(px(16.))
        .text_size(px(12.))
        .line_height(px(16.))
        .text_center()
        .child(crate::ui::gift_craft_ui::with_bold(what, &[&cost, &name]))
        .child(crate::ui::gift_craft_ui::with_bold(stands, &[&time]));
    Some((label, lines))
}

/// The sender's comment as their message: their avatar, then a bubble whose
/// tail points at it.
fn comment_bubble(
    text: &str,
    sender: Option<MessageSender>,
    session: Option<&Session>,
    fg: Hsla,
) -> Div {
    let avatar = session.zip(sender).map(|(session, sender)| {
        crate::ui::shared_media_profile::gift_sender_avatar_sized(session, sender, COMMENT_AVATAR)
    });
    div()
        .max_w_full()
        .flex()
        .items_end()
        .gap(px(5.))
        .children(avatar)
        .child(
            div()
                .relative()
                .min_w_0()
                .p(px(6.))
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| paint_comment(bounds, fg, window),
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .child(text.to_string()),
                ),
        )
}

/// The comment's bubble: see-through with a thin outline, its tail at the
/// bottom left.
fn paint_comment(bounds: Bounds<Pixels>, fg: Hsla, window: &mut Window) {
    let (left, top) = (bounds.left(), bounds.top());
    let (right, bottom) = (bounds.right(), bounds.bottom());
    let r = px(COMMENT_RADIUS).min(bounds.size.height / 2.);
    let trace = |mut path: PathBuilder| {
        let radii = point(r, r);
        path.move_to(point(left + r, top));
        path.line_to(point(right - r, top));
        path.arc_to(radii, px(0.), false, true, point(right, top + r));
        path.line_to(point(right, bottom - r));
        path.arc_to(radii, px(0.), false, true, point(right - r, bottom));
        path.line_to(point(left + px(9.), bottom));
        path.curve_to(
            point(left + px(5.), bottom - px(1.)),
            point(left + px(6.), bottom),
        );
        path.curve_to(point(left - px(4.), bottom), point(left + px(2.), bottom));
        path.curve_to(point(left, bottom - px(7.)), point(left, bottom - px(2.)));
        path.line_to(point(left, top + r));
        path.arc_to(radii, px(0.), false, true, point(left + r, top));
        path.close();
        path.build()
    };
    if let Ok(path) = trace(PathBuilder::fill()) {
        window.paint_path(path, fg.opacity(0.12));
    }
    if let Ok(path) = trace(PathBuilder::stroke(px(1.))) {
        window.paint_path(path, fg.opacity(0.3));
    }
}

/// The "gift" ribbon across the top right corner of a collectible's card.
fn ribbon(edge: u32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let (right, top) = (bounds.right(), bounds.top());
            let mut band = PathBuilder::fill();
            // Its ends lie half over the rim; between them it fills the
            // card's round corner.
            let (rim, lap) = (px(RIM), px(RIM / 2.));
            let corner = px(RIM + CARD_RADIUS);
            let radii = point(px(CARD_RADIUS), px(CARD_RADIUS));
            band.move_to(point(right - px(RIBBON_FAR), top + lap));
            band.line_to(point(right - px(RIBBON_NEAR), top + lap));
            band.line_to(point(right - corner, top + rim));
            band.arc_to(radii, px(0.), false, true, point(right - rim, top + corner));
            band.line_to(point(right - lap, top + px(RIBBON_NEAR)));
            band.line_to(point(right - lap, top + px(RIBBON_FAR)));
            band.close();
            if let Ok(band) = band.build() {
                window.paint_path(
                    band,
                    Hsla::from(rgb(edge)).blend(gpui_kit::black().opacity(0.5)),
                );
            }
            let mut font = window.text_style().font();
            font.weight = FontWeight::SEMIBOLD;
            let text = SharedString::from(tr(keys::GIFT_COLLECTIBLE_TAG));
            let run = TextRun {
                len: text.len(),
                font,
                color: gpui_kit::white(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let line = window
                .text_system()
                .shape_line(text, px(11.5), &[run], None);
            // Laid out flat about the band's middle, then turned 45° there.
            let height = px(16.);
            let middle = px((RIBBON_FAR + RIBBON_NEAR) / 4.);
            let centre = point(right - middle, top + middle);
            let origin = centre - point(line.width / 2., height / 2.);
            let turn = eighth_turn(centre, window);
            let painted = window.with_sprite_transformation(turn, |window| {
                line.paint(origin, height, TextAlign::Left, None, window, cx)
            });
            if let Err(error) = painted {
                log::debug!("gift ribbon text: {error}");
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

/// The gift's symbol repeated around its sticker.
fn symbol_pattern(symbol: Arc<RenderImage>) -> Div {
    let glyphs = SYMBOLS.into_iter().flat_map(|(dx, y, side, opacity)| {
        [-dx, dx].map(|dx| {
            img(ImageSource::Render(symbol.clone()))
                .absolute()
                .left(px(COLLECTIBLE_WIDTH / 2. + dx - side / 2.))
                .top(px(y - side / 2.))
                .size(px(side))
                .opacity(opacity)
                .object_fit(ObjectFit::Contain)
        })
    });
    div().absolute().inset_0().children(glyphs)
}

impl QiroApp {
    /// The still symbol of a collectible's card, in the backdrop's symbol
    /// colour.
    pub(in crate::ui) fn gift_symbol(
        &self,
        content: &qiro::telegram::envelope::MessageContent,
        cx: &mut Context<Self>,
    ) -> Option<Arc<RenderImage>> {
        let (_, card) = gift_card_of(content)?;
        let (sticker, color) = card.symbol.as_ref()?;
        self.gift_symbol_still(sticker, *color, cx)
    }
}

/// The card of a gift/giveaway service message, if it has one.
pub(in crate::ui) fn gift_card_of(
    content: &qiro::telegram::envelope::MessageContent,
) -> Option<(&ServiceAction, &GiftCard)> {
    match content {
        qiro::telegram::envelope::MessageContent::Action(action) => match action.as_ref() {
            ServiceAction::WithCard { action, card } => Some((action.as_ref(), card.as_ref())),
            _ => None,
        },
        _ => None,
    }
}

/// The bubble card under a gift/giveaway pill (tdesktop service box).
pub(in crate::ui) fn gift_card_element(
    row_id: u64,
    inner: &ServiceAction,
    outgoing: bool,
    date: i32,
    card: &GiftCard,
    playing: Option<crate::ui::sticker_player::StickerView>,
    symbol: Option<Arc<RenderImage>>,
    session: Option<&Session>,
    files: &qiro::state::FileMap,
    roots: &[PathBuf],
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let on_backdrop = card.backdrop.is_some();
    let fg = if on_backdrop {
        gpui_kit::white()
    } else {
        cx.theme().foreground
    };
    let sub_fg = if on_backdrop {
        gpui_kit::white().opacity(0.6)
    } else {
        muted
    };
    let fallback = match card.kind {
        GiftCardKind::Premium | GiftCardKind::GiftCode => "\u{2B50}",
        GiftCardKind::Stars => "\u{2B50}",
        GiftCardKind::Giveaway | GiftCardKind::GiveawayWinners => "\u{1F389}",
        _ => "\u{1F381}",
    };
    let me = session.and_then(|s| s.my_user_id);
    let (sender, receiver) = card_parties(inner);
    let to_me = matches!(receiver, Some(MessageSender::User { user_id }) if Some(user_id) == me);
    // "Gift from Ann" takes the title; a collectible's name moves under it.
    let (title, subtitle) = match party_title(inner, session) {
        Some(title) if card.kind == GiftCardKind::Collectible => (title, card.title.clone()),
        Some(title) => (title, card.subtitle.clone()),
        None => (card.title.clone(), card.subtitle.clone()),
    };
    let from_giveaway = matches!(
        card.kind,
        GiftCardKind::Giveaway | GiftCardKind::GiveawayWinners
    );
    let base = match card.backdrop {
        Some((center, edge)) => {
            let look = GiftLook {
                center,
                edge,
                ink: edge,
                symbol: None,
            };
            div().child(look.layer(Place::Card, Corners::all(px(CARD_RADIUS))))
        }
        None => div().bg(cx.theme().secondary.opacity(0.85)),
    };
    let facts = match card.kind {
        // Their details are in the gift's own box.
        GiftCardKind::Regular | GiftCardKind::Collectible => &[],
        _ => card.facts.as_slice(),
    };
    let offer = offer_lines(inner, outgoing, card, qiro::local_time::now_unix());
    let label = match &offer {
        Some((label, _)) => label.clone(),
        None => format!("{title}, {subtitle}"),
    };
    let plain = offer.is_none();
    let look = card_look(card.kind);
    let card_box = base
        .relative()
        .w(px(look.width))
        .rounded(px(CARD_RADIUS))
        .px_4()
        .pb(px(look.bottom))
        .flex()
        .flex_col()
        .items_center()
        .text_color(fg)
        .children(symbol.map(symbol_pattern))
        .child(
            div().flex_none().mt(px(look.top)).child(match playing {
                Some(view) => crate::ui::anim_layer::frames(view)
                    .flex_none()
                    .size(px(look.sticker))
                    .into_any_element(),
                None => sticker_tile(
                    ("gift-card-sticker", row_id),
                    card.sticker.as_ref(),
                    files,
                    roots,
                    look.sticker,
                    fallback,
                ),
            }),
        )
        .children(offer.map(|(_, lines)| lines))
        .when(plain, |t| {
            t.child(
                div()
                    .mt(px(look.title_gap))
                    .text_size(px(look.title))
                    .line_height(px(18.))
                    .font_semibold()
                    .text_center()
                    .child(title),
            )
        })
        .when(plain, |t| {
            t.child(
                div()
                    .mt(px(look.subtitle_gap))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_center()
                    .text_color(sub_fg)
                    .child(subtitle),
            )
        })
        .when(!card.text.is_empty(), |t| {
            // A giveaway's text describes its prize: nobody said it.
            if from_giveaway {
                t.child(
                    div()
                        .mt_1p5()
                        .text_size(px(crate::ui::chat_palette::SERVICE_TEXT))
                        .text_center()
                        .child(card.text.clone()),
                )
            } else {
                t.child(comment_bubble(&card.text, sender, session, fg).mt(px(13.)))
            }
        })
        .children(facts.iter().map(|(label, value)| {
            div()
                .mt_1p5()
                .w_full()
                .flex()
                .justify_between()
                .text_xs()
                .child(div().text_color(sub_fg).child(label.clone()))
                .child(div().font_medium().child(value.clone()))
        }))
        .when_some(card.gift.clone(), |t, mut gift| {
            // The message knows when; its gift does not.
            gift.date = date;
            let unpack =
                !gift.gift.upgraded && !gift.was_refunded && gift.upgrade_cost(true) == Some(0);
            let label = if to_me && unpack {
                tr(keys::GIFT_VIEW_UNPACK)
            } else {
                tr(keys::SCHEDULED_VIDEO_VIEW)
            };
            t.child(
                Button::new(("gift-card-view", row_id))
                    .ghost()
                    .rounded_full()
                    .mt(px(look.button_gap))
                    .h(px(30.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_semibold()
                            .text_color(fg)
                            .child(label),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_message_gift(gift.clone(), cx);
                    })),
            )
        });
    div()
        .id(("gift-card", row_id))
        .role(gpui_kit::Role::Group)
        .aria_label(label)
        .relative()
        .when(on_backdrop, |t| {
            t.p(px(RIM))
                .rounded(px(CARD_RADIUS + RIM))
                .bg(cx.theme().secondary.opacity(0.85))
        })
        .child(card_box)
        .children(
            card.backdrop
                .filter(|_| card.kind == GiftCardKind::Collectible)
                .map(|(_, edge)| ribbon(edge)),
        )
        .into_any_element()
}

crate::ui::shell::register_dialogs! {
    /// Stars balance and transaction history.
    Stars => DialogSpec::new(
        3800,
        |app| app.session().is_some_and(|s| s.payments.hub.stars.is_open()),
        QiroApp::build_stars_dialog,
    )
    .close(|app, _, cx| app.close_stars(cx)),

    /// Received gifts of a user or channel.
    ReceivedGifts => DialogSpec::new(
        3900,
        |app| app.session().is_some_and(|s| s.payments.hub.received.is_open()),
        QiroApp::build_gifts_dialog,
    )
    .close(|app, _, cx| app.close_gifts(cx)),

    /// Read-only Premium features explainer. It shows over the send-gift
    /// box, whose text links here.
    PremiumFeatures => DialogSpec::new(
        3945,
        // The emoji set opened from a status page shows over it.
        |app| {
            app.session().is_some_and(|s| {
                let hub = &s.payments.hub;
                hub.premium_open() && !(hub.premium_status().is_some() && app.sticker_set_open())
            })
        },
        QiroApp::build_premium_dialog,
    )
    .close(|app, _, cx| app.close_premium(cx)),
}
