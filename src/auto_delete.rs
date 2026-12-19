//! Auto-delete timers for regular chats and groups, and the default timer
//! for new chats. tdesktop `menu/menu_ttl.cpp` (`TTLBox`): the header
//! menu's "Auto-Delete" item opens a picker over a fixed list of periods
//! (1-6 days, 1-3 weeks, 1-6 months of 31 days, 1 year) with a Disable
//! button when a timer is set. TDLib wants a multiple of 86400 seconds up
//! to a year for non-secret chats (`setChatMessageAutoDeleteTime`,
//! `setDefaultMessageAutoDeleteTime`).
#![deny(clippy::indexing_slicing)]

use crate::telegram::envelope::ChatKind;

const DAY: i32 = 86_400;

/// tdesktop's `ttls` list in `TTLBox`.
pub const TTL_CHOICES: [i32; 16] = [
    DAY,
    DAY * 2,
    DAY * 3,
    DAY * 4,
    DAY * 5,
    DAY * 6,
    DAY * 7,
    DAY * 7 * 2,
    DAY * 7 * 3,
    DAY * 31,
    DAY * 31 * 2,
    DAY * 31 * 3,
    DAY * 31 * 4,
    DAY * 31 * 5,
    DAY * 31 * 6,
    DAY * 365,
];

/// Whether `secs` is a value TDLib accepts for a non-secret chat.
pub fn is_valid_regular_ttl(secs: i32) -> bool {
    secs == 0 || (secs > 0 && secs % DAY == 0 && secs <= 365 * DAY)
}

/// `Ui::FormatTTL`: "1 day", "5 days", "2 weeks", "3 months", "1 year".
pub fn format_ttl(secs: i32) -> String {
    use crate::lang::{keys, tr, trn};
    if secs <= 0 {
        return tr(keys::SETTINGS_TTL_AFTER_OFF).to_string();
    }
    if secs % (DAY * 365) == 0 {
        trn(keys::YEARS, secs / (DAY * 365))
    } else if secs % (DAY * 31) == 0 {
        trn(keys::MONTHS, secs / (DAY * 31))
    } else if secs % (DAY * 7) == 0 {
        trn(keys::WEEKS, secs / (DAY * 7))
    } else if secs % DAY == 0 {
        trn(keys::DAYS, secs / DAY)
    } else if secs % 3600 == 0 {
        trn(keys::HOURS, secs / 3600)
    } else {
        trn(keys::MINUTES, secs / 60)
    }
}

/// The picker position nearest to `secs` (`TimePickerBox` start index). A
/// value outside the list, or none (`0`), lands on the closest choice, the
/// later one on a tie.
pub fn nearest_choice_index(secs: i32) -> usize {
    let mut best = (0, i64::MAX);
    for (index, choice) in TTL_CHOICES.iter().enumerate() {
        let distance = (i64::from(*choice) - i64::from(secs)).abs();
        if distance <= best.1 {
            best = (index, distance);
        }
    }
    best.0
}

/// Facts about the chat needed to decide whether the user can edit its
/// timer.
#[derive(Debug, Clone, Copy)]
pub struct TtlFacts<'a> {
    pub kind: &'a ChatKind,
    /// Creator, or administrator with `can_change_info` (supergroups and
    /// channels).
    pub can_change_info: bool,
}

/// tdesktop shows the "Auto-Delete" item in private chats, basic groups
/// and (for admins who can change info) supergroups and channels. Basic
/// group rights are not tracked client-side, so TDLib's answer is the
/// authority there. Secret chats have their own self-destruct picker.
pub fn can_edit_regular_ttl(facts: TtlFacts<'_>) -> bool {
    match facts.kind {
        ChatKind::Private { .. } | ChatKind::BasicGroup { .. } => true,
        ChatKind::Supergroup { .. } => facts.can_change_info,
        ChatKind::Secret { .. } | ChatKind::Unknown => false,
    }
}

/// tdesktop's about line under the picker (`lng_ttl_edit_about*`).
pub fn about_line(kind: &ChatKind) -> &'static str {
    use crate::lang::{keys, tr};
    match kind {
        ChatKind::Private { .. } => tr(keys::Q_LIMITS_TTL_ABOUT_USER),
        ChatKind::Supergroup {
            is_channel: true, ..
        } => tr(keys::Q_LIMITS_TTL_ABOUT_CHANNEL),
        _ => tr(keys::Q_LIMITS_TTL_ABOUT_GROUP),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UserId;

    #[test]
    fn choices_are_valid_and_sorted() {
        for pair in TTL_CHOICES.windows(2) {
            assert!(pair[0] < pair[1]);
        }
        for secs in TTL_CHOICES {
            assert!(is_valid_regular_ttl(secs), "{secs}");
        }
        assert!(!is_valid_regular_ttl(3600));
        assert!(!is_valid_regular_ttl(-86_400));
        assert!(!is_valid_regular_ttl(366 * 86_400));
        assert!(is_valid_regular_ttl(0));
    }

    #[test]
    fn labels_match_tdesktop_format_ttl() {
        assert_eq!(format_ttl(0), "Off");
        assert_eq!(format_ttl(86_400), "1 day");
        assert_eq!(format_ttl(86_400 * 5), "5 days");
        assert_eq!(format_ttl(86_400 * 7), "1 week");
        assert_eq!(format_ttl(86_400 * 14), "2 weeks");
        assert_eq!(format_ttl(86_400 * 31), "1 month");
        assert_eq!(format_ttl(86_400 * 93), "3 months");
        assert_eq!(format_ttl(86_400 * 365), "1 year");
    }

    #[test]
    fn the_picker_starts_on_the_nearest_choice() {
        assert_eq!(nearest_choice_index(0), 0);
        assert_eq!(nearest_choice_index(DAY * 3), 2);
        assert_eq!(nearest_choice_index(DAY * 365), TTL_CHOICES.len() - 1);
        assert_eq!(nearest_choice_index(DAY * 400), TTL_CHOICES.len() - 1);
        // 10 days (set elsewhere) is closer to 1 week than to 2 weeks.
        assert_eq!(
            TTL_CHOICES.get(nearest_choice_index(DAY * 10)),
            Some(&(DAY * 7))
        );
        for (index, choice) in TTL_CHOICES.iter().enumerate() {
            assert_eq!(nearest_choice_index(*choice), index);
        }
    }

    #[test]
    fn who_can_edit() {
        let private = ChatKind::Private { user_id: UserId(1) };
        let group = ChatKind::BasicGroup { basic_group_id: 2 };
        let channel = ChatKind::Supergroup {
            supergroup_id: 3,
            is_channel: true,
        };
        let secret = ChatKind::Secret {
            secret_chat_id: 4,
            user_id: UserId(1),
        };
        let yes = |kind, can| {
            can_edit_regular_ttl(TtlFacts {
                kind,
                can_change_info: can,
            })
        };
        assert!(yes(&private, false));
        assert!(yes(&group, false));
        assert!(!yes(&channel, false));
        assert!(yes(&channel, true));
        assert!(!yes(&secret, true));
        assert!(!yes(&ChatKind::Unknown, true));
    }
}
