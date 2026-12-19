//! Streamer mode (mokaGram «Режим стримера»): your own phone, username
//! and name show as dots, notifications say nothing, and
//! the window can be left out of screen capture.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StreamerPrefs {
    pub enabled: bool,
    pub phone: bool,
    pub username: bool,
    pub name: bool,
    pub notify: bool,
    pub capture: bool,
}

/// mokaGram's defaults: off, and once on the phone, username and
/// window are hidden; names and notifications stay.
impl Default for StreamerPrefs {
    fn default() -> Self {
        Self {
            enabled: false,
            phone: true,
            username: true,
            name: false,
            notify: false,
            capture: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Phone,
    Username,
    Name,
    Notify,
    Capture,
}

impl Field {
    fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// The fields hidden right now (none while the mode is off).
static HIDDEN: AtomicU8 = AtomicU8::new(0);

pub fn apply(prefs: StreamerPrefs) {
    let on = [
        (Field::Phone, prefs.phone),
        (Field::Username, prefs.username),
        (Field::Name, prefs.name),
        (Field::Notify, prefs.notify),
        (Field::Capture, prefs.capture),
    ];
    let bits = if prefs.enabled {
        on.iter()
            .filter(|(_, on)| *on)
            .fold(0, |bits, (field, _)| bits | field.bit())
    } else {
        0
    };
    HIDDEN.store(bits, Ordering::Relaxed);
}

pub fn hides(field: Field) -> bool {
    HIDDEN.load(Ordering::Relaxed) & field.bit() != 0
}

const DOT: char = '•';

/// `real` as shown, masked when `field` is hidden.
pub fn shown(field: Field, real: &str) -> String {
    if real.is_empty() || !hides(field) {
        return real.to_string();
    }
    mask(field, real)
}

fn mask(field: Field, real: &str) -> String {
    match field {
        Field::Phone => real
            .chars()
            .map(|c| if c.is_ascii_digit() { DOT } else { c })
            .collect(),
        Field::Username => {
            let bare = real.strip_prefix('@');
            let len = bare.unwrap_or(real).chars().count().clamp(5, 16);
            let dots: String = std::iter::repeat_n(DOT, len).collect();
            if bare.is_some() {
                format!("@{dots}")
            } else {
                dots
            }
        }
        Field::Name => real
            .chars()
            .take(1)
            .chain(std::iter::repeat_n(DOT, 3))
            .collect(),
        Field::Notify | Field::Capture => real.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_keep_the_shape_mokagram_shows() {
        assert_eq!(mask(Field::Phone, "+7 912 345"), "+• ••• •••");
        assert_eq!(mask(Field::Username, "@ab"), "@•••••");
        assert_eq!(mask(Field::Name, "Анна"), "А•••");
    }
}
