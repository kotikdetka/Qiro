//! The Qiro badge: a mark left of a person's name and a line in the
//! profile, seen in Qiro only. Telegram knows nothing about it. Who wears
//! one comes from Qiro's own server (`scripts/site-server/badges/`): always
//! the whole list, so the server never learns whose profile is open. The
//! last list is kept on disk and shows at once on the next start.
#![deny(clippy::indexing_slicing)]

use crate::lang::{keys, tr};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// Has a look of its own even when the server is away.
const OWNER: i64 = 8_987_075_202;
const MAX_CAPTION: usize = 64;

/// The forms of the badge; also in the bot (`qiro_badges.py`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Mark,
    Circle,
    Tile,
    // Also stands for a form this copy does not know.
    #[default]
    Seal,
    Shield,
    Bubble,
    Comb,
    Spark,
}

/// What was bought: the grey seal, a form in colour, or a look of one's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Level {
    Supporter,
    Shaped,
    /// A custom emoji in place of the form and a caption, when set.
    Own {
        emoji: Option<i64>,
        caption: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Badge {
    pub shape: Shape,
    pub level: Level,
}

impl Badge {
    pub fn emoji(&self) -> Option<i64> {
        match self.level {
            Level::Own { emoji, .. } => emoji,
            Level::Supporter | Level::Shaped => None,
        }
    }

    /// The line under the name in the profile.
    pub fn caption(&self) -> &str {
        match &self.level {
            Level::Own {
                caption: Some(caption),
                ..
            } => caption,
            _ => tr(keys::Q_EXTRAS_BADGE_SUPPORTS),
        }
    }
}

type Badges = HashMap<i64, Badge>;

static BADGES: RwLock<Option<Arc<Badges>>> = RwLock::new(None);

#[derive(Deserialize)]
struct List {
    badges: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    user_id: i64,
    level: u8,
    shape: serde_json::Value,
    emoji_id: Option<String>,
    caption: Option<String>,
}

/// The server's list; `None` when it is not one. An entry this copy cannot
/// read is left out, the rest stay.
fn parse(bytes: &[u8]) -> Option<Badges> {
    let list: List = serde_json::from_slice(bytes).ok()?;
    let mut badges: Badges = list
        .badges
        .into_iter()
        .filter_map(|entry| serde_json::from_value::<Entry>(entry).ok())
        .filter_map(|entry| {
            let level = match entry.level {
                0 => return None,
                1 => Level::Supporter,
                2 => Level::Shaped,
                _ => Level::Own {
                    emoji: entry
                        .emoji_id
                        .and_then(|id| id.parse().ok())
                        .filter(|id| *id > 0),
                    caption: entry
                        .caption
                        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
                        .filter(|line| !line.is_empty() && line.chars().count() <= MAX_CAPTION),
                },
            };
            let shape = serde_json::from_value(entry.shape).unwrap_or_default();
            Some((entry.user_id, Badge { shape, level }))
        })
        .collect();
    badges.entry(OWNER).or_insert_with(|| Badge {
        shape: Shape::Seal,
        level: Level::Own {
            emoji: None,
            caption: Some("Founder/CEO/Owner of Qiro".to_owned()),
        },
    });
    Some(badges)
}

fn path() -> Option<std::path::PathBuf> {
    crate::settings::safe_app_root().map(|root| root.join("qiro_badges.json"))
}

fn current() -> Arc<Badges> {
    if let Ok(guard) = BADGES.read()
        && let Some(badges) = guard.as_ref()
    {
        return badges.clone();
    }
    let loaded = path()
        .and_then(|path| crate::settings::read_with_pending(&path).ok())
        .and_then(|bytes| parse(&bytes))
        .or_else(|| parse(br#"{"badges":[]}"#))
        .unwrap_or_default();
    match BADGES.write() {
        Ok(mut guard) => guard.get_or_insert_with(|| Arc::new(loaded)).clone(),
        Err(_) => Arc::new(loaded),
    }
}

pub fn badge(user_id: i64) -> Option<Badge> {
    current().get(&user_id).cloned()
}

/// The custom emoji that stand for the badges of the people `known` names.
pub fn emoji_of(known: impl Fn(i64) -> bool) -> Vec<i64> {
    current()
        .iter()
        .filter(|(user, _)| known(**user))
        .filter_map(|(_, badge)| badge.emoji())
        .collect()
}

/// Shows the list in `bytes`. False when it is broken or shows nothing new.
pub fn apply(bytes: &[u8]) -> bool {
    let Some(fresh) = parse(bytes) else {
        return false;
    };
    if *current() == fresh {
        return false;
    }
    if let Ok(mut guard) = BADGES.write() {
        *guard = Some(Arc::new(fresh));
    }
    true
}

/// Asks the server for the list and keeps it. Blocks; true when the list
/// changed. Without an answer the last list stays.
#[cfg(feature = "ui")]
pub fn refresh() -> bool {
    use std::io::Read as _;
    use std::time::Duration;
    // shortcut: the whole list each time, ask for changes only once it
    // nears this size (some 40,000 badges).
    const MAX_LIST: u64 = 4 * 1024 * 1024;

    let agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .build()
        .new_agent();
    let answer = agent
        .get("https://qirogram.com/api/v1/badges")
        .header("User-Agent", &format!("qiro/{}", crate::version::APP))
        .call();
    let Ok(mut answer) = answer else {
        return false;
    };
    let mut bytes = Vec::new();
    let read = answer
        .body_mut()
        .as_reader()
        .take(MAX_LIST)
        .read_to_end(&mut bytes);
    if answer.status().as_u16() != 200 || read.is_err() || !apply(&bytes) {
        return false;
    }
    if let Some(path) = path() {
        crate::settings::write_bytes_deferred(&path, bytes);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::{Badge, Level, OWNER, Shape, parse};

    #[test]
    fn the_list_is_read_and_what_is_strange_in_it_left_out() {
        let long = "x".repeat(65);
        let list = format!(
            r#"{{"badges":[
            {{"userId":1,"level":1,"shape":"seal","emojiId":null,"caption":null}},
            {{"userId":2,"level":2,"shape":"comb","emojiId":"5","caption":"no"}},
            {{"userId":3,"level":3,"shape":"new","emojiId":"5","caption":"My\nline"}},
            {{"userId":4,"level":3,"shape":"mark","emojiId":"x","caption":"{long}"}},
            {{"userId":5,"level":0,"shape":"seal"}},
            {{"userId":"6"}}, 7]}}"#
        );
        let badges = parse(list.as_bytes()).expect("a list");
        let own = |shape, emoji, caption: Option<&str>| Badge {
            shape,
            level: Level::Own {
                emoji,
                caption: caption.map(str::to_owned),
            },
        };
        assert_eq!(badges.len(), 5, "four and the owner");
        assert_eq!(badges[&1].level, Level::Supporter);
        assert_eq!(
            badges[&2],
            Badge {
                shape: Shape::Comb,
                level: Level::Shaped
            }
        );
        assert_eq!(badges[&3], own(Shape::Seal, Some(5), Some("My line")));
        assert_eq!(badges[&4], own(Shape::Mark, None, None));
        assert_eq!(badges[&OWNER].caption(), "Founder/CEO/Owner of Qiro");
        assert_eq!(parse(b"<html>"), None);
    }
}
