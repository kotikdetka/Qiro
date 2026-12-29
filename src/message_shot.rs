//! How a screenshot of messages looks («Скриншот сообщений»): the
//! background, the card and what is drawn over them. Kept between boxes in
//! `chat_prefs.json`; the box itself is `ui::message_shot`.
#![deny(clippy::indexing_slicing)]

use serde::{Deserialize, Serialize};

/// The ready backgrounds: from the top left corner to the bottom right.
pub const GRADIENTS: [[u32; 2]; 7] = [
    [0xf6d365, 0xfda085],
    [0x4facfe, 0x00c6fb],
    [0x0f2027, 0x2c5364],
    [0x8e2de2, 0x4a00e0],
    [0x11998e, 0x38ef7d],
    [0x232526, 0x414345],
    [0xf5f7fa, 0xc3cfe2],
];

/// The background after the ready ones: the user's own two colours.
pub const OWN: usize = GRADIENTS.len();

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShotCard {
    Dark,
    Light,
    Bare,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShotLook {
    /// Into [`GRADIENTS`]; [`OWN`] and past it, [`Self::own`].
    pub background: usize,
    pub own: [u32; 2],
    pub card: ShotCard,
    pub frame: bool,
    pub shadow: bool,
    pub caption: bool,
}

impl Default for ShotLook {
    fn default() -> Self {
        Self {
            background: 5,
            own: [0xff9a8b, 0x6a11cb],
            card: ShotCard::Dark,
            frame: false,
            shadow: false,
            caption: true,
        }
    }
}

impl ShotLook {
    pub fn colors(&self) -> [u32; 2] {
        GRADIENTS.get(self.background).copied().unwrap_or(self.own)
    }
}

/// `#rrggbb`, with or without the `#`.
pub fn parse_color(text: &str) -> Option<u32> {
    let text = text.trim();
    let hex = text.strip_prefix('#').unwrap_or(text);
    (hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(hex, 16).ok())
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_whole_colour_is_taken() {
        assert_eq!(parse_color(" #ff9a8b "), Some(0xff9a8b));
        assert_eq!(parse_color("6A11CB"), Some(0x6a11cb));
        for bad in ["", "#fff", "#ff9a8", "+f9a8b", "жжж", "#ff9a8b0"] {
            assert_eq!(parse_color(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_background_no_longer_known_is_the_own_one() {
        let look = ShotLook {
            background: 99,
            ..Default::default()
        };
        assert_eq!(look.colors(), look.own);
    }
}
