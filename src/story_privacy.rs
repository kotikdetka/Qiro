//! Who a new story is for, remembered per account (tdesktop
//! `SaveStoryPrivacy` / `RestoreStoryPrivacy`, `boxes/send_story_box.cpp`,
//! the `stories.privacy` pref): the composer of a new story opens with the
//! level and the selected people chosen last time. A log-out deletes it
//! (`account_data::forget`).
#![deny(clippy::indexing_slicing)]

use crate::story_composer::StoryPrivacy;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const FILE: &str = "story_privacy.json";
/// `kPrivacyMaxPeers`.
const MAX_USERS: usize = 1000;

/// [`StoryPrivacy`] as saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SavedLevel {
    #[default]
    Everyone,
    Contacts,
    CloseFriends,
    SelectedUsers,
}

impl From<StoryPrivacy> for SavedLevel {
    fn from(privacy: StoryPrivacy) -> Self {
        match privacy {
            StoryPrivacy::Everyone => Self::Everyone,
            StoryPrivacy::Contacts => Self::Contacts,
            StoryPrivacy::CloseFriends => Self::CloseFriends,
            StoryPrivacy::SelectedUsers => Self::SelectedUsers,
        }
    }
}

impl From<SavedLevel> for StoryPrivacy {
    fn from(level: SavedLevel) -> Self {
        match level {
            SavedLevel::Everyone => Self::Everyone,
            SavedLevel::Contacts => Self::Contacts,
            SavedLevel::CloseFriends => Self::CloseFriends,
            SavedLevel::SelectedUsers => Self::SelectedUsers,
        }
    }
}

/// The remembered choice.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SavedPrivacy {
    #[serde(default)]
    pub privacy: SavedLevel,
    #[serde(default)]
    pub user_ids: Vec<i64>,
}

impl SavedPrivacy {
    pub fn new(privacy: StoryPrivacy, user_ids: &[i64]) -> Self {
        Self {
            privacy: privacy.into(),
            user_ids: user_ids.iter().copied().take(MAX_USERS).collect(),
        }
    }
}

fn file_in(account_root: &Path) -> PathBuf {
    account_root.join(FILE)
}

/// The choice saved for the account in `account_root`; the default when
/// none was saved or it does not read.
pub fn load(account_root: &Path) -> SavedPrivacy {
    let mut saved: SavedPrivacy = crate::settings::read_with_pending(&file_in(account_root))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    saved.user_ids.truncate(MAX_USERS);
    saved
}

/// Remember `saved` (written off the UI thread).
pub fn save(account_root: &Path, saved: &SavedPrivacy) {
    crate::settings::write_json_deferred(&file_in(account_root), saved);
}

/// Something is saved for the account in `account_root`.
pub fn saved(account_root: &Path) -> bool {
    crate::settings::read_with_pending(&file_in(account_root)).is_ok()
}

/// The account's data goes: so does its choice.
pub fn forget(account_root: &Path) {
    let file = file_in(account_root);
    let _closed = crate::settings::close_deferred_writes_under(&file);
    let _ = std::fs::remove_file(file);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_is_remembered_and_forgotten() {
        let root = std::env::temp_dir().join(format!("qiro-story-privacy-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        assert_eq!(load(&root), SavedPrivacy::default());
        assert!(!saved(&root));
        save(
            &root,
            &SavedPrivacy::new(StoryPrivacy::SelectedUsers, &[7, 9]),
        );
        let back = load(&root);
        assert_eq!(
            StoryPrivacy::from(back.privacy),
            StoryPrivacy::SelectedUsers
        );
        assert_eq!(back.user_ids, vec![7, 9]);
        forget(&root);
        crate::settings::flush_deferred_writes();
        assert!(!saved(&root));
        assert_eq!(load(&root), SavedPrivacy::default());
        let _ = std::fs::remove_dir_all(&root);
    }
}
