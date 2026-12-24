//! What the listener keeps: liked tracks, playlists and what played last,
//! in one JSON file. The account's own likes and playlists are marked as
//! such, so signing out takes them away and nothing else.

use super::account::RemotePlaylist;
use super::{Album, Track};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;

const FILE: &str = "library.json";
const MAX_RECENT: usize = 24;

/// Where a liked track or a playlist came from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origin {
    #[default]
    Here,
    /// The user's own, in the SoundCloud account.
    Account,
    /// A playlist of another user, liked in the account.
    AccountLiked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Liked {
    pub track: Track,
    #[serde(default)]
    pub origin: Origin,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub origin: Origin,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Recent {
    Track(Track),
    Album(Album),
}

impl Recent {
    fn key(&self) -> (bool, &str) {
        match self {
            Recent::Track(track) => (true, &track.id),
            Recent::Album(album) => (false, &album.id),
        }
    }
}

/// Newest first, every list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub liked: Vec<Liked>,
    pub playlists: Vec<Playlist>,
    pub recent: Vec<Recent>,
}

impl Library {
    /// The kept library. A file that cannot be read is set aside, not
    /// written over.
    pub fn load(dir: &Path) -> Self {
        let path = dir.join(FILE);
        let Ok(bytes) = std::fs::read(&path) else {
            return Self::default();
        };
        serde_json::from_slice(&bytes).unwrap_or_else(|error| {
            log::warn!("music library is unreadable: {error}");
            let _ = std::fs::rename(&path, dir.join("library.broken.json"));
            Self::default()
        })
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        crate::settings::write_json_atomic(&dir.join(FILE), self)
    }

    pub fn is_liked(&self, id: &str) -> bool {
        self.liked.iter().any(|l| l.track.id == id)
    }

    pub fn set_liked(&mut self, track: &Track, liked: bool) {
        self.liked.retain(|l| l.track.id != track.id);
        if liked {
            self.liked.insert(
                0,
                Liked {
                    track: track.clone(),
                    origin: Origin::Here,
                },
            );
        }
    }

    /// The account's likes as they are now: a like taken back there goes
    /// here too. Returns the likes made only here, for the account.
    pub fn merge_likes(&mut self, remote: Vec<Track>) -> Vec<String> {
        let there: HashSet<String> = remote.iter().map(|t| t.id.clone()).collect();
        let here: Vec<Liked> = std::mem::take(&mut self.liked)
            .into_iter()
            .filter(|l| l.origin == Origin::Here && !there.contains(&l.track.id))
            .collect();
        let missing = here.iter().map(|l| l.track.id.clone()).collect();
        self.liked = here
            .into_iter()
            .chain(remote.into_iter().map(|track| Liked {
                track,
                origin: Origin::Account,
            }))
            .collect();
        missing
    }

    /// The account's playlists in place of those it gave before.
    pub fn merge_playlists(&mut self, remote: Vec<RemotePlaylist>) {
        self.playlists.retain(|p| p.origin == Origin::Here);
        self.playlists.extend(remote.into_iter().map(|p| Playlist {
            id: format!("set:{}", p.album.id),
            name: p.album.title,
            tracks: p.tracks,
            origin: if p.liked {
                Origin::AccountLiked
            } else {
                Origin::Account
            },
        }));
    }

    /// Signed out: only what was kept here stays.
    pub fn forget_account(&mut self) {
        self.liked.retain(|l| l.origin == Origin::Here);
        self.playlists.retain(|p| p.origin == Origin::Here);
    }

    /// A new playlist's id; `None` for an empty name.
    pub fn create_playlist(&mut self, name: &str) -> Option<String> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        let last = self
            .playlists
            .iter()
            .filter_map(|p| p.id.strip_prefix("own:")?.parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        let id = format!("own:{}", last.saturating_add(1));
        self.playlists.insert(
            0,
            Playlist {
                id: id.clone(),
                name: name.to_string(),
                tracks: Vec::new(),
                origin: Origin::Here,
            },
        );
        Some(id)
    }

    pub fn playlist(&self, id: &str) -> Option<&Playlist> {
        self.playlists.iter().find(|p| p.id == id)
    }

    /// A playlist made here: the only kind that can be changed.
    fn own(&mut self, id: &str) -> Option<&mut Playlist> {
        self.playlists
            .iter_mut()
            .find(|p| p.id == id && p.origin == Origin::Here)
    }

    pub fn rename_playlist(&mut self, id: &str, name: &str) {
        let name = name.trim();
        if let Some(playlist) = self.own(id).filter(|_| !name.is_empty()) {
            playlist.name = name.to_string();
        }
    }

    pub fn delete_playlist(&mut self, id: &str) {
        self.playlists
            .retain(|p| p.id != id || p.origin != Origin::Here);
    }

    pub fn add_to_playlist(&mut self, id: &str, track: &Track) {
        if let Some(playlist) = self.own(id)
            && !playlist.tracks.iter().any(|t| t.id == track.id)
        {
            playlist.tracks.insert(0, track.clone());
        }
    }

    pub fn remove_from_playlist(&mut self, id: &str, track: &str) {
        if let Some(playlist) = self.own(id) {
            playlist.tracks.retain(|t| t.id != track);
        }
    }

    pub fn note_recent(&mut self, item: Recent) {
        self.recent.retain(|r| r.key() != item.key());
        self.recent.insert(0, item);
        self.recent.truncate(MAX_RECENT);
    }
}
