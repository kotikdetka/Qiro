//! The price of a collectible on resale and the answer to buying one.
#![deny(clippy::indexing_slicing)]
use crate::lang::{keys, trn};
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GiftPrice {
    Stars(i64),
    TonCents(i64),
}

impl GiftPrice {
    pub fn valid(self) -> bool {
        let amount = match self {
            Self::Stars(n) | Self::TonCents(n) => n,
        };
        (1..=9_007_199_254_740_991).contains(&amount)
    }
    pub fn json(self) -> Value {
        match self {
            Self::Stars(n) => json!({"@type":"giftResalePriceStar","star_count":n}),
            Self::TonCents(n) => json!({"@type":"giftResalePriceGram","gram_cent_count":n}),
        }
    }
    pub fn label(self) -> String {
        match self {
            Self::Stars(n) => trn(keys::ACTION_GIFT_FOR_STARS, n),
            Self::TonCents(n) => format!("{}.{:02} TON", n / 100, n % 100),
        }
    }
    pub fn parse(v: &Value) -> Option<Self> {
        let integer = |key| {
            v.get(key)
                .and_then(|n| n.as_i64().or_else(|| n.as_str()?.parse().ok()))
        };
        let price = match v.get("@type")?.as_str()? {
            "giftResalePriceStar" => Self::Stars(integer("star_count")?),
            "giftResalePriceGram" => Self::TonCents(integer("gram_cent_count")?),
            _ => return None,
        };
        price.valid().then_some(price)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GiftPurchaseResult {
    Sent(String),
    PriceIncreased(Option<GiftPrice>),
}
