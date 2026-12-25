//! Offers to buy a collectible from its owner (Telegram Desktop
//! `history_view_theme_document.cpp` `GiftServiceBox` texts and
//! `boxes/transfer_gift_box.cpp` `ShowGiftSaleAcceptBox`): the state line
//! of the card, the seller's share and how the price compares.

use crate::gift_manage::GiftLimits;
use crate::lang::{keys, tr, tr_with};
use crate::marketplace::GiftPrice;
use crate::telegram::envelope::GiftOfferState;

/// `sendGiftPurchaseOffer.duration`: 6, 12, 24, 36, 48 and 72 hours.
pub const OFFER_HOURS: [i32; 6] = [6, 12, 24, 36, 48, 72];
/// One day, until the buyer picks another.
pub const OFFER_HOURS_DEFAULT: i32 = 24;
/// tdesktop `stars_usd_sell_rate_x1000`: US cents for 1,000 Stars.
const STAR_CENTS_PER_THOUSAND: f64 = 1300.;

/// The state line of an offer's card, and the part of it in bold.
pub fn offer_state_line(state: GiftOfferState, ends: i64, now: i64) -> (String, String) {
    let plain = |key| (tr(key).to_string(), String::new());
    match state {
        GiftOfferState::Accepted => plain(keys::ACTION_GIFT_OFFER_STATE_ACCEPTED),
        GiftOfferState::Rejected => plain(keys::ACTION_GIFT_OFFER_STATE_REJECTED),
        GiftOfferState::Pending | GiftOfferState::Unknown if now >= ends => {
            plain(keys::ACTION_GIFT_OFFER_STATE_EXPIRED)
        }
        GiftOfferState::Pending | GiftOfferState::Unknown => {
            let time = time_left(ends.saturating_sub(now));
            let line = tr_with(
                keys::ACTION_GIFT_OFFER_STATE_EXPIRES,
                &[("time", time.as_str())],
            );
            (line, time)
        }
    }
}

/// Whole minutes, rounded up: "5 h 12 m", "5 h", "12 m".
fn time_left(seconds: i64) -> String {
    let left = seconds.saturating_add(59);
    let hours = (left / 3600).to_string();
    let minutes = left % 3600 / 60;
    let minutes_text = minutes.to_string();
    if left < 3600 {
        tr_with(
            keys::ACTION_GIFT_OFFER_TIME_SMALL,
            &[("minutes", minutes_text.as_str())],
        )
    } else if minutes == 0 {
        tr_with(
            keys::ACTION_GIFT_OFFER_TIME_LARGE,
            &[("hours", hours.as_str())],
        )
    } else {
        tr_with(
            keys::ACTION_GIFT_OFFER_TIME_MEDIUM,
            &[
                ("hours", hours.as_str()),
                ("minutes", minutes_text.as_str()),
            ],
        )
    }
}

/// Seconds until [`offer_state_line`] of a waiting offer reads differently.
pub fn offer_refresh_in(ends: i64, now: i64) -> Option<u32> {
    let left = ends.saturating_sub(now);
    if left <= 0 {
        return None;
    }
    let part = left % 60;
    u32::try_from(if part == 0 { 60 } else { part }).ok()
}

/// What the seller gets of `price`. Grams come down to whole cents.
pub fn offer_share(price: GiftPrice, limits: &GiftLimits) -> GiftPrice {
    let share = |amount: i64, per_mille: i64| amount.saturating_mul(per_mille) / 1000;
    match price {
        GiftPrice::Stars(n) => GiftPrice::Stars(share(n, limits.resale_star_earnings())),
        GiftPrice::TonCents(n) => GiftPrice::TonCents(share(n, limits.resale_gram_earnings())),
    }
}

/// How the seller's share compares with the gift's average price.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OfferComparison {
    pub percent: i64,
    pub higher: bool,
    /// Higher, or less than a tenth lower.
    pub good: bool,
}

/// `None` when either side has no price in dollars, or they are about the
/// same. `value_cents`: `upgradedGift.value_usd_amount`.
pub fn compare_offer(
    share: GiftPrice,
    value_cents: i64,
    gram_usd: Option<f64>,
) -> Option<OfferComparison> {
    if value_cents <= 0 {
        return None;
    }
    let offered = match share {
        GiftPrice::Stars(n) => n as f64 * STAR_CENTS_PER_THOUSAND / 1000.,
        GiftPrice::TonCents(n) => n as f64 * gram_usd?,
    };
    let diff = offered - value_cents as f64;
    let percent = (diff / value_cents as f64 * 100.).abs();
    let higher = diff > 0.;
    (percent >= 1.).then(|| OfferComparison {
        percent: percent.round() as i64,
        higher,
        good: higher || percent < 10.,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_waiting_offer_counts_whole_minutes_down_and_then_expires() {
        let line =
            |left: i64| offer_state_line(GiftOfferState::Pending, 1_000_000 + left, 1_000_000);
        assert_eq!(line(6 * 3600).1, "6 h");
        assert_eq!(line(5 * 3600 + 61).1, "5 h 2 m");
        assert_eq!(line(3541).1, "1 h", "59:01 rounds up to the hour");
        assert_eq!(line(1), ("This offer expires in 1 m.".into(), "1 m".into()));
        assert_eq!(
            line(0),
            ("This offer has expired.".to_string(), String::new())
        );
        assert_eq!(
            offer_state_line(GiftOfferState::Rejected, 0, 5).0,
            "This offer was rejected."
        );
    }

    #[test]
    fn the_line_is_drawn_again_when_its_minute_changes() {
        assert_eq!(offer_refresh_in(100, 100), None);
        assert_eq!(offer_refresh_in(161, 100), Some(1));
        assert_eq!(offer_refresh_in(160, 100), Some(60));
    }

    #[test]
    fn the_seller_gets_the_price_after_fees() {
        let mut limits = GiftLimits::default();
        assert_eq!(
            offer_share(GiftPrice::Stars(1000), &limits),
            GiftPrice::Stars(800)
        );
        limits.set(crate::gift_manage::GiftOption::ResaleGramEarnings, 950);
        assert_eq!(
            offer_share(GiftPrice::TonCents(1001), &limits),
            GiftPrice::TonCents(950)
        );
    }

    #[test]
    fn the_share_compares_with_the_average_price_in_dollars() {
        // 1,000 Stars are $13.
        let of = |cents| compare_offer(GiftPrice::Stars(1000), cents, None);
        assert_eq!(
            of(1000),
            Some(OfferComparison {
                percent: 30,
                higher: true,
                good: true
            })
        );
        assert!(of(1400).is_some_and(|c| !c.higher && c.good && c.percent == 7));
        assert!(of(2600).is_some_and(|c| !c.higher && !c.good && c.percent == 50));
        assert_eq!(of(1300), None, "the same price");
        assert_eq!(of(0), None, "no average price");
        let grams = |usd| compare_offer(GiftPrice::TonCents(1000), 1500, usd);
        assert_eq!(grams(None), None, "no rate for Grams yet");
        assert!(grams(Some(3.0)).is_some_and(|c| c.higher && c.percent == 100));
    }
}
