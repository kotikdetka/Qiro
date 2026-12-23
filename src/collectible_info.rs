//! Collectible usernames and phone numbers that were bought on Fragment
//! (tdesktop `ui/boxes/collectible_info_box.cpp`,
//! `SessionNavigation::resolveCollectible`).
//!
//! Tapping a collectible username or phone number asks TDLib
//! `getCollectibleItemInfo` and shows who it belongs to, when it was bought
//! and for how much, with a "Learn More" button to Fragment.
#![deny(clippy::indexing_slicing)]

use crate::ids::{ChatId, RequestId};
use crate::lang::{decimal_mark, keys, tr, tr_with};
use serde_json::Value;

/// A username or a phone number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectibleKind {
    Username,
    Phone,
}

impl CollectibleKind {
    /// tdesktop `DetectCollectibleType`: a leading "+" is a phone number.
    pub fn detect(entity: &str) -> Self {
        if entity.starts_with('+') {
            Self::Phone
        } else {
            Self::Username
        }
    }
}

/// `collectibleItemInfo`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CollectibleInfo {
    pub purchase_date: i64,
    /// Fiat currency of `amount` ("USD"), amount in its smallest units.
    pub currency: String,
    pub amount: i64,
    /// "TON" with `crypto_amount` in nanoTON.
    pub crypto_currency: String,
    pub crypto_amount: i64,
    /// Fragment's page for the item ("Learn More").
    pub url: String,
}

/// `collectibleItemInfo` as TDLib sends it.
pub fn parse_collectible_info(value: &Value) -> CollectibleInfo {
    // int64 amounts come as strings, int53 ones as numbers.
    let int = |key: &str| crate::telegram::envelope::int53_or_zero(value.get(key));
    let text = |key: &str| {
        value
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    CollectibleInfo {
        purchase_date: int("purchase_date"),
        currency: text("currency"),
        amount: int("amount"),
        crypto_currency: text("cryptocurrency"),
        crypto_amount: int("cryptocurrency_amount"),
        url: text("url"),
    }
}

/// The tapped item, before any request exists for it. The sender turns it
/// into a [`CollectibleLookup`] under its own request, so a lookup with no
/// request to answer it cannot be stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupSpec {
    pub kind: CollectibleKind,
    /// The username without "@", or the phone number as "+digits".
    pub entity: String,
    pub owner_name: String,
    pub owner_chat: Option<ChatId>,
    pub copy_text: String,
}

/// The tapped item and the progress of its lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectibleLookup {
    pub kind: CollectibleKind,
    /// The username without "@", or the phone number as "+digits".
    pub entity: String,
    /// Who owns it: shown in the pill, with their picture.
    pub owner_name: String,
    pub owner_chat: Option<ChatId>,
    /// What "Copy Link" copies; empty for phone numbers.
    pub copy_text: String,
    pub stage: LookupStage,
}

/// Where a lookup is. An answer or an error applies only to the `Loading`
/// stage whose request it answers, so a lookup replaced by another one never
/// takes the earlier one's result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LookupStage {
    /// `getCollectibleItemInfo` is out under this request.
    Loading(RequestId),
    Ready(CollectibleInfo),
    /// The TDLib error of a failed lookup, until the UI has dealt with it.
    Failed(String),
}

impl LookupSpec {
    pub fn new(
        entity: &str,
        owner_name: &str,
        owner_chat: Option<ChatId>,
        copy_text: String,
    ) -> Self {
        Self {
            kind: CollectibleKind::detect(entity),
            entity: entity.to_string(),
            owner_name: owner_name.to_string(),
            owner_chat,
            copy_text,
        }
    }

    /// The lookup of this item at `stage` (`Loading` under the request the
    /// sender made for it).
    pub fn into_lookup(self, stage: LookupStage) -> CollectibleLookup {
        CollectibleLookup {
            kind: self.kind,
            entity: self.entity,
            owner_name: self.owner_name,
            owner_chat: self.owner_chat,
            copy_text: self.copy_text,
            stage,
        }
    }
}

impl CollectibleLookup {
    pub fn info(&self) -> Option<&CollectibleInfo> {
        match &self.stage {
            LookupStage::Ready(info) => Some(info),
            _ => None,
        }
    }

    pub fn failure(&self) -> Option<&str> {
        match &self.stage {
            LookupStage::Failed(reason) => Some(reason),
            _ => None,
        }
    }

    pub fn is_loading(&self) -> bool {
        matches!(self.stage, LookupStage::Loading(_))
    }

    /// The answer of `request`: taken only while that request is the one
    /// the lookup waits for.
    pub fn answer(&mut self, request: Option<RequestId>, info: CollectibleInfo) {
        if let (Some(request), LookupStage::Loading(waiting)) = (request, &self.stage)
            && *waiting == request
        {
            self.stage = LookupStage::Ready(info);
        }
    }

    /// The error of `request`, under the same rule as [`Self::answer`].
    pub fn fail(&mut self, request: Option<RequestId>, reason: String) {
        if let (Some(request), LookupStage::Loading(waiting)) = (request, &self.stage)
            && *waiting == request
        {
            self.stage = LookupStage::Failed(reason);
        }
    }
}

/// The `getCollectibleItemInfo` type of an entity.
pub fn item_type(kind: CollectibleKind, entity: &str) -> Value {
    match kind {
        CollectibleKind::Username => serde_json::json!({
            "@type": "collectibleItemTypeUsername",
            "username": entity.trim_start_matches('@'),
        }),
        CollectibleKind::Phone => serde_json::json!({
            "@type": "collectibleItemTypePhoneNumber",
            "phone_number": entity,
        }),
    }
}

/// `FormatEntity`: "@name", or the phone number in groups.
pub fn format_entity(kind: CollectibleKind, entity: &str) -> String {
    match kind {
        CollectibleKind::Username => {
            if entity.starts_with('@') {
                entity.to_string()
            } else {
                format!("@{entity}")
            }
        }
        CollectibleKind::Phone => {
            let digits: String = entity.chars().filter(char::is_ascii_digit).collect();
            format!("+{digits}")
        }
    }
}

/// `lng_collectible_*_title`: "{entity} is a collectible … that belongs to".
pub fn title(kind: CollectibleKind, entity: &str) -> String {
    match kind {
        CollectibleKind::Username => {
            tr_with(keys::COLLECTIBLE_USERNAME_TITLE, &[("username", entity)])
        }
        CollectibleKind::Phone => tr_with(keys::COLLECTIBLE_PHONE_TITLE, &[("phone", entity)]),
    }
}

/// `lng_collectible_*_info` with the date in place, as words: `**bold**`
/// marks kept, `{price}` left for the caller to draw.
pub fn info_words(kind: CollectibleKind, date: &str) -> Vec<String> {
    let key = match kind {
        CollectibleKind::Username => keys::COLLECTIBLE_USERNAME_INFO,
        CollectibleKind::Phone => keys::COLLECTIBLE_PHONE_INFO,
    };
    tr_with(key, &[("date", date), ("price", "{price}")])
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

/// The byte range of `word` in `sentence`, or `None` when a translation
/// leaves it out, so a highlight never lands outside the text.
pub fn word_range(sentence: &str, word: &str) -> Option<std::ops::Range<usize>> {
    if word.is_empty() {
        return None;
    }
    let start = sentence.find(word)?;
    Some(start..start + word.len())
}

/// `lng_collectible_*_copy`.
pub fn copy_label(kind: CollectibleKind) -> &'static str {
    match kind {
        CollectibleKind::Username => tr(keys::CONTEXT_COPY_LINK),
        CollectibleKind::Phone => tr(keys::PROFILE_COPY_PHONE),
    }
}

/// The crypto part of the price (`FormatPrice`): TON as "major.minor"
/// of nine decimals, up to seven trailing zeros cut (`MinorPart`), other
/// currencies as "{CUR:amount}".
pub fn crypto_text(info: &CollectibleInfo) -> String {
    if info.crypto_currency != "TON" {
        return format!("{{{}:{}}}", info.crypto_currency, info.crypto_amount);
    }
    const MINOR: usize = 9;
    let digits = info.crypto_amount.max(0).to_string();
    let (major, minor) = if digits.len() > MINOR {
        let split = digits.len() - MINOR;
        (
            digits.get(..split).unwrap_or("0").to_string(),
            digits.get(split..).unwrap_or("").to_string(),
        )
    } else {
        ("0".to_string(), format!("{digits:0>MINOR$}"))
    };
    let mut minor = minor;
    // `MinorPart` chops at most MINOR - 2 trailing zeros.
    let mut chopped = 0;
    while chopped < MINOR - 2 && minor.ends_with('0') {
        minor.pop();
        chopped += 1;
    }
    format!("{major}{}{minor}", decimal_mark())
}

/// The fiat part, "$12.34": the currency's sign, or its code.
pub fn fiat_text(info: &CollectibleInfo) -> String {
    let code = info.currency.as_str();
    let price = crate::telegram::envelope::format_payment_price(code, info.amount);
    let sign = crate::ton_wallet::fiat::currency_symbol(code);
    match price.strip_prefix(code).map(str::trim_start) {
        Some(amount) if sign != code => format!("{sign}{amount}"),
        _ => price,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_kind_follows_the_plus() {
        assert_eq!(CollectibleKind::detect("+8881234"), CollectibleKind::Phone);
        assert_eq!(CollectibleKind::detect("durov"), CollectibleKind::Username);
    }

    #[test]
    fn the_highlight_is_found_in_any_template_and_dropped_when_absent() {
        let sentence = "ça: Fragment le 5 pour";
        let range = word_range(sentence, "Fragment").expect("present");
        assert_eq!(sentence.get(range), Some("Fragment"));
        assert_eq!(word_range("sans le mot", "Fragment"), None);
        assert_eq!(word_range("x", ""), None);
    }

    #[test]
    fn the_info_is_read() {
        let info = parse_collectible_info(&json!({
            "@type": "collectibleItemInfo", "purchase_date": 1_700_000_000,
            "currency": "USD", "amount": 1234, "cryptocurrency": "TON",
            "cryptocurrency_amount": "5500000000", "url": "https://fragment.com/username/x",
        }));
        assert_eq!(info.purchase_date, 1_700_000_000);
        assert_eq!(info.url, "https://fragment.com/username/x");
        assert_eq!(crypto_text(&info), "5.50");
        assert_eq!(fiat_text(&info), "$12.34");
    }

    #[test]
    fn ton_minor_digits_are_chopped_like_tdesktop() {
        let ton = |amount| CollectibleInfo {
            crypto_currency: "TON".into(),
            crypto_amount: amount,
            ..CollectibleInfo::default()
        };
        assert_eq!(crypto_text(&ton(1_000_000_000)), "1.00");
        assert_eq!(crypto_text(&ton(1_234_567_891)), "1.234567891");
        assert_eq!(crypto_text(&ton(1_230_000_000)), "1.23");
        assert_eq!(crypto_text(&ton(5_000_000)), "0.005");
        assert_eq!(crypto_text(&ton(0)), "0.00");
    }

    #[test]
    fn entities_are_formatted_and_requested_by_kind() {
        assert_eq!(format_entity(CollectibleKind::Username, "name"), "@name");
        assert_eq!(format_entity(CollectibleKind::Username, "@name"), "@name");
        assert_eq!(
            format_entity(CollectibleKind::Phone, "+888 12-3"),
            "+888123"
        );
        assert_eq!(
            item_type(CollectibleKind::Phone, "+888123")["phone_number"],
            "+888123"
        );
        assert_eq!(
            item_type(CollectibleKind::Username, "@name")["username"],
            "name"
        );
    }
}
