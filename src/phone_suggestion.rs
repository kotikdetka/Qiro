//! The "Is this still your number?" prompt (tdesktop `settings_main.cpp`,
//! `SetupValidatePhoneNumberSuggestion`). TDLib raises it with
//! `updateSuggestedActions(suggestedActionCheckPhoneNumber)`; "Yes" sends
//! `hideSuggestedAction`, "No" explains where to change the number (the
//! official app on the phone: TDLib offers no way to change it from here).
#![deny(clippy::indexing_slicing)]

/// tdesktop `lng_settings_suggestion_phone_number_about_link`.
pub const LEARN_MORE_URL: &str =
    "https://telegram.org/faq#q-i-have-a-new-phone-number-what-do-i-do";

/// tdesktop `lng_settings_suggestion_phone_number_about`, without the link.
pub fn about() -> &'static str {
    tr(keys::Q_CHATLIST_SUGGESTION_PHONE_ABOUT)
}

/// tdesktop `lng_settings_suggestion_phone_number_change`.
pub fn change_note() -> &'static str {
    tr(keys::Q_CORE_CHANGE_NOTE)
}

/// `lng_settings_suggestion_phone_number_title` for a formatted number.
pub fn title(formatted_phone: &str) -> String {
    tr_with(
        keys::Q_CORE_IS_STILL_YOUR_NUMBER,
        &[(
            "trim_start_matches",
            formatted_phone.trim_start_matches('+'),
        )],
    )
}

use crate::lang::{keys, tr, tr_with};
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_adds_one_plus() {
        assert_eq!(
            title("+1 555 010 1031"),
            "Is +1 555 010 1031 still your number?"
        );
        assert_eq!(title("15550101031"), "Is +15550101031 still your number?");
    }

    #[test]
    fn hide_request_names_the_phone_action() {
        let json = crate::telegram::requests_privacy::hide_suggested_action(
            crate::ids::RequestId(3),
            &crate::chatlist_suggestions::SuggestionFacts::default()
                .object(crate::chatlist_suggestions::ACTION_PHONE),
        );
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["@type"], "hideSuggestedAction");
        assert_eq!(v["action"]["@type"], "suggestedActionCheckPhoneNumber");
    }
}
