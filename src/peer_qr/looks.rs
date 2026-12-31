//! The backgrounds you chose for profile screenshots. They are yours
//! alone: kept on this computer, per account and per person, and never
//! sent anywhere (the peer's own share theme stays as it is).
#![deny(clippy::indexing_slicing)]

use super::appearance::SwatchKey;
use super::color::Rgb;
use super::state::QrPeer;
use super::theme::{ThemeChoice, ThemeEmoji, ThemeGift};
use crate::ids::RequestId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
enum StoredEmoji {
    Custom(i64),
    Plain(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum StoredLook {
    Emoji {
        backdrop: Option<i32>,
        emoji: Vec<StoredEmoji>,
    },
    /// The stickers are asked for again by `slug`: file ids do not outlive
    /// the session.
    Gift {
        id: i64,
        slug: String,
        name: String,
        center: u32,
        edge: u32,
        symbol: u32,
    },
}

impl StoredLook {
    fn of(choice: &ThemeChoice) -> Self {
        match choice {
            ThemeChoice::Emoji { color, emoji } => Self::Emoji {
                backdrop: match color {
                    SwatchKey::Default => None,
                    SwatchKey::Backdrop(id) => Some(*id),
                },
                emoji: emoji
                    .iter()
                    .map(|emoji| match emoji {
                        ThemeEmoji::Plain(emoji) => StoredEmoji::Plain(emoji.clone()),
                        ThemeEmoji::Custom(id) => StoredEmoji::Custom(*id),
                    })
                    .collect(),
            },
            ThemeChoice::Gift(gift) => Self::Gift {
                id: gift.id,
                slug: gift.slug.clone(),
                name: gift.name.clone(),
                center: gift.center.to_hex(),
                edge: gift.edge.to_hex(),
                symbol: gift.symbol_color.to_hex(),
            },
        }
    }

    fn choice(self) -> ThemeChoice {
        match self {
            Self::Emoji { backdrop, emoji } => ThemeChoice::Emoji {
                color: backdrop.map_or(SwatchKey::Default, SwatchKey::Backdrop),
                emoji: emoji
                    .into_iter()
                    .take(super::state::MAX_EMOJI)
                    .map(|emoji| match emoji {
                        StoredEmoji::Plain(emoji) => ThemeEmoji::Plain(emoji),
                        StoredEmoji::Custom(id) => ThemeEmoji::Custom(id),
                    })
                    .collect(),
            },
            Self::Gift {
                id,
                slug,
                name,
                center,
                edge,
                symbol,
            } => ThemeChoice::Gift(Box::new(ThemeGift {
                id,
                slug,
                received_id: String::new(),
                name,
                center: Rgb::hex(center),
                edge: Rgb::hex(edge),
                symbol_color: Rgb::hex(symbol),
                model: None,
                symbol: None,
                files: Vec::new(),
            })),
        }
    }
}

/// `getUpgradedGift` for a kept gift look, whose stickers are not known yet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum LookGift {
    #[default]
    Idle,
    Loading(RequestId),
}

/// One account's looks, by person. A look read from the disk once stays
/// here, so the box shows it at once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProfileLooks {
    known: HashMap<QrPeer, Option<ThemeChoice>>,
    pub gift: LookGift,
}

fn path() -> Option<PathBuf> {
    if !crate::kept_history::persists() {
        return None;
    }
    crate::settings::safe_app_root().map(|root| root.join("profile_looks.json"))
}

fn stored() -> BTreeMap<String, StoredLook> {
    path()
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn key(account: i64, peer: QrPeer) -> String {
    match peer {
        QrPeer::User(id) => format!("{account}/user{id}"),
        QrPeer::Chat(id) => format!("{account}/chat{id}"),
    }
}

/// `account` (a Telegram user) logged out: whom it chose looks for goes too.
pub fn forget_account(account: i64) {
    let Some(path) = path() else { return };
    let mut all = stored();
    if drop_account(&mut all, account) {
        let _ = crate::settings::write_json_atomic(&path, &all);
    }
}

fn drop_account(all: &mut BTreeMap<String, StoredLook>, account: i64) -> bool {
    let before = all.len();
    let own = format!("{account}/");
    all.retain(|key, _| !key.starts_with(&own));
    all.len() != before
}

impl ProfileLooks {
    /// The look `account` keeps for `peer`, read from the disk on first ask.
    pub fn get(&mut self, account: i64, peer: QrPeer) -> Option<ThemeChoice> {
        self.known
            .entry(peer)
            .or_insert_with(|| stored().remove(&key(account, peer)).map(StoredLook::choice))
            .clone()
    }

    pub fn keep(&mut self, account: i64, peer: QrPeer, choice: ThemeChoice) {
        let look = StoredLook::of(&choice);
        self.known.insert(peer, Some(choice));
        if let Some(path) = path() {
            let mut all = stored();
            all.insert(key(account, peer), look);
            // A failed write keeps the look for this run.
            let _ = crate::settings::write_json_atomic(&path, &all);
        }
    }

    /// The answer to `request`: the kept looks of this gift get its
    /// stickers.
    pub fn gift_answered(&mut self, request: RequestId, gift: Option<ThemeGift>) {
        if self.gift != LookGift::Loading(request) {
            return;
        }
        self.gift = LookGift::Idle;
        let Some(gift) = gift else { return };
        for look in self.known.values_mut().flatten() {
            if let ThemeChoice::Gift(kept) = look
                && kept.id == gift.id
            {
                **kept = gift.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(choice: &ThemeChoice) -> ThemeChoice {
        let json = serde_json::to_string(&StoredLook::of(choice)).unwrap();
        serde_json::from_str::<StoredLook>(&json).unwrap().choice()
    }

    #[test]
    fn a_look_comes_back_with_its_premium_emoji() {
        let look = ThemeChoice::Emoji {
            color: SwatchKey::Backdrop(7),
            emoji: vec![
                ThemeEmoji::Plain("🐱".into()),
                ThemeEmoji::Custom(5_368_324_170_671_202_286),
            ],
        };
        assert_eq!(round_trip(&look), look);
    }

    #[test]
    fn a_log_out_drops_only_its_own_looks() {
        let look = || StoredLook::Emoji {
            backdrop: None,
            emoji: Vec::new(),
        };
        let peer = QrPeer::User(3);
        let mut all = BTreeMap::from([(key(1, peer), look()), (key(12, peer), look())]);
        assert!(drop_account(&mut all, 1));
        assert!(!drop_account(&mut all, 1));
        assert_eq!(all.into_keys().collect::<Vec<_>>(), [key(12, peer)]);
    }

    #[test]
    fn a_gift_look_gets_its_stickers_from_its_own_answer_only() {
        let kept = ThemeGift {
            id: 9,
            slug: "PlushPepe-1".into(),
            received_id: String::new(),
            name: "Plush Pepe #1".into(),
            center: Rgb::hex(0x11_2233),
            edge: Rgb::hex(0x44_5566),
            symbol_color: Rgb::hex(0x77_8899),
            model: None,
            symbol: None,
            files: Vec::new(),
        };
        let look = ThemeChoice::Gift(Box::new(kept.clone()));
        assert_eq!(round_trip(&look), look);

        let peer = QrPeer::User(3);
        let mut looks = ProfileLooks {
            known: HashMap::from([(peer, Some(look.clone()))]),
            gift: LookGift::Loading(RequestId(5)),
        };
        let full = ThemeGift {
            name: "answered".into(),
            ..kept
        };
        looks.gift_answered(RequestId(4), Some(full.clone()));
        assert_eq!(looks.get(1, peer), Some(look));
        looks.gift_answered(RequestId(5), Some(full.clone()));
        assert_eq!(looks.gift, LookGift::Idle);
        assert_eq!(looks.get(1, peer), Some(ThemeChoice::Gift(Box::new(full))));
    }
}
