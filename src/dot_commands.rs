//! Dot commands typed in the composer (mokaGram `commands.*`): a draft
//! like `.mute 2h` or `.ban` (as a reply) runs an action instead of going
//! out as a message. Only known names count, so "..." or ".net" still send.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CommandPrefs {
    pub enabled: bool,
}

impl Default for CommandPrefs {
    fn default() -> Self {
        Self { enabled: true }
    }
}

static ENABLED: AtomicBool = AtomicBool::new(true);

pub fn apply(prefs: CommandPrefs) {
    ENABLED.store(prefs.enabled, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DotCommand {
    /// Seconds; `None` is forever.
    Mute(Option<i32>),
    Unmute,
    Ban,
    Unban,
    Kick,
    /// With a reply: that message. Without: your last `n` messages here.
    Del(usize),
    Pin,
    Unpin,
    Id,
    Save,
    Calc(String),
}

/// The command in `text`, if it is one.
pub fn parse(text: &str) -> Option<DotCommand> {
    let text = text.trim();
    let rest = text.strip_prefix('.')?;
    let (name, arg) = match rest.split_once(char::is_whitespace) {
        Some((name, arg)) => (name, arg.trim()),
        None => (rest, ""),
    };
    let none = arg.is_empty();
    Some(match name.to_lowercase().as_str() {
        "mute" if none => DotCommand::Mute(None),
        "mute" => DotCommand::Mute(Some(duration(arg)?)),
        "unmute" if none => DotCommand::Unmute,
        "ban" if none => DotCommand::Ban,
        "unban" if none => DotCommand::Unban,
        "kick" if none => DotCommand::Kick,
        "del" if none => DotCommand::Del(1),
        "del" => DotCommand::Del(
            arg.parse::<usize>()
                .ok()
                .filter(|n| (1..=100).contains(n))?,
        ),
        "pin" if none => DotCommand::Pin,
        "unpin" if none => DotCommand::Unpin,
        "id" if none => DotCommand::Id,
        "save" if none => DotCommand::Save,
        "calc" if !none => DotCommand::Calc(arg.to_string()),
        _ => return None,
    })
}

/// `30s`, `30m`, `2h`, `1d`, `1w`; a bare number is minutes.
fn duration(arg: &str) -> Option<i32> {
    let (digits, unit) = match arg.find(|c: char| !c.is_ascii_digit()) {
        Some(at) => arg.split_at(at),
        None => (arg, "m"),
    };
    let n: i64 = digits.parse().ok().filter(|n| *n > 0)?;
    let scale = match unit {
        "s" | "с" => 1,
        "m" | "м" => 60,
        "h" | "ч" => 3600,
        "d" | "д" => 86_400,
        "w" | "н" => 7 * 86_400,
        _ => return None,
    };
    i32::try_from(n.checked_mul(scale)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_commands_parse_and_the_rest_send() {
        assert_eq!(parse(".mute"), Some(DotCommand::Mute(None)));
        assert_eq!(parse(".mute 2h"), Some(DotCommand::Mute(Some(7200))));
        assert_eq!(parse(".MUTE 30"), Some(DotCommand::Mute(Some(1800))));
        assert_eq!(parse(" .del 5 "), Some(DotCommand::Del(5)));
        assert_eq!(parse(".calc 2+2"), Some(DotCommand::Calc("2+2".into())));
        assert_eq!(parse(".ban"), Some(DotCommand::Ban));
        for text in [
            "...",
            ".net is nice",
            ".mute soon",
            ".del 0",
            ".calc",
            "mute",
            ".ban him",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
    }
}
