//! The catalog: search, charts, albums and artists.

use super::http::{API, PUBLIC_API, safe_url};
use super::parse::{self, items};
use super::{Album, Artist, Category, Client, CommentPage, Found, ReleaseKind, Result, Track};
use crate::json_access::JsonExt as _;
use serde_json::Value;
use std::collections::HashSet;

/// Answers a page of a list at most, however many the site has.
const MAX_PAGES: usize = 50;
const PAGE: (&str, &str) = ("linked_partitioning", "1");

/// One page of a search; `next` is its next offset.
pub struct SearchPage {
    pub found: Vec<Found>,
    pub next: Option<u32>,
}

fn playable(track: &Track) -> bool {
    !track.streams.is_empty()
}

fn found(value: &Value, category: Category) -> Option<Found> {
    match value.at("kind").as_str()? {
        "track" => parse::track(value).filter(playable).map(Found::Track),
        "playlist" => parse::album(value)
            .filter(|a| a.track_count > 0)
            .map(|mut album| {
                if category == Category::Albums && album.kind == ReleaseKind::Playlist {
                    album.kind = ReleaseKind::Album;
                }
                Found::Album(album)
            }),
        "user" => parse::artist(value).map(Found::Artist),
        _ => None,
    }
}

impl Client {
    /// `query` in one category. "All" always offers playlists and albums:
    /// the site's mixed answer often leaves one of them out.
    pub fn search(&self, query: &str, category: Category, offset: u32) -> Result<SearchPage> {
        let (mut found, next) = self.search_category(query, category, offset)?;
        if category == Category::All && offset == 0 {
            let has = |playlists: bool| {
                found.iter().any(|f| {
                    matches!(f, Found::Album(a)
                        if (a.kind == ReleaseKind::Playlist) == playlists)
                })
            };
            let ask = |category, missing: bool| {
                if !missing {
                    return Vec::new();
                }
                // Extra rows only: the search itself has answered.
                self.search_category(query, category, 0)
                    .map(|(found, _)| found.into_iter().take(2).collect())
                    .unwrap_or_default()
            };
            let playlists = ask(Category::Playlists, !has(true));
            let albums = ask(Category::Albums, !has(false));
            let mut extra = Vec::new();
            let (mut playlists, mut albums) = (playlists.into_iter(), albums.into_iter());
            for _ in 0..2 {
                extra.extend(playlists.next());
                extra.extend(albums.next());
            }
            let at = found.len().min(2);
            found.splice(at..at, extra);
        }
        let mut seen = HashSet::new();
        found.retain(|item| {
            seen.insert(match item {
                Found::Track(t) => (0, t.id.clone()),
                Found::Album(a) => (1, a.id.clone()),
                Found::Artist(a) => (2, a.id.clone()),
            })
        });
        Ok(SearchPage { found, next })
    }

    fn search_category(
        &self,
        query: &str,
        category: Category,
        offset: u32,
    ) -> Result<(Vec<Found>, Option<u32>)> {
        let path = match category {
            Category::All => "",
            Category::Tracks => "/tracks",
            Category::Playlists => "/playlists_without_albums",
            Category::Albums => "/albums",
            Category::Artists => "/users",
        };
        let page = self.json(
            &format!("{API}/search{path}"),
            &[
                ("q", query),
                ("limit", "20"),
                ("offset", &offset.to_string()),
                PAGE,
            ],
        )?;
        let more = page.at("next_href").is_string();
        let found = items(&page).filter_map(|v| found(v, category)).collect();
        Ok((found, more.then_some(offset + 20)))
    }

    /// The track as the site has it now, with fresh streams.
    pub fn track(&self, id: &str) -> Result<Option<Track>> {
        let value = self.json(&format!("{API}/tracks/{id}"), &[])?;
        Ok(parse::track(&value))
    }

    pub(super) fn tracks_by_id(&self, ids: &[String]) -> Result<Vec<Track>> {
        let mut tracks = Vec::new();
        for chunk in ids.chunks(50) {
            let answer = self.json(&format!("{API}/tracks"), &[("ids", &chunk.join(","))])?;
            tracks.extend(
                answer
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(parse::track),
            );
        }
        Ok(tracks)
    }

    pub fn related(&self, id: &str, limit: u32) -> Result<Vec<Track>> {
        let page = self.json(
            &format!("{API}/tracks/{id}/related"),
            &[("limit", &limit.to_string())],
        )?;
        Ok(items(&page)
            .filter_map(parse::track)
            .filter(playable)
            .collect())
    }

    /// A page of the track's comments by their moment: the first, or `next`
    /// of the one before.
    pub fn comments(&self, id: &str, next: Option<&str>) -> Result<CommentPage> {
        let url = format!("{API}/tracks/{id}/comments");
        let page = match next {
            Some(next) => self.json(next, &[])?,
            None => self.json(
                &url,
                &[
                    ("limit", "200"),
                    ("sort", "track-timestamp"),
                    ("threaded", "0"),
                    PAGE,
                ],
            )?,
        };
        Ok(comment_page(&page, &url))
    }

    /// The tracks everybody plays now.
    pub fn trending(&self) -> Result<Vec<Track>> {
        let page = self.json(
            &format!("{API}/charts"),
            &[
                ("kind", "trending"),
                ("genre", "soundcloud:genres:all-music"),
                ("limit", "50"),
            ],
        )?;
        Ok(items(&page)
            .filter_map(|item| parse::track(item.get("track").unwrap_or(item)))
            .filter(playable)
            .collect())
    }

    /// The site's own mixes: Weekly Wave, Daily Drops and the like.
    pub fn discovery(&self) -> Result<Vec<Album>> {
        let page = self.json(
            &format!("{API}/playlists/discovery"),
            &[("limit", "50"), PAGE],
        )?;
        Ok(items(&page)
            .filter_map(parse::album)
            .filter(|a| a.track_count > 0)
            .collect())
    }

    /// An album's or a playlist's tracks in order, those that cannot be
    /// played too.
    pub fn album_tracks(&self, id: &str) -> Result<Vec<Track>> {
        let album = self.json(&format!("{API}/playlists/{id}"), &[])?;
        let listed: Vec<&Value> = album
            .at("tracks")
            .as_array()
            .into_iter()
            .flatten()
            .collect();
        // Past the first few the site lists bare ids.
        let bare: Vec<String> = listed
            .iter()
            .filter(|v| parse::track(v).is_none_or(|t| !playable(&t)))
            .filter_map(|v| parse::id_of(v))
            .collect();
        let full = self.tracks_by_id(&bare)?;
        Ok(listed
            .into_iter()
            .filter_map(|v| {
                let id = parse::id_of(v)?;
                full.iter()
                    .find(|t| t.id == id)
                    .cloned()
                    .or_else(|| parse::track(v))
            })
            .collect())
    }

    pub fn artist(&self, id: &str) -> Result<Option<Artist>> {
        let value = self.json(&format!("{API}/users/{id}"), &[])?;
        Ok(parse::artist(&value))
    }

    /// Who `name`, credited on `track`, is: its uploader when the names
    /// agree, else the best known user of that name.
    pub fn track_artist(&self, track: &Track, name: &str) -> Result<Option<Artist>> {
        if !track.artist_id.is_empty() && plain_name(name) == plain_name(&track.uploader) {
            return self.artist(&track.artist_id);
        }
        let page = self.json(
            &format!("{API}/search/users"),
            &[("q", name), ("limit", "20")],
        )?;
        Ok(items(&page)
            .filter(|v| plain_name(v.at("username").as_str().unwrap_or("")) == plain_name(name))
            .max_by_key(|v| {
                (
                    v.at("verified") == &Value::Bool(true),
                    v.at("followers_count").as_u64().unwrap_or(0),
                )
            })
            .and_then(parse::artist))
    }

    pub fn artist_tracks(&self, id: &str) -> Result<Vec<Track>> {
        let pages = self.pages(
            format!("{API}/users/{id}/tracks"),
            &[("limit", "200"), PAGE],
        )?;
        Ok(pages
            .iter()
            .flat_map(items)
            .filter_map(parse::track)
            .collect())
    }

    /// The artist's albums, newest first, else their playlists.
    pub fn artist_albums(&self, id: &str) -> Result<Vec<Album>> {
        for list in ["albums", "playlists"] {
            let page = self.json(
                &format!("{API}/users/{id}/{list}"),
                &[("limit", "50"), PAGE],
            )?;
            let albums: Vec<Album> = items(&page)
                .filter_map(parse::album)
                .filter(|a| a.track_count > 0)
                .collect();
            if !albums.is_empty() {
                return Ok(albums);
            }
        }
        Ok(Vec::new())
    }

    /// A list and its `next_href` pages, each on the same host and path.
    pub(super) fn pages(&self, url: String, query: &[(&str, &str)]) -> Result<Vec<Value>> {
        let mut page = self.json(&url, query)?;
        let mut pages = Vec::new();
        loop {
            let next = next_of(&page, &url);
            pages.push(page);
            match next {
                Some(next) if pages.len() < MAX_PAGES => {
                    page = self.json(&next, &[])?;
                }
                _ => return Ok(pages),
            }
        }
    }

    /// The public API's list, or api-v2's where the public one refuses.
    pub(super) fn own_pages(&self, public: &str, v2: &str, limit: &str) -> Result<Vec<Value>> {
        let query = [("limit", limit), ("linked_partitioning", "true")];
        match self.pages(format!("{PUBLIC_API}{public}"), &query) {
            Err(super::Error::Forbidden) => self.pages(format!("{API}{v2}"), &query),
            answer => answer,
        }
    }
}

/// The next page of the list at `url`, on the same host and path only.
fn next_of(page: &Value, url: &str) -> Option<String> {
    let place = |url: &str| url.split('?').next().map(str::to_string);
    page.at("next_href")
        .as_str()
        .filter(|next| safe_url(next) && place(next) == place(url))
        .map(str::to_string)
}

pub(super) fn comment_page(page: &Value, url: &str) -> CommentPage {
    CommentPage {
        comments: items(page).filter_map(parse::comment).collect(),
        next: next_of(page, url),
    }
}

/// Letters and digits only, in lower case, `ё` as `е`.
fn plain_name(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .map(|c| if c == 'ё' { 'е' } else { c })
        .collect()
}
