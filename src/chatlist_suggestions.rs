//! The suggestions block above the chat list (pure, no UI).
//!
//! Telegram Desktop shows one suggestion at a time on top of the chat list
//! (`dialogs/dialogs_top_bar_suggestion.cpp`, `dialogs/suggestions/*`): a
//! contact's birthday, "Add your birthday", "Add your photo", "Is {phone}
//! still your number?", the password check, or a Premium offer, each with
//! a dismiss cross. TDLib reports the account-level ones as suggested
//! actions (`updateSuggestedActions`) and the birthdays as
//! `updateContactCloseBirthdays` (yesterday, today and tomorrow).
#![deny(clippy::indexing_slicing)]

use crate::ids::RequestId;
use crate::lang::{keys, tr, tr_with, trn, trn_with};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const ACTION_BIRTHDATE: &str = "suggestedActionSetBirthdate";
pub const ACTION_PHOTO: &str = "suggestedActionSetProfilePhoto";
pub const ACTION_PHONE: &str = "suggestedActionCheckPhoneNumber";
pub const ACTION_PASSWORD: &str = "suggestedActionCheckPassword";
pub const ACTION_LOGIN_EMAIL: &str = "suggestedActionSetLoginEmailAddress";
pub const ACTION_PREMIUM: &str = "suggestedActionUpgradePremium";
pub const ACTION_PREMIUM_ANNUAL: &str = "suggestedActionSubscribeToAnnualPremium";
pub const ACTION_PREMIUM_RESTORE: &str = "suggestedActionRestorePremium";
pub const ACTION_PREMIUM_EXTEND: &str = "suggestedActionExtendPremium";
pub const ACTION_STARS: &str = "suggestedActionExtendStarSubscriptions";
pub const ACTION_CUSTOM: &str = "suggestedActionCustom";

/// The Premium offers, the first one offered shows (tdesktop
/// `CurrentPremiumKey`).
const PREMIUM_OFFERS: [&str; 3] = [
    ACTION_PREMIUM_ANNUAL,
    ACTION_PREMIUM_RESTORE,
    ACTION_PREMIUM,
];

/// One entry of `updateContactCloseBirthdays`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloseBirthday {
    pub user_id: i64,
    pub day: u8,
    pub month: u8,
    pub year: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Suggestion {
    /// Contacts whose birthday is today (user ids).
    Birthdays(Vec<i64>),
    SetBirthdate,
    SetProfilePhoto,
    CheckPhone,
    CheckPassword,
    /// The account needs a login email; Telegram decides whether the user
    /// may put it off.
    LoginEmail {
        can_hide: bool,
    },
    /// One of [`PREMIUM_OFFERS`] with the yearly plan's discount.
    PremiumOffer {
        action: &'static str,
        discount: i64,
    },
    /// The Premium subscription ends soon; `url` manages it.
    PremiumExpiring {
        url: String,
    },
    /// `missing` Stars are needed to keep the subscriptions to `chats`.
    LowStars {
        missing: i64,
        chats: String,
    },
    /// A notice of Telegram's own (`suggestedActionCustom`).
    Custom {
        title: String,
        about: String,
        url: String,
    },
}

/// What the paid suggestions need to know about the account.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PaidFacts {
    /// tdesktop `Session::premiumCanBuy`.
    pub can_buy: bool,
    pub is_premium: bool,
    /// The yearly plan's discount, once `premiumState` answered.
    pub yearly_discount: Option<i64>,
    /// Stars to buy for the subscriptions that end soon, and their chats.
    pub low_stars: Option<(i64, String)>,
}

/// The "Is +X still your number?" suggestion (`suggestedActionCheckPhoneNumber`)
/// with where its prompt stands. The stage is the action itself: when TDLib
/// removes it the prompt is gone, and when it comes back it asks again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PhoneSuggestion {
    /// TDLib does not offer it.
    #[default]
    Absent,
    /// Offered, the question shows.
    Offered,
    /// "No" was answered: the note about changing the number shows.
    NotMine,
}

/// The birthday suggestion's card. Hiding it is optimistic: it goes at
/// once and comes back only if the server refuses that very request.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BirthdayCard {
    #[default]
    Shown,
    /// `hideContactCloseBirthdays` is out under this request.
    Hiding { request: RequestId },
    /// The server took it; a fresh list from TDLib shows the card again.
    Hidden,
}

/// What the account knows right now.
#[derive(Debug, Clone, Default)]
pub struct SuggestionFacts {
    /// The offered actions, except the phone check (see `phone`).
    pub actions: BTreeSet<String>,
    /// The last object TDLib sent for an action: hiding one that has
    /// fields sends them back.
    pub objects: BTreeMap<String, Value>,
    pub phone: PhoneSuggestion,
    pub close_birthdays: Vec<CloseBirthday>,
    /// The user dismissed the birthday suggestion (`hideContactCloseBirthdays`).
    pub birthday_card: BirthdayCard,
}

impl SuggestionFacts {
    /// TDLib offers `name`. A phone suggestion that comes back starts at
    /// the question, not at an old answer; one already offered keeps it.
    pub fn add_action(&mut self, name: &str) {
        if name == ACTION_PHONE {
            if self.phone == PhoneSuggestion::Absent {
                self.phone = PhoneSuggestion::Offered;
            }
        } else {
            self.actions.insert(name.to_string());
        }
    }

    /// TDLib offers `action`, given as its whole object.
    pub fn offer(&mut self, action: &Value) {
        if let Some(name) = action.get("@type").and_then(Value::as_str) {
            self.objects.insert(name.to_string(), action.clone());
            self.add_action(name);
        }
    }

    /// The `SuggestedAction` object of `name`.
    pub fn object(&self, name: &str) -> Value {
        self.objects
            .get(name)
            .cloned()
            .unwrap_or_else(|| json!({ "@type": name }))
    }

    fn field(&self, name: &str, path: &str) -> String {
        self.objects
            .get(name)
            .and_then(|action| action.pointer(path))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    }

    /// `name` is gone (answered, hidden, or removed by TDLib).
    pub fn remove_action(&mut self, name: &str) {
        if name == ACTION_PHONE {
            self.phone = PhoneSuggestion::Absent;
        } else {
            self.actions.remove(name);
        }
    }

    /// Whether TDLib offers `name`.
    pub fn has_action(&self, name: &str) -> bool {
        if name == ACTION_PHONE {
            self.phone != PhoneSuggestion::Absent
        } else {
            self.actions.contains(name)
        }
    }

    /// "No" was pressed on the phone question.
    pub fn answer_phone_no(&mut self) {
        if self.phone == PhoneSuggestion::Offered {
            self.phone = PhoneSuggestion::NotMine;
        }
    }

    /// The birthday card was dismissed; `request` hides it on the server.
    pub fn hide_birthdays(&mut self, request: RequestId) {
        self.birthday_card = BirthdayCard::Hiding { request };
    }

    /// The server took `request`.
    pub fn birthdays_hidden_by(&mut self, request: RequestId) {
        if self.birthday_card == (BirthdayCard::Hiding { request }) {
            self.birthday_card = BirthdayCard::Hidden;
        }
    }

    /// `request` failed: the card returns, but only for the request that
    /// hid it.
    pub fn birthdays_hide_failed(&mut self, request: RequestId) -> bool {
        let matched = self.birthday_card == (BirthdayCard::Hiding { request });
        if matched {
            self.birthday_card = BirthdayCard::Shown;
        }
        matched
    }

    /// A fresh list from TDLib shows the card again once the server took
    /// the hide. A hide still on its way (`Hiding`) stays: the list cannot
    /// undo it, and the answer must still find its request.
    pub fn show_birthdays(&mut self) {
        if !matches!(self.birthday_card, BirthdayCard::Hiding { .. }) {
            self.birthday_card = BirthdayCard::Shown;
        }
    }

    /// The card is dismissed (or being dismissed).
    pub fn birthdays_hidden(&self) -> bool {
        self.birthday_card != BirthdayCard::Shown
    }
}

/// Contacts whose birthday falls on `month`/`day`.
pub fn today_birthdays(list: &[CloseBirthday], month: u8, day: u8) -> Vec<i64> {
    list.iter()
        .filter(|b| b.month == month && b.day == day)
        .map(|b| b.user_id)
        .collect()
}

/// The suggestion to show, if any. The account-safety ones come first,
/// then tdesktop's order (`Dialogs::TopBarSuggestions::Priority`):
/// Telegram's notice, ending Premium, Stars, birthdays, the birthday
/// nudge, the Premium offer and the photo nudge. Birthdays suggest a gift,
/// so they need `can_buy`.
pub fn pick(facts: &SuggestionFacts, month: u8, day: u8, paid: &PaidFacts) -> Option<Suggestion> {
    let has = |name: &str| facts.has_action(name);
    if has(ACTION_LOGIN_EMAIL) {
        return Some(Suggestion::LoginEmail {
            can_hide: facts
                .object(ACTION_LOGIN_EMAIL)
                .get("can_be_hidden")
                .and_then(Value::as_bool)
                .unwrap_or_default(),
        });
    }
    if has(ACTION_PHONE) {
        return Some(Suggestion::CheckPhone);
    }
    if has(ACTION_PASSWORD) {
        return Some(Suggestion::CheckPassword);
    }
    if has(ACTION_CUSTOM) {
        return Some(Suggestion::Custom {
            title: facts.field(ACTION_CUSTOM, "/title/text"),
            about: facts.field(ACTION_CUSTOM, "/description/text"),
            url: facts.field(ACTION_CUSTOM, "/url"),
        });
    }
    if paid.can_buy && has(ACTION_PREMIUM_EXTEND) {
        return Some(Suggestion::PremiumExpiring {
            url: facts.field(ACTION_PREMIUM_EXTEND, "/manage_premium_subscription_url"),
        });
    }
    if paid.can_buy
        && has(ACTION_STARS)
        && let Some((missing, chats)) = paid.low_stars.clone()
    {
        return Some(Suggestion::LowStars { missing, chats });
    }
    if paid.can_buy && !facts.birthdays_hidden() {
        let today = today_birthdays(&facts.close_birthdays, month, day);
        if !today.is_empty() {
            return Some(Suggestion::Birthdays(today));
        }
    }
    if has(ACTION_BIRTHDATE) {
        return Some(Suggestion::SetBirthdate);
    }
    if paid.can_buy
        && !paid.is_premium
        && let Some(discount) = paid.yearly_discount
        && let Some(action) = PREMIUM_OFFERS.into_iter().find(|action| has(action))
    {
        return Some(Suggestion::PremiumOffer { action, discount });
    }
    has(ACTION_PHOTO).then_some(Suggestion::SetProfilePhoto)
}

/// Title and subtitle (tdesktop `lng_dialogs_suggestions_*` and
/// `lng_settings_suggestion_*`). `names` are the birthday contacts' names,
/// `phone` is the account's number.
pub fn copy(suggestion: &Suggestion, names: &[String], phone: &str) -> (String, String) {
    match suggestion {
        Suggestion::Birthdays(ids) if ids.len() == 1 => (
            tr_with(
                keys::Q_CHATLIST_BIRTHDAY_ONE,
                &[(
                    "name",
                    names
                        .first()
                        .map_or(tr(keys::Q_CORE_A_CONTACT), String::as_str),
                )],
            ),
            tr(keys::Q_CHATLIST_SEND_GIFT).into(),
        ),
        Suggestion::Birthdays(ids) => (
            trn(keys::Q_CHATLIST_BIRTHDAY_MANY, ids.len()),
            tr(keys::Q_CHATLIST_SEND_GIFT).into(),
        ),
        Suggestion::SetBirthdate => (
            tr(keys::Q_CHATLIST_SUGGESTION_BIRTHDAY_TITLE).into(),
            tr(keys::Q_CHATLIST_SUGGESTION_BIRTHDAY_ABOUT).into(),
        ),
        Suggestion::SetProfilePhoto => (
            tr(keys::Q_CHATLIST_SUGGESTION_PHOTO_TITLE).into(),
            tr(keys::Q_CHATLIST_SUGGESTION_PHOTO_ABOUT).into(),
        ),
        Suggestion::CheckPhone => (
            tr_with(
                keys::Q_CHATLIST_SUGGESTION_PHONE_TITLE,
                &[("phone", phone.trim_start_matches('+'))],
            ),
            tr(keys::Q_CHATLIST_SUGGESTION_PHONE_ABOUT).into(),
        ),
        Suggestion::CheckPassword => (
            tr(keys::Q_CHATLIST_SUGGESTION_PASSWORD_TITLE).into(),
            tr(keys::Q_CHATLIST_SUGGESTION_PASSWORD_ABOUT).into(),
        ),
        Suggestion::LoginEmail { .. } => (
            tr(keys::SETTINGS_CLOUD_LOGIN_EMAIL_PLACEHOLDER).into(),
            tr(keys::SETTINGS_CLOUD_LOGIN_EMAIL_ABOUT).into(),
        ),
        Suggestion::PremiumOffer { action, discount } => {
            let (title, about) = match *action {
                ACTION_PREMIUM_ANNUAL => (
                    keys::DIALOGS_SUGGESTIONS_PREMIUM_ANNUAL_TITLE,
                    keys::DIALOGS_SUGGESTIONS_PREMIUM_ANNUAL_ABOUT,
                ),
                ACTION_PREMIUM_RESTORE => (
                    keys::DIALOGS_SUGGESTIONS_PREMIUM_RESTORE_TITLE,
                    keys::DIALOGS_SUGGESTIONS_PREMIUM_RESTORE_ABOUT,
                ),
                _ => (
                    keys::DIALOGS_SUGGESTIONS_PREMIUM_UPGRADE_TITLE,
                    keys::DIALOGS_SUGGESTIONS_PREMIUM_UPGRADE_ABOUT,
                ),
            };
            let discount = format!("{discount}%");
            (tr_with(title, &[("text", &discount)]), tr(about).into())
        }
        Suggestion::PremiumExpiring { .. } => (
            tr(keys::DIALOGS_SUGGESTIONS_PREMIUM_GRACE_TITLE).into(),
            tr(keys::DIALOGS_SUGGESTIONS_PREMIUM_GRACE_ABOUT).into(),
        ),
        Suggestion::LowStars { missing, chats } => (
            trn_with(
                keys::DIALOGS_SUGGESTIONS_CREDITS_SUB_LOW_TITLE,
                *missing,
                &[("emoji", "⭐"), ("channels", chats)],
            ),
            tr(keys::DIALOGS_SUGGESTIONS_CREDITS_SUB_LOW_ABOUT).into(),
        ),
        Suggestion::Custom { title, about, .. } => (title.clone(), about.clone()),
    }
}

/// The `SuggestedAction` constructor that dismisses the suggestion; `None`
/// for birthdays, which have their own request.
pub fn dismiss_action(suggestion: &Suggestion) -> Option<&'static str> {
    match suggestion {
        Suggestion::Birthdays(_) => None,
        Suggestion::SetBirthdate => Some(ACTION_BIRTHDATE),
        Suggestion::SetProfilePhoto => Some(ACTION_PHOTO),
        Suggestion::CheckPhone => Some(ACTION_PHONE),
        Suggestion::CheckPassword => Some(ACTION_PASSWORD),
        Suggestion::LoginEmail { .. } => Some(ACTION_LOGIN_EMAIL),
        Suggestion::PremiumOffer { action, .. } => Some(action),
        Suggestion::PremiumExpiring { .. } => Some(ACTION_PREMIUM_EXTEND),
        Suggestion::LowStars { .. } => Some(ACTION_STARS),
        Suggestion::Custom { .. } => Some(ACTION_CUSTOM),
    }
}

/// Label of a birthday in the contacts list: Yesterday / Today / Tomorrow
/// relative to `month`/`day`, else the date.
pub fn birthday_label(b: &CloseBirthday, month: u8, day: u8) -> String {
    const MONTHS: [crate::lang::Key; 12] = [
        keys::MONTH_DAY1,
        keys::MONTH_DAY2,
        keys::MONTH_DAY3,
        keys::MONTH_DAY4,
        keys::MONTH_DAY5,
        keys::MONTH_DAY6,
        keys::MONTH_DAY7,
        keys::MONTH_DAY8,
        keys::MONTH_DAY9,
        keys::MONTH_DAY10,
        keys::MONTH_DAY11,
        keys::MONTH_DAY12,
    ];
    if b.month == month && b.day == day {
        return tr(keys::Q_CHATLIST_TODAY).into();
    }
    // Month edges: the day after the 28th-31st is the 1st of the next
    // month, so compare by shape instead of arithmetic.
    let tomorrow = day_after(month, day);
    let yesterday = day_before(month, day);
    if (b.month, b.day) == tomorrow {
        tr(keys::Q_CHATLIST_TOMORROW).into()
    } else if (b.month, b.day) == yesterday {
        tr(keys::Q_CHATLIST_YESTERDAY).into()
    } else {
        let name = MONTHS
            .get(usize::from(b.month.clamp(1, 12)) - 1)
            .copied()
            .map(tr)
            .unwrap_or_default();
        let day = b.day.to_string();
        tr_with(keys::MONTH_DAY, &[("month", name), ("day", &day)])
    }
}

const DAYS_IN_MONTH: [u8; 12] = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// Days in `month` (1 to 12, clamped), February counted as 29.
fn days_in(month: u8) -> u8 {
    DAYS_IN_MONTH
        .get(usize::from(month.clamp(1, 12)) - 1)
        .copied()
        .unwrap_or(31)
}

pub(crate) fn day_after(month: u8, day: u8) -> (u8, u8) {
    let last = days_in(month);
    if day < last {
        (month, day + 1)
    } else {
        (month % 12 + 1, 1)
    }
}

pub(crate) fn day_before(month: u8, day: u8) -> (u8, u8) {
    if day > 1 {
        (month, day - 1)
    } else {
        let prev = if month <= 1 { 12 } else { month - 1 };
        (prev, days_in(prev))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(actions: &[&str], birthdays: &[(i64, u8, u8)], hidden: bool) -> SuggestionFacts {
        let mut f = SuggestionFacts::default();
        for action in actions {
            f.add_action(action);
        }
        f.close_birthdays = birthdays
            .iter()
            .map(|&(user_id, month, day)| CloseBirthday {
                user_id,
                day,
                month,
                year: None,
            })
            .collect();
        f.birthday_card = if hidden {
            BirthdayCard::Hidden
        } else {
            BirthdayCard::Shown
        };
        f
    }

    #[test]
    fn a_login_email_comes_first_and_hides_only_when_telegram_lets_it() {
        let mut f = facts(&[ACTION_PHONE, ACTION_PASSWORD], &[], false);
        for can_hide in [false, true] {
            f.offer(&json!({"@type": ACTION_LOGIN_EMAIL, "can_be_hidden": can_hide}));
            assert_eq!(
                pick(&f, 1, 1, &PaidFacts::default()),
                Some(Suggestion::LoginEmail { can_hide })
            );
        }
        f.remove_action(ACTION_LOGIN_EMAIL);
        assert_eq!(
            pick(&f, 1, 1, &PaidFacts::default()),
            Some(Suggestion::CheckPhone)
        );
    }

    #[test]
    fn the_phone_prompt_asks_again_when_its_suggestion_comes_back() {
        let mut f = SuggestionFacts::default();
        assert!(!f.has_action(ACTION_PHONE));
        f.answer_phone_no();
        assert_eq!(f.phone, PhoneSuggestion::Absent, "nothing to answer");
        f.add_action(ACTION_PHONE);
        assert_eq!(f.phone, PhoneSuggestion::Offered);
        f.answer_phone_no();
        assert_eq!(f.phone, PhoneSuggestion::NotMine);
        f.remove_action(ACTION_PHONE);
        assert!(!f.has_action(ACTION_PHONE));
        f.add_action(ACTION_PHONE);
        assert_eq!(f.phone, PhoneSuggestion::Offered);
        f.answer_phone_no();
        f.add_action(ACTION_PHONE);
        assert_eq!(f.phone, PhoneSuggestion::NotMine, "already offered");
        f.add_action(ACTION_PASSWORD);
        assert_eq!(f.phone, PhoneSuggestion::NotMine, "other actions leave it");
    }

    #[test]
    fn nothing_to_suggest() {
        assert_eq!(pick(&facts(&[], &[], false), 3, 14, &yes()), None);
        // Another action TDLib knows but the block does not show.
        assert_eq!(
            pick(
                &facts(&["suggestedActionSetPassword"], &[], false),
                3,
                14,
                &yes()
            ),
            None
        );
    }

    #[test]
    fn safety_checks_outrank_everything() {
        let f = facts(
            &[ACTION_PHOTO, ACTION_PASSWORD, ACTION_PHONE],
            &[(5, 3, 14)],
            false,
        );
        assert_eq!(pick(&f, 3, 14, &yes()), Some(Suggestion::CheckPhone));
        let f = facts(&[ACTION_PHOTO, ACTION_PASSWORD], &[(5, 3, 14)], false);
        assert_eq!(pick(&f, 3, 14, &yes()), Some(Suggestion::CheckPassword));
    }

    #[test]
    fn a_fresh_list_does_not_undo_a_hide_on_its_way() {
        let mut f = facts(&[], &[(1, 5, 5)], false);
        f.hide_birthdays(RequestId(4));
        f.show_birthdays();
        assert_eq!(
            f.birthday_card,
            BirthdayCard::Hiding {
                request: RequestId(4)
            }
        );
        assert!(f.birthdays_hidden());
        f.birthdays_hidden_by(RequestId(4));
        assert_eq!(f.birthday_card, BirthdayCard::Hidden);
        f.show_birthdays();
        assert_eq!(
            f.birthday_card,
            BirthdayCard::Shown,
            "a fresh list re-enables it"
        );
        f.hide_birthdays(RequestId(5));
        f.show_birthdays();
        assert!(
            f.birthdays_hide_failed(RequestId(5)),
            "the error still matches"
        );
    }

    #[test]
    fn only_todays_birthdays_count_and_can_be_hidden() {
        let f = facts(
            &[ACTION_PHOTO],
            &[(5, 3, 13), (6, 3, 14), (7, 3, 14)],
            false,
        );
        assert_eq!(
            pick(&f, 3, 14, &yes()),
            Some(Suggestion::Birthdays(vec![6, 7]))
        );
        let hidden = facts(&[ACTION_PHOTO], &[(6, 3, 14)], true);
        assert_eq!(
            pick(&hidden, 3, 14, &yes()),
            Some(Suggestion::SetProfilePhoto)
        );
        let tomorrow_only = facts(&[], &[(6, 3, 15)], false);
        assert_eq!(pick(&tomorrow_only, 3, 14, &yes()), None);
        // No gift can be bought here: the birthday card would offer one.
        assert_eq!(
            pick(&f, 3, 14, &PaidFacts::default()),
            Some(Suggestion::SetProfilePhoto)
        );
    }

    #[test]
    fn paid_suggestions_follow_telegram_order() {
        let paid = PaidFacts {
            can_buy: true,
            is_premium: false,
            yearly_discount: Some(40),
            low_stars: Some((25, "Ada".into())),
        };
        let mut f = facts(
            &[
                ACTION_PREMIUM,
                ACTION_PREMIUM_ANNUAL,
                ACTION_PHOTO,
                ACTION_BIRTHDATE,
                ACTION_STARS,
                ACTION_PREMIUM_EXTEND,
            ],
            &[],
            false,
        );
        f.offer(&json!({"@type": ACTION_CUSTOM, "name": "X",
            "title": {"text": "Hello"}, "description": {"text": "World"},
            "url": "https://t.me/x"}));
        let mut order = Vec::new();
        while let Some(next) = pick(&f, 1, 1, &paid) {
            let action = dismiss_action(&next).unwrap();
            f.remove_action(action);
            order.push(action);
        }
        assert_eq!(
            order,
            [
                ACTION_CUSTOM,
                ACTION_PREMIUM_EXTEND,
                ACTION_STARS,
                ACTION_BIRTHDATE,
                ACTION_PREMIUM_ANNUAL,
                ACTION_PREMIUM,
                ACTION_PHOTO,
            ]
        );
        // Hiding a notice sends back the object TDLib gave.
        assert_eq!(f.object(ACTION_CUSTOM)["name"], "X");
        // The offer waits for the discount and is not for Premium accounts.
        let f = facts(&[ACTION_PREMIUM], &[], false);
        assert_eq!(pick(&f, 1, 1, &yes()), None);
        let premium = PaidFacts {
            is_premium: true,
            ..paid
        };
        assert_eq!(pick(&f, 1, 1, &premium), None);
    }

    fn yes() -> PaidFacts {
        PaidFacts {
            can_buy: true,
            ..PaidFacts::default()
        }
    }

    #[test]
    fn copy_names_the_contact_or_counts_them() {
        let one = copy(&Suggestion::Birthdays(vec![1]), &["Ada".into()], "");
        assert_eq!(one.0, "It’s Ada's birthday today! 🎂");
        let many = copy(&Suggestion::Birthdays(vec![1, 2, 3]), &[], "");
        assert_eq!(many.0, "3 contacts have birthdays today! 🎂");
        let phone = copy(&Suggestion::CheckPhone, &[], "15550100");
        assert_eq!(phone.0, "Is +15550100 still your number?");
        let plus = copy(&Suggestion::CheckPhone, &[], "+15550100");
        assert_eq!(plus.0, "Is +15550100 still your number?");
    }

    #[test]
    fn dismissals_name_the_action() {
        assert_eq!(dismiss_action(&Suggestion::Birthdays(vec![1])), None);
        assert_eq!(
            dismiss_action(&Suggestion::SetProfilePhoto),
            Some(ACTION_PHOTO)
        );
        assert_eq!(dismiss_action(&Suggestion::CheckPhone), Some(ACTION_PHONE));
    }

    #[test]
    fn birthday_labels_wrap_month_edges() {
        let b = |month, day| CloseBirthday {
            user_id: 1,
            day,
            month,
            year: None,
        };
        assert_eq!(birthday_label(&b(3, 14), 3, 14), "Today");
        assert_eq!(birthday_label(&b(3, 15), 3, 14), "Tomorrow");
        assert_eq!(birthday_label(&b(3, 13), 3, 14), "Yesterday");
        assert_eq!(birthday_label(&b(1, 1), 12, 31), "Tomorrow");
        assert_eq!(birthday_label(&b(12, 31), 1, 1), "Yesterday");
        assert_eq!(birthday_label(&b(3, 1), 2, 29), "Tomorrow");
        assert_eq!(birthday_label(&b(7, 4), 3, 14), "July 4");
    }
}
