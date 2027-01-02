//! SoundCloud as a music source: search, charts, albums, artists, the
//! signed-in user's likes and playlists, and the audio itself, all through
//! the site's own `api-v2`. It has no public documentation, so every field
//! is read as optional.
//!
//! Everything here blocks; run it off the UI thread.
#![deny(clippy::indexing_slicing)]

mod account;
mod api;
mod http;
pub mod library;
mod parse;
mod stream;
pub use stream::sweep_audio;

pub use account::{AccountInfo, RemotePlaylist, looks_like_token};
pub use api::SearchPage;
pub use http::Client;

use serde::{Deserialize, Serialize};

/// One way to get a track's audio.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stream {
    /// The address that answers with the real, short-lived one.
    pub url: String,
    pub hls: bool,
    pub aac: bool,
    pub bitrate: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub uploader: String,
    pub artist_id: String,
    pub artwork: String,
    pub permalink: String,
    pub duration_ms: u64,
    pub genre: String,
    pub plays: u64,
    /// `track_authorization`: goes with the request for a stream.
    pub authorization: String,
    /// Best first. Short-lived: a saved track asks again.
    #[serde(skip)]
    pub streams: Vec<Stream>,
}

impl Track {
    /// The credited artists, one by one: `A, B feat. C`. An uploader named
    /// "Earth, Wind" is one artist.
    pub fn artist_names(&self) -> Vec<String> {
        if self.artist.eq_ignore_ascii_case(&self.uploader) {
            return vec![self.artist.clone()];
        }
        let mut names: Vec<String> = Vec::new();
        for part in self.artist.split(',') {
            for name in split_featuring(part) {
                let name = name.trim();
                let known = names
                    .iter()
                    .any(|n| n.to_lowercase() == name.to_lowercase());
                if !name.is_empty() && !known {
                    names.push(name.to_string());
                }
            }
        }
        names
    }

    pub fn duration_secs(&self) -> f64 {
        self.duration_ms as f64 / 1000.
    }
}

fn split_featuring(text: &str) -> Vec<&str> {
    // ASCII only, so the offsets hold in `text`.
    let lower = text.to_ascii_lowercase();
    let mut parts = Vec::new();
    let mut from = 0;
    while let Some(rest) = lower.get(from..) {
        let next = [" feat. ", " ft. "]
            .iter()
            .filter_map(|mark| rest.find(mark).map(|at| (at, mark.len())))
            .min();
        let Some((at, len)) = next else { break };
        parts.extend(text.get(from..from + at));
        from += at + len;
    }
    parts.extend(text.get(from..));
    parts
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReleaseKind {
    /// A user's playlist.
    #[default]
    Playlist,
    Album,
    Single,
    Ep,
    Compilation,
}

/// An album, a single or a playlist.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Album {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: String,
    pub artwork: String,
    pub track_count: u32,
    pub kind: ReleaseKind,
    pub year: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub avatar: String,
    pub banner: String,
}

/// What a listener wrote at a moment of a track.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comment {
    pub id: String,
    pub text: String,
    pub author: String,
    pub avatar: String,
    /// The moment, from the track's start.
    pub at_ms: u64,
}

/// One page of a track's comments; `next` is the address of the one after.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommentPage {
    pub comments: Vec<Comment>,
    pub next: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Track(Track),
    Album(Album),
    Artist(Artist),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Category {
    #[default]
    All,
    Tracks,
    Playlists,
    Albums,
    Artists,
}

/// Why SoundCloud gave no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// 401: the sign-in is no longer good.
    Unauthorized,
    /// 403.
    Forbidden,
    /// 429.
    TooMany,
    Http(u16),
    /// No connection, a broken answer or a full disk.
    Failed(String),
    /// The track has no audio to play.
    NoStream,
}

pub type Result<T> = std::result::Result<T, Error>;

/// The cover at `url` in another size (`t200x200`, `t500x500`).
pub fn sized_artwork(url: &str, size: &str) -> String {
    match url.rsplit_once("-large.") {
        Some((head, ext)) => format!("{head}-{size}.{ext}"),
        None => url.to_string(),
    }
}

#[cfg(test)]
mod tests;
