//! Where the user's Stars went: totals, months, categories and the peers
//! paid most, counted over the loaded history (mokaGram's "Траты звёзд").

use super::StarTx;
use crate::telegram::envelope::MessageSender;

/// What a spend paid for, from its `starTransactionType*` name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpendCategory {
    Gifts,
    PaidMedia,
    Reactions,
    PaidMessages,
    Subscriptions,
    Ads,
    Other,
}

impl SpendCategory {
    pub fn of(kind: &str) -> Self {
        let has = |part: &str| kind.contains(part);
        if has("Gift") {
            Self::Gifts
        } else if has("PaidMedia") {
            Self::PaidMedia
        } else if has("Reaction") {
            Self::Reactions
        } else if has("PaidMessage") {
            Self::PaidMessages
        } else if has("Subscription") {
            Self::Subscriptions
        } else if has("Ads") {
            Self::Ads
        } else {
            Self::Other
        }
    }
}

/// The totals the spending box shows, in whole Stars.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Spending {
    pub total: i64,
    pub last_30_days: i64,
    /// `(year, month 1..=12, stars)`, newest first.
    pub months: Vec<(i32, u32, i64)>,
    /// Biggest first.
    pub categories: Vec<(SpendCategory, i64)>,
    /// The peers paid most, biggest first, at most five.
    pub top: Vec<(MessageSender, i64)>,
    /// How many history rows were counted (spends or not).
    pub counted: usize,
}

/// The UTC calendar `(year, month)` of a Unix time (Howard Hinnant's
/// `civil_from_days`).
fn year_month(unix: i32) -> (i32, u32) {
    let z = i64::from(unix).div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (
        i32::try_from(year).unwrap_or(1970),
        u32::try_from(month).unwrap_or(1),
    )
}

/// Adds `stars` to the entry keyed `key`, or appends one.
fn bump<K: PartialEq>(list: &mut Vec<(K, i64)>, key: K, stars: i64) {
    match list.iter_mut().find(|(k, _)| *k == key) {
        Some((_, sum)) => *sum += stars,
        None => list.push((key, stars)),
    }
}

/// Counts the outgoing, non-refund rows of `txs`; `now` is a Unix time.
pub fn spending(txs: &[StarTx], now: i32) -> Spending {
    let mut out = Spending {
        counted: txs.len(),
        ..Spending::default()
    };
    let mut months: Vec<((i32, u32), i64)> = Vec::new();
    for tx in txs.iter().filter(|tx| !tx.is_incoming() && !tx.is_refund) {
        let stars = tx.amount.stars.saturating_abs();
        out.total += stars;
        if now.saturating_sub(tx.date) <= 30 * 86_400 {
            out.last_30_days += stars;
        }
        bump(&mut months, year_month(tx.date), stars);
        bump(&mut out.categories, SpendCategory::of(&tx.kind), stars);
        if let Some(peer) = tx.peer {
            bump(&mut out.top, peer, stars);
        }
    }
    months.sort_by_key(|m| std::cmp::Reverse(m.0));
    out.months = months.into_iter().map(|((y, m), s)| (y, m, s)).collect();
    out.categories
        .sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    out.top.sort_by_key(|t| std::cmp::Reverse(t.1));
    out.top.truncate(5);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::premium_hub::StarAmount;

    fn tx(stars: i64, date: i32, kind: &str, peer: Option<i64>) -> StarTx {
        StarTx {
            id: format!("{stars}-{date}"),
            amount: StarAmount { stars, nanos: 0 },
            is_refund: false,
            date,
            title: String::new(),
            detail: String::new(),
            peer: peer.map(|user_id| MessageSender::User { user_id }),
            kind: kind.into(),
            gift_sticker: None,
        }
    }

    #[test]
    fn dates_fall_in_their_utc_month() {
        assert_eq!(year_month(0), (1970, 1));
        // 2026-03-01 00:00:00 UTC and the second before it.
        assert_eq!(year_month(1_772_323_200), (2026, 3));
        assert_eq!(year_month(1_772_323_199), (2026, 2));
    }

    #[test]
    fn only_spends_count_and_group_by_month_category_and_peer() {
        let now = 1_772_323_200 + 10 * 86_400;
        let txs = vec![
            tx(
                -50,
                now - 86_400,
                "starTransactionTypeGiftPurchase",
                Some(7),
            ),
            tx(
                -20,
                now - 2 * 86_400,
                "starTransactionTypeChannelPaidReactionSend",
                Some(9),
            ),
            tx(
                -30,
                now - 40 * 86_400,
                "starTransactionTypeGiftPurchase",
                Some(7),
            ),
            tx(100, now, "starTransactionTypeFragmentDeposit", None),
            StarTx {
                is_refund: true,
                ..tx(-5, now, "starTransactionTypeBotPaidMediaPurchase", None)
            },
        ];
        let s = spending(&txs, now);
        assert_eq!(s.total, 100);
        assert_eq!(s.last_30_days, 70);
        assert_eq!(s.counted, 5);
        assert_eq!(s.months, vec![(2026, 3, 70), (2026, 1, 30)]);
        assert_eq!(
            s.categories,
            vec![(SpendCategory::Gifts, 80), (SpendCategory::Reactions, 20)]
        );
        assert_eq!(
            s.top.first(),
            Some(&(MessageSender::User { user_id: 7 }, 80))
        );
    }
}
