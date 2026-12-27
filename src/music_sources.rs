//! The chats pinned in «Источник музыки», the box that keeps the music
//! search of the chats to one of them (Mokagram's `music_source_picker`).

use crate::settings::{AccountPaths, load_json_prefs, save_json_prefs};
use serde::{Deserialize, Serialize};

pub(crate) const FILE: &str = "music_sources.json";

/// An account's pinned sources (`music_sources.json` in its folder).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicSources {
    /// Chat ids, the last pinned first.
    #[serde(default)]
    pub pinned: Vec<i64>,
}

impl MusicSources {
    pub fn load(paths: &AccountPaths) -> Self {
        load_json_prefs(paths, FILE)
    }

    pub fn save(&self, paths: &AccountPaths) {
        save_json_prefs(paths, FILE, self)
    }

    /// Pin the chat over the others, or unpin it.
    pub fn toggle(&mut self, chat: i64) {
        let held = self.pinned.len();
        self.pinned.retain(|id| *id != chat);
        if self.pinned.len() == held {
            self.pinned.insert(0, chat);
        }
    }
}

/// The account logged out: its pins name its chats. An empty list goes
/// behind any write still waiting, as with the feed's categories.
pub(crate) fn forget(paths: &AccountPaths) {
    if crate::settings::read_with_pending(&paths.root.join(FILE)).is_ok() {
        MusicSources::default().save(paths);
    }
}

#[cfg(test)]
mod tests {
    use super::MusicSources;

    #[test]
    fn the_last_pinned_chat_leads_and_a_second_press_unpins() {
        let mut sources = MusicSources::default();
        for chat in [1, 2, 3, 2] {
            sources.toggle(chat);
        }
        assert_eq!(sources.pinned, [3, 1]);
    }
}
