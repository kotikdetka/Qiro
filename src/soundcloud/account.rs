//! The user's own SoundCloud: the sign-in, their likes and playlists.

use super::http::{API, Client, Method, PUBLIC_API};
use super::parse::{self, items};
use super::{Album, Error, Result, Track};
use crate::locks::LockExt as _;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Who is signed in, without the token.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountInfo {
    pub id: String,
    pub username: String,
    pub avatar: String,
}

/// The kept sign-in. No `Debug`: the token must not reach a log.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Session {
    pub(super) token: String,
    info: AccountInfo,
}

const FILE: &str = "session.json";

impl Session {
    pub(super) fn load(dir: &Path) -> Option<Self> {
        let bytes = std::fs::read(dir.join(FILE)).ok()?;
        serde_json::from_slice(&bytes)
            .ok()
            .filter(|s: &Self| looks_like_token(&s.token))
    }

    fn save(&self, dir: &Path) -> std::io::Result<()> {
        let path = dir.join(FILE);
        crate::settings::write_json_atomic(&path, self)?;
        crate::local_path::restrict_file(&path)
    }
}

/// `a.b.c` of base64url, or `2-290559-123-abc`.
pub fn looks_like_token(token: &str) -> bool {
    if token.len() > 4096 {
        return false;
    }
    let word = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    };
    let jwt: Vec<&str> = token.split('.').collect();
    if jwt.len() == 3 {
        return jwt.iter().all(|part| part.len() >= 10 && word(part));
    }
    let parts: Vec<&str> = token.split('-').collect();
    let number = |s: &&str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    matches!(parts.as_slice(), [a, b, c, tail]
        if [a, b, c].into_iter().all(number)
            && tail.len() >= 6
            && tail.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// A playlist of the account with its tracks.
#[derive(Clone, Debug)]
pub struct RemotePlaylist {
    pub album: Album,
    /// One the user liked, not made.
    pub liked: bool,
    pub tracks: Vec<Track>,
}

impl Client {
    pub fn account(&self) -> Option<AccountInfo> {
        self.session
            .lock_or_recover()
            .as_ref()
            .map(|s| s.info.clone())
    }

    /// Signs in with the site's own token; a refused one leaves the earlier
    /// sign-in in place.
    pub fn sign_in(&self, token: &str) -> Result<AccountInfo> {
        if !looks_like_token(token) {
            return Err(Error::Unauthorized);
        }
        let session = Session {
            token: token.to_string(),
            info: AccountInfo::default(),
        };
        let before = self.session.lock_or_recover().replace(session);
        match self.profile() {
            Ok(info) => {
                let mut kept = self.session.lock_or_recover();
                if let Some(session) = kept.as_mut() {
                    session.info = info.clone();
                    session
                        .save(&self.dir)
                        .map_err(|e| Error::Failed(e.to_string()))?;
                }
                Ok(info)
            }
            Err(error) => {
                *self.session.lock_or_recover() = before;
                Err(error)
            }
        }
    }

    pub fn sign_out(&self) {
        *self.session.lock_or_recover() = None;
        if let Err(error) = std::fs::remove_file(self.dir.join(FILE))
            && error.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("SoundCloud sign-in was not removed: {}", error.kind());
        }
    }

    fn profile(&self) -> Result<AccountInfo> {
        let me = match self.json(&format!("{PUBLIC_API}/me"), &[]) {
            Err(Error::Forbidden) => self.json(&format!("{API}/me"), &[])?,
            answer => answer?,
        };
        let artist = parse::artist(&me).ok_or(Error::Unauthorized)?;
        Ok(AccountInfo {
            id: artist.id,
            username: artist.name,
            avatar: artist.avatar,
        })
    }

    fn my_id(&self) -> Result<String> {
        self.account()
            .map(|info| info.id)
            .ok_or(Error::Unauthorized)
    }

    /// Every track the user liked, newest first.
    pub fn likes(&self) -> Result<Vec<Track>> {
        let pages = self.own_pages(
            "/me/likes/tracks",
            &format!("/users/{}/likes", self.my_id()?),
            "200",
        )?;
        Ok(pages
            .iter()
            .flat_map(items)
            .filter_map(|item| parse::track(item.get("track").unwrap_or(item)))
            .collect())
    }

    /// The user's playlists and those they liked, with their tracks.
    pub fn playlists(&self) -> Result<Vec<RemotePlaylist>> {
        let id = self.my_id()?;
        let mut found = Vec::new();
        for (public, v2, liked) in [
            ("/me/playlists", format!("/users/{id}/playlists"), false),
            (
                "/me/likes/playlists",
                format!("/users/{id}/likes/playlists"),
                true,
            ),
        ] {
            let pages = self.own_pages(public, &v2, "50")?;
            let albums = pages
                .iter()
                .flat_map(items)
                .filter_map(|item| parse::album(item.get("playlist").unwrap_or(item)));
            for album in albums {
                let tracks = self.album_tracks(&album.id)?;
                found.push(RemotePlaylist {
                    album,
                    liked,
                    tracks,
                });
            }
        }
        Ok(found)
    }

    /// Likes a track, or takes the like back, in the account.
    pub fn set_liked(&self, track: &str, liked: bool) -> Result<()> {
        let token = self.token().ok_or(Error::Unauthorized)?;
        let id = parse::numeric_id(track).ok_or(Error::NoStream)?;
        let (post, put) = if liked {
            (Method::Post, Method::Put)
        } else {
            (Method::Delete, Method::Delete)
        };
        let public = format!("{PUBLIC_API}/likes/tracks/soundcloud:tracks:{id}");
        if self.send(post, &public, &token).is_ok() {
            return Ok(());
        }
        let url = format!(
            "{API}/users/{}/track_likes/{id}?client_id={}",
            self.my_id()?,
            self.client_id(None)?
        );
        self.send(put, &url, &token)
    }

    /// Whether the account's answers carry the user's own things.
    pub fn is_signed_in(&self) -> bool {
        self.session.lock_or_recover().is_some()
    }
}
