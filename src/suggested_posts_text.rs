//! The wording of the suggested-post boxes (`lng_suggest_*` in Telegram
//! Desktop's `lang.strings`), kept apart from the core types.

use super::{SuggestMode, SuggestedPostLimits, SuggestedPostPurpose, SuggestedPrice};
use crate::lang::{keys, tr, tr_with};

/// The price box's main button: "Update Terms" when changing, "Offer for
/// Free" with no amount, else "Offer" before the amount (the icon and
/// number are drawn after it).
pub fn price_submit_label(mode: SuggestMode, price: Option<SuggestedPrice>) -> &'static str {
    match (mode, price) {
        (SuggestMode::Change, _) => tr(keys::Q_CORE_UPDATE_TERMS),
        (_, None) => tr(keys::Q_CORE_OFFER_FOR_FREE),
        (_, Some(_)) => tr(keys::Q_CORE_OFFER),
    }
}

/// The price box's tab labels: (Stars, Grams).
pub fn currency_tabs(admin: bool) -> (&'static str, &'static str) {
    if admin {
        (
            tr(keys::Q_CORE_REQUEST_STARS),
            tr(keys::Q_CORE_REQUEST_GRAMS),
        )
    } else {
        (tr(keys::Q_CORE_OFFER_STARS), tr(keys::Q_CORE_OFFER_GRAMS))
    }
}

/// The section title above the price field.
pub fn price_section_title(ton: bool) -> &'static str {
    if ton {
        tr(keys::Q_CORE_ENTER_PRICE_IN_GRAMS)
    } else {
        tr(keys::Q_CORE_ENTER_PRICE_IN_STARS)
    }
}

/// The member's note under the field.
pub fn price_about_member(ton: bool) -> &'static str {
    if ton {
        tr(keys::Q_CORE_CHOOSE_HOW_MANY_GRAMS_TO_PAY_TO)
    } else {
        tr(keys::Q_CORE_CHOOSE_HOW_MANY_STARS_TO_PAY_TO)
    }
}

/// `lng_suggest_options_stars_warning` (bold parts are plain here).
pub fn stars_warning() -> &'static str {
    tr(keys::Q_CORE_STARS_WARNING)
}

/// `lng_suggest_options_date_about`.
pub fn date_about() -> &'static str {
    tr(keys::Q_CORE_DATE_ABOUT)
}

/// The accept box (`ConfirmApproval`): the question and, with a price,
/// what is paid or received. `channel` and `from` are display names;
/// `date` the formatted time, `None` for "right now".
pub fn accept_text(
    admin: bool,
    from: &str,
    channel: &str,
    price: Option<SuggestedPrice>,
    date: Option<&str>,
    limits: &SuggestedPostLimits,
) -> String {
    let mut text = if admin {
        tr_with(
            keys::Q_CORE_DO_YOU_WANT_TO_PUBLISH_THIS_POST,
            &[("from", &from.to_string())],
        )
    } else {
        tr_with(
            keys::Q_CORE_DO_YOU_WANT_TO_PUBLISH_THIS_POST_2,
            &[("channel", &channel.to_string())],
        )
    };
    let Some(price) = price else {
        return text;
    };
    let when = date.map_or_else(|| tr(keys::Q_CORE_RIGHT_NOW).to_string(), str::to_string);
    text.push_str("\n\n");
    if admin {
        text.push_str(&tr_with(
            keys::Q_CORE_SUGGEST_CHANNEL_GETS,
            &[
                ("channel", channel),
                ("price", &limits.after_commission_label(price)),
                ("percent", &limits.percent_label(price)),
                ("when", &when),
            ],
        ));
        if !price.is_ton() {
            text.push_str("\n\n");
            text.push_str(stars_warning());
        }
    } else {
        text.push_str(&tr_with(
            keys::Q_CORE_SUGGEST_YOU_PAY,
            &[("price", &price.label()), ("when", &when)],
        ));
    }
    text
}

/// The decline box's question (`lng_suggest_decline_text` / `_to`).
pub fn decline_text(admin: bool, from: &str, channel: &str) -> String {
    if admin {
        tr_with(
            keys::Q_CORE_DO_YOU_WANT_TO_DECLINE_PUBLISHING_THIS,
            &[("from", &from.to_string())],
        )
    } else {
        tr_with(
            keys::Q_CORE_DO_YOU_WANT_TO_DECLINE_PUBLISHING_THIS_2,
            &[("channel", &channel.to_string())],
        )
    }
}

/// `declineSuggestedPost.comment` allows 0-128 characters.
pub const DECLINE_REASON_MAX: usize = 128;

/// "{amount} Grams Needed" (`lng_suggest_low_ton_title`).
pub fn low_ton_title(price: SuggestedPrice) -> String {
    tr_with(
        keys::Q_CORE_GRAMS_NEEDED,
        &[("number_text", &price.number_text().to_string())],
    )
}

/// `lng_suggest_low_ton_text`.
pub fn low_ton_text() -> &'static str {
    tr(keys::Q_CORE_YOU_CAN_ADD_FUNDS_TO_YOUR_BALANCE)
}
/// `lng_suggest_low_ton_fragment`.
pub fn low_ton_button() -> &'static str {
    tr(keys::Q_CORE_LOW_TON_BUTTON)
}
/// `lng_suggest_low_ton_fragment_url`.
pub const LOW_TON_URL: &str = "https://fragment.com/ads/topup";

/// The delete box over a paid post younger than the lifetime minimum
/// (`lng_suggest_warn_*`): (title, text).
pub fn delete_warning(ton: bool) -> (&'static str, &'static str) {
    if ton {
        (
            tr(keys::Q_CORE_GRAMS_WILL_BE_LOST),
            tr(keys::Q_CORE_YOU_WONT_RECEIVE_GRAMS_FOR_THE_POST),
        )
    } else {
        (
            tr(keys::Q_CORE_STARS_WILL_BE_LOST),
            tr(keys::Q_CORE_YOU_WONT_RECEIVE_STARS_FOR_THE_POST),
        )
    }
}

/// `lng_suggest_warn_delete_anyway`.
pub fn delete_anyway() -> &'static str {
    tr(keys::Q_CORE_DELETE_ANYWAY)
}

/// "12.5" or "12,5" Grams as Gram cents; more than two decimals is not a
/// valid price.
pub fn parse_gram_cents(text: &str) -> Option<i64> {
    let text = text.trim().replace(',', ".");
    let (whole, fraction) = text.split_once('.').unwrap_or((text.as_str(), ""));
    if fraction.len() > 2
        || !whole.chars().all(|c| c.is_ascii_digit())
        || !fraction.chars().all(|c| c.is_ascii_digit())
        || (whole.is_empty() && fraction.is_empty())
    {
        return None;
    }
    let whole: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let cents: i64 = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<i64>().ok()?.saturating_mul(10),
        _ => fraction.parse().ok()?,
    };
    whole.checked_mul(100)?.checked_add(cents)
}

/// The text a price field shows for `price` in its own currency.
pub fn field_text(price: Option<SuggestedPrice>) -> String {
    match price {
        Some(SuggestedPrice::Stars(count)) => count.to_string(),
        Some(price @ SuggestedPrice::TonCents(_)) => {
            crate::ton_wallet::format_gram_amount(price.nanos()).replace(',', "")
        }
        None => String::new(),
    }
}

/// The toast for a refused request. Qiro keeps only the error's class,
/// never TDLib's text (it can carry private data), so the toast names
/// what failed and the class.
pub fn error_note(purpose: SuggestedPostPurpose, reason: &str) -> String {
    let what = match purpose {
        SuggestedPostPurpose::Approve { .. } => tr(keys::Q_CORE_PUBLISH_THE_POST),
        SuggestedPostPurpose::Decline { .. } => tr(keys::Q_CORE_DECLINE_THE_POST),
        SuggestedPostPurpose::AddOffer { .. } | SuggestedPostPurpose::SendChange { .. } => {
            tr(keys::Q_CORE_SEND_THE_OFFER)
        }
    };
    tr_with(
        keys::Q_CORE_COULDNT,
        &[("what", &what.to_string()), ("reason", &reason.to_string())],
    )
}

/// What "Edit Message" puts in the composer, and whether the suggestion
/// is media (its caption is edited and the media copied). `None` when
/// the content can't be edited that way (tdesktop
/// `CanEditSuggestedMessage`: no rich pages, media must take a caption).
pub fn edit_source(content: &crate::telegram::envelope::MessageContent) -> Option<(String, bool)> {
    use crate::telegram::envelope::MessageContent as C;
    match content {
        C::Text(text) => Some((
            crate::composer::entities_to_markup(&text.text, &text.entities),
            false,
        )),
        C::Photo(photo) => Some((photo.caption.clone(), true)),
        C::Video(video) => Some((video.caption.clone(), true)),
        C::Document(document) => Some((document.caption.clone(), true)),
        C::Audio(audio) => Some((audio.caption.clone(), true)),
        C::Animation(animation) => Some((animation.caption.clone(), true)),
        C::VoiceNote(note) => Some((note.caption.clone(), true)),
        _ => None,
    }
}
