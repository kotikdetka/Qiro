//! Auto-delete and self-destruct timers in words.

use crate::lang::{keys, tr, tr_with, trn};

/// Compact duration for countdown labels: 45 → "45s", 90 → "2m",
/// 3600 → "1h", 90000 → "1d". Rounds up like the self-destruct badge.
pub fn format_countdown_secs(secs: u64) -> String {
    if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        format!("{}m", secs.div_ceil(60))
    } else if secs < 86400 {
        format!("{}h", secs.div_ceil(3600))
    } else {
        format!("{}d", secs.div_ceil(86400))
    }
}

/// An auto-delete or self-destruct timer in words, as Telegram's
/// `Ui::FormatTTL` writes it: "5 seconds", "1 day", "4 weeks 2 days".
pub fn format_ttl_setting(secs: i32) -> String {
    const HOUR: i32 = 3600;
    const DAY: i32 = 24 * HOUR;
    if secs <= 0 {
        return tr(keys::Q_CHAT_OFF).to_string();
    }
    let days = secs / DAY;
    match secs {
        _ if secs < HOUR && secs % 60 != 0 => trn(keys::SECONDS, secs),
        _ if secs < HOUR => trn(keys::MINUTES, secs / 60),
        _ if secs < DAY => trn(keys::HOURS, secs / HOUR),
        _ if days < 7 => trn(keys::DAYS, days),
        _ if days < 31 && days % 7 == 0 => trn(keys::WEEKS, days / 7),
        _ if days < 31 => format!(
            "{} {}",
            trn(keys::WEEKS, days / 7),
            trn(keys::DAYS, days % 7)
        ),
        _ if days <= 341 => trn(keys::MONTHS, days / 31),
        _ => trn(keys::YEARS, (days + 182) / 365),
    }
}

/// Phase B4: service-row label for `messageChatSetMessageAutoDeleteTime`
/// (schema 1.8.67, line 5387). `secret` selects the official wording:
/// "Self-destruct timer" in secret chats, "Auto-delete timer" elsewhere.
pub fn chat_ttl_service_label(secs: i32, secret: bool) -> String {
    let noun = if secret {
        tr(keys::Q_CHAT_SELF_DESTRUCT_TIMER)
    } else {
        tr(keys::Q_PREFS_AUTO_DELETE_TIMER)
    };
    if secs > 0 {
        tr_with(
            keys::Q_CORE_SET_TO,
            &[
                ("noun", noun),
                ("secs", &format_ttl_setting(secs).to_string()),
            ],
        )
    } else {
        tr_with(keys::Q_CORE_TURNED_OFF, &[("noun", noun)])
    }
}
