//! Bubble cards for gift and giveaway service messages (tdesktop
//! `HistoryView::MediaGift` / `ServiceBox`): the sticker, a title, the
//! sender's message and a few facts. The one-line wording stays in
//! `crate::service_text`; this holds only the card's own data.

use super::*;
use crate::lang::{keys, tr, tr_with, trn, trn_decimal};
use crate::marketplace::GiftPrice;
use crate::premium_hub::upgraded::{Collectible, parse_collectible};
use crate::premium_hub::{group_digits, parse_gift_sticker};
use serde_json::Value;

/// What a gift card depicts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GiftCardKind {
    Regular,
    Collectible,
    /// An offer to buy a collectible.
    Offer,
    Premium,
    Stars,
    GiftCode,
    Giveaway,
    GiveawayWinners,
}

/// `messageUpgradedGiftPurchaseOffer`, beyond the action's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiftOffer {
    pub gift: Collectible,
    pub price: GiftPrice,
    /// When it can no longer be accepted.
    pub ends: i64,
}

/// Card data parsed next to the [`ServiceAction`] it decorates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiftCard {
    pub kind: GiftCardKind,
    pub title: String,
    pub subtitle: String,
    /// The sender's message, if any.
    pub text: String,
    pub sticker: Option<StickerContent>,
    /// Collectible backdrop as 0xRRGGBB (center, edge).
    pub backdrop: Option<(u32, u32)>,
    /// A collectible's symbol and the 0xRRGGBB it is drawn in, repeated
    /// over the backdrop.
    pub symbol: Option<(StickerContent, u32)>,
    /// Label/value rows (Model, Backdrop, Symbol, Winners…).
    pub facts: Vec<(String, String)>,
    /// `received_gift_id` of a received gift (empty otherwise).
    pub received_gift_id: String,
    /// `messageGift.can_be_deleted`: the receiver may `deleteGift` it.
    pub can_be_deleted: bool,
    /// What the "Learn more" box of a giveaway card needs.
    pub giveaway: Option<GiveawaySummary>,
    /// The code of a Premium gift code card; the card opens its box.
    pub gift_code: SecretCode,
    pub offer: Option<Box<GiftOffer>>,
    /// The gift itself, for its box (View).
    pub gift: Option<Box<crate::premium_hub::ReceivedGift>>,
}

fn str_of(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn int_of(value: &Value, key: &str) -> i64 {
    value
        .get(key)
        .and_then(|v| v.as_i64().or_else(|| v.as_str()?.parse().ok()))
        .unwrap_or(0)
}

fn text_field(value: &Value) -> String {
    value
        .get("text")
        .and_then(|t| t.get("text"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn stars(count: i64) -> String {
    trn_decimal(keys::ACTION_GIFT_FOR_STARS, count)
}

fn duration(months: i64, days: i64) -> String {
    if months > 0 {
        if months % 12 == 0 {
            trn(keys::YEARS, months / 12)
        } else {
            trn(keys::MONTHS, months)
        }
    } else {
        trn(keys::DAYS, days)
    }
}

fn sticker_of(value: Option<&Value>, files: &mut Vec<ParsedFile>) -> Option<StickerContent> {
    let (sticker, found) = parse_gift_sticker(value);
    files.extend(found);
    sticker
}

impl ServiceAction {
    /// The offer to buy a collectible this message makes, while nobody
    /// accepted or rejected it. It may have run out since.
    pub fn waiting_offer(&self) -> Option<&GiftOffer> {
        match self {
            ServiceAction::WithCard { action, card } => match action.as_ref() {
                ServiceAction::GiftOffer {
                    state: GiftOfferState::Pending | GiftOfferState::Unknown,
                    ..
                } => card.offer.as_deref(),
                _ => None,
            },
            _ => None,
        }
    }
}

impl GiftCard {
    /// The model, the backdrop and the pattern of an `upgradedGift`.
    fn dress_as_collectible(&mut self, gift: &Value, files: &mut Vec<ParsedFile>) {
        self.sticker = sticker_of(gift.get("model").and_then(|m| m.get("sticker")), files);
        let colors = gift.get("backdrop").and_then(|b| b.get("colors"));
        let color = |c: &Value, key| (int_of(c, key) as u32) & 0x00FF_FFFF;
        self.backdrop = colors.map(|c| (color(c, "center_color"), color(c, "edge_color")));
        self.symbol = sticker_of(gift.get("symbol").and_then(|s| s.get("sticker")), files)
            .zip(colors.map(|c| color(c, "symbol_color")));
    }
}

/// Build the card for a gift/giveaway constructor; `None` for every other
/// service constructor (they stay centered pills).
pub(crate) fn build_gift_card(
    kind: &str,
    value: &Value,
    files: &mut Vec<ParsedFile>,
) -> Option<GiftCard> {
    let mut card = GiftCard {
        kind: GiftCardKind::Regular,
        title: String::new(),
        subtitle: String::new(),
        text: String::new(),
        sticker: None,
        backdrop: None,
        symbol: None,
        facts: Vec::new(),
        received_gift_id: String::new(),
        can_be_deleted: false,
        giveaway: None,
        gift_code: SecretCode::default(),
        offer: None,
        gift: matches!(kind, "messageGift" | "messageUpgradedGift")
            .then(|| crate::premium_hub::parse_message_gift(value))
            .flatten()
            .map(Box::new),
    };
    match kind {
        "messageGift" => {
            let gift = value.get("gift")?;
            card.title = tr(keys::GIFT_LINK_LABEL_GIFT).into();
            let stars = int_of(gift, "star_count");
            card.subtitle = if value
                .get("is_prepaid_upgrade")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                tr(keys::Q_CORE_PREPAID_UPGRADE).into()
            } else {
                self::stars(stars)
            };
            card.text = text_field(value);
            card.sticker = sticker_of(gift.get("sticker"), files);
            card.received_gift_id = str_of(value, "received_gift_id");
            card.can_be_deleted = value
                .get("can_be_deleted")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let sell = int_of(value, "sell_star_count");
            if sell > 0
                && !value
                    .get("was_converted")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
            {
                card.facts
                    .push((tr(keys::Q_CORE_CONVERTS_TO).into(), self::stars(sell)));
            }
        }
        "messageUpgradedGift" => {
            let gift = value.get("gift")?;
            card.kind = GiftCardKind::Collectible;
            let number = int_of(gift, "number");
            let title = str_of(gift, "title");
            card.title = if number > 0 {
                format!("{title} #{}", group_digits(number))
            } else {
                title
            };
            card.subtitle = tr(keys::Q_MONEY_TX_COLLECTIBLE_GIFT).into();
            card.text = text_field(value);
            card.received_gift_id = str_of(value, "received_gift_id");
            card.dress_as_collectible(gift, files);
            for (label, key) in [
                (tr(keys::GIFT_RESALE_MODEL), "model"),
                (tr(keys::GIFT_RESALE_BACKDROP), "backdrop"),
                (tr(keys::GIFT_RESALE_SYMBOL), "symbol"),
            ] {
                let name = gift.get(key).map(|a| str_of(a, "name")).unwrap_or_default();
                if !name.is_empty() {
                    card.facts.push((label.into(), name));
                }
            }
        }
        "messageUpgradedGiftPurchaseOffer" => {
            let gift = value.get("gift")?;
            card.kind = GiftCardKind::Offer;
            card.dress_as_collectible(gift, files);
            let offer = GiftOffer {
                gift: parse_collectible(gift)?,
                price: GiftPrice::parse(value.get("price")?)?,
                ends: int_of(value, "expiration_date"),
            };
            card.title = offer.gift.full_name();
            card.offer = Some(Box::new(offer));
        }
        "messageGiftedPremium" => {
            card.kind = GiftCardKind::Premium;
            card.title = tr(keys::TODO_PREMIUM_LINK).into();
            card.subtitle = duration(int_of(value, "month_count"), int_of(value, "day_count"));
            card.text = text_field(value);
            card.sticker = sticker_of(value.get("sticker"), files);
        }
        "messageGiftedStars" => {
            card.kind = GiftCardKind::Stars;
            card.title = tr(keys::Q_MONEY_TX_GIFTED_STARS).into();
            card.subtitle = stars(int_of(value, "star_count"));
            card.sticker = sticker_of(value.get("sticker"), files);
        }
        "messagePremiumGiftCode" => {
            card.kind = GiftCardKind::GiftCode;
            card.title = tr(keys::Q_CORE_GIFT_CODE).into();
            card.gift_code = SecretCode(str_of(value, "code"));
            card.subtitle = tr_with(
                keys::Q_CORE_TELEGRAM_PREMIUM_FOR,
                &[(
                    "value",
                    &duration(int_of(value, "month_count"), int_of(value, "day_count")),
                )],
            );
            card.text = text_field(value);
            card.sticker = sticker_of(value.get("sticker"), files);
        }
        "messageGiveaway" => {
            card.kind = GiftCardKind::Giveaway;
            card.title = tr(keys::Q_REST_GIFT_REASON_GIVEAWAY).into();
            let winners = int_of(value, "winner_count");
            let prize = value.get("prize");
            let prize_type = prize
                .and_then(|p| p.get("@type"))
                .and_then(Value::as_str)
                .unwrap_or("");
            card.subtitle = match prize_type {
                "giveawayPrizeStars" => tr_with(
                    keys::Q_CORE_PRIZE_TO_WINNERS,
                    &[
                        (
                            "prize",
                            &stars(prize.map_or(0, |p| int_of(p, "star_count"))),
                        ),
                        ("winners", &trn_decimal(keys::Q_CORE_WINNERS_COUNT, winners)),
                    ],
                ),
                _ => tr_with(
                    keys::Q_CORE_TELEGRAM_PREMIUM_FOR_2,
                    &[
                        (
                            "winners",
                            &trn_decimal(keys::Q_CORE_SUBSCRIPTIONS_COUNT, winners),
                        ),
                        (
                            "p",
                            &duration(prize.map_or(0, |p| int_of(p, "month_count")), 0),
                        ),
                    ],
                ),
            };
            card.text = value
                .get("parameters")
                .map(|p| str_of(p, "prize_description"))
                .unwrap_or_default();
            card.sticker = sticker_of(value.get("sticker"), files);
            card.giveaway = Some(GiveawaySummary::parse_start(value));
        }
        "messageGiveawayWinners" => {
            card.kind = GiftCardKind::GiveawayWinners;
            card.title = tr(keys::Q_CORE_GIVEAWAY_WINNERS).into();
            card.subtitle = trn_decimal(keys::Q_CORE_WINNERS_COUNT, int_of(value, "winner_count"));
            card.text = str_of(value, "prize_description");
            let unclaimed = int_of(value, "unclaimed_prize_count");
            if unclaimed > 0 {
                card.facts
                    .push((tr(keys::Q_CORE_UNCLAIMED).into(), unclaimed.to_string()));
            }
            card.giveaway = Some(GiveawaySummary::parse_results(value));
        }
        "messageGiveawayPrizeStars" => {
            card.kind = GiftCardKind::Stars;
            card.title = tr(keys::Q_MONEY_TX_GIVEAWAY_PRIZE).into();
            card.subtitle = stars(int_of(value, "star_count"));
            if value
                .get("is_unclaimed")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                card.facts.push((
                    tr(keys::PROXY_BOX_STATUS).into(),
                    tr(keys::Q_CORE_UNCLAIMED).into(),
                ));
            }
            card.sticker = sticker_of(value.get("sticker"), files);
        }
        "messageRefundedUpgradedGift" => {
            let gift = value.get("gift")?;
            card.title = tr(keys::Q_CORE_GIFT_REFUNDED).into();
            card.subtitle = tr(keys::Q_CORE_DOWNGRADED_AFTER_A_REFUND).into();
            card.sticker = sticker_of(gift.get("sticker"), files);
        }
        _ => return None,
    }
    Some(card)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn build(kind: &str, v: Value) -> (Option<GiftCard>, usize) {
        let mut files = Vec::new();
        let card = build_gift_card(kind, &v, &mut files);
        (card, files.len())
    }

    fn sticker_json() -> Value {
        json!({"@type": "sticker", "id": 1, "emoji": "x", "width": 512, "height": 512,
               "format": {"@type": "stickerFormatWebp"},
               "sticker": {"@type": "file", "id": 21, "size": 10, "expected_size": 10,
                           "local": {"path": "", "is_downloading_completed": false, "can_be_downloaded": true},
                           "remote": {"id": "r", "unique_id": "u"}}})
    }

    #[test]
    fn a_purchase_offer_keeps_the_gift_its_price_and_when_it_ends() {
        let offer = |price: Value| {
            json!({"gift": {"@type": "upgradedGift", "title": "Pepe", "name": "Pepe-7", "number": 7,
                            "model": {"sticker": sticker_json()},
                            "backdrop": {"colors": {"center_color": 1, "edge_color": 2}},
                            "value_usd_amount": 900},
                   "state": {"@type": "giftPurchaseOfferStatePending"},
                   "price": price, "expiration_date": 77})
        };
        let (card, files) = build(
            "messageUpgradedGiftPurchaseOffer",
            offer(json!({"@type": "giftResalePriceGram", "gram_cent_count": 1250})),
        );
        let card = card.unwrap();
        assert_eq!(card.kind, GiftCardKind::Offer);
        assert_eq!((card.backdrop, files), (Some((1, 2)), 1));
        let offer_of = card.offer.unwrap();
        assert_eq!(offer_of.price, GiftPrice::TonCents(1250));
        assert_eq!((offer_of.ends, offer_of.gift.value_usd_amount), (77, 900));
        // A price this client does not know leaves the plain notice.
        let (none, _) = build("messageUpgradedGiftPurchaseOffer", offer(Value::Null));
        assert!(none.is_none());
    }

    #[test]
    fn regular_gift_card_shows_price_message_and_sticker() {
        let (card, files) = build(
            "messageGift",
            json!({"gift": {"star_count": 100, "sticker": sticker_json()},
                   "text": {"text": "Enjoy!", "entities": []},
                   "received_gift_id": "rg", "sell_star_count": 80}),
        );
        let card = card.unwrap();
        assert_eq!(card.kind, GiftCardKind::Regular);
        assert_eq!(card.subtitle, "100 Stars");
        assert_eq!(card.text, "Enjoy!");
        assert_eq!(card.received_gift_id, "rg");
        assert!(card.sticker.is_some());
        assert_eq!(files, 1);
        assert_eq!(
            card.facts,
            vec![("Converts to".to_string(), "80 Stars".to_string())]
        );
    }

    #[test]
    fn regular_gift_card_reads_can_be_deleted() {
        let (card, _) = build("messageGift", json!({"gift": {"star_count": 1}}));
        assert!(!card.unwrap().can_be_deleted);
        let (card, _) = build(
            "messageGift",
            json!({"gift": {"star_count": 1}, "can_be_deleted": true}),
        );
        assert!(card.unwrap().can_be_deleted);
    }

    #[test]
    fn converted_gift_hides_conversion_fact() {
        let (card, _) = build(
            "messageGift",
            json!({"gift": {"star_count": 1}, "sell_star_count": 5, "was_converted": true}),
        );
        let card = card.unwrap();
        assert_eq!(card.subtitle, "1 Star");
        assert!(card.facts.is_empty());
    }

    #[test]
    fn collectible_card_has_backdrop_and_attributes() {
        let (card, _) = build(
            "messageUpgradedGift",
            json!({"gift": {"title": "Plush Pepe", "number": 4242,
                            "model": {"name": "Classic", "sticker": sticker_json()},
                            "symbol": {"name": "Star", "sticker": sticker_json()},
                            "backdrop": {"name": "Onyx", "colors": {"center_color": 1, "edge_color": 2, "symbol_color": 3}}}}),
        );
        let card = card.unwrap();
        assert_eq!(card.title, "Plush Pepe #4,242");
        assert_eq!(card.backdrop, Some((1, 2)));
        assert_eq!(card.symbol.map(|(_, color)| color), Some(3));
        assert_eq!(card.facts.len(), 3);
        assert_eq!(card.facts[0].0, "Model");
    }

    #[test]
    fn premium_stars_code_and_giveaway_cards() {
        let (premium, _) = build(
            "messageGiftedPremium",
            json!({"month_count": 12, "text": {"text": "Hi", "entities": []}}),
        );
        assert_eq!(premium.unwrap().subtitle, "1 year");
        let (stars, _) = build("messageGiftedStars", json!({"star_count": 250}));
        assert_eq!(stars.unwrap().subtitle, "250 Stars");
        let (code, _) = build(
            "messagePremiumGiftCode",
            json!({"month_count": 3, "code": "secret"}),
        );
        let code = code.unwrap();
        assert_eq!(code.subtitle, "Telegram Premium for 3 months");
        // The code is kept for the card's button but never printed.
        assert_eq!(code.gift_code.0, "secret");
        assert!(!format!("{code:?}").contains("secret"));
        let (giveaway, _) = build(
            "messageGiveaway",
            json!({"winner_count": 5, "prize": {"@type": "giveawayPrizeStars", "star_count": 500},
                   "parameters": {"prize_description": "Plus a mug"}}),
        );
        let giveaway = giveaway.unwrap();
        assert_eq!(giveaway.subtitle, "500 Stars to 5 winners");
        assert_eq!(giveaway.text, "Plus a mug");
        let (winners, _) = build(
            "messageGiveawayWinners",
            json!({"winner_count": 1, "unclaimed_prize_count": 2}),
        );
        assert_eq!(
            winners.unwrap().facts,
            vec![("Unclaimed".to_string(), "2".to_string())]
        );
    }

    #[test]
    fn prize_and_refunded_cards() {
        let (prize, _) = build(
            "messageGiveawayPrizeStars",
            json!({"star_count": 100, "is_unclaimed": true, "sticker": sticker_json()}),
        );
        let prize = prize.unwrap();
        assert_eq!(prize.subtitle, "100 Stars");
        assert_eq!(prize.facts[0].1, "Unclaimed");
        assert!(prize.sticker.is_some());
        let (refunded, _) = build(
            "messageRefundedUpgradedGift",
            json!({"gift": {"star_count": 5, "sticker": sticker_json()}}),
        );
        assert_eq!(refunded.unwrap().title, "Gift refunded");
    }

    #[test]
    fn other_constructors_have_no_card() {
        assert!(build("messagePinMessage", json!({})).0.is_none());
    }
}
