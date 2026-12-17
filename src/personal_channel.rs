//! The personal channel card on a profile (`userFullInfo.personal_chat_id`,
//! TDLib 1.8.68). Follows tdesktop's `makePersonalChannel`
//! (`info_profile_actions.cpp`): a "Channel" heading with a subscriber
//! chip when the channel has more than one, then the channel's photo,
//! name, last post date and the post's text. TDLib gives no post id for
//! the card, so the channel's own last message stands in. See
//! `docs/decisions/codex-personal-channel.md`.
#![deny(clippy::indexing_slicing)]

use crate::lang::{keys, trn_decimal};

/// The chip after the heading: "1,234 subscribers", none for 0 and 1
/// (tdesktop hides the count then).
pub fn subscribers_chip(subscribers: i32) -> Option<String> {
    (subscribers > 1).then(|| trn_decimal(keys::CHAT_STATUS_SUBSCRIBERS, i64::from(subscribers)))
}

/// The latest post's text on one run of lines (the card wraps it to two).
pub fn post_preview(preview: &str) -> String {
    preview.trim().replace(['\n', '\r'], " ")
}

#[cfg(test)]
mod tests {
    use crate::personal_channel::{post_preview, subscribers_chip};

    #[test]
    fn chip_shows_the_count_only_above_one() {
        assert_eq!(subscribers_chip(0), None);
        assert_eq!(subscribers_chip(1), None);
        assert_eq!(
            subscribers_chip(12_345).as_deref(),
            Some("12,345 subscribers")
        );
    }

    #[test]
    fn preview_runs_the_post_on_one_line() {
        assert_eq!(post_preview("  \n"), "");
        assert_eq!(post_preview("Hello\nworld"), "Hello world");
    }
}
