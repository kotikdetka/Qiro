//! SoundCloud's JSON into [`Track`], [`Album`] and [`Artist`].

use super::http::safe_url;
use super::{Album, Artist, Comment, ReleaseKind, Stream, Track};
use crate::json_access::JsonExt as _;
use serde_json::Value;

fn text(value: &Value, key: &str) -> String {
    value.at(key).as_str().unwrap_or("").trim().to_string()
}

fn count(value: &Value, key: &str) -> u64 {
    value.at(key).as_u64().unwrap_or(0)
}

fn picture(url: &str) -> String {
    if safe_url(url) {
        url.to_string()
    } else {
        String::new()
    }
}

/// A plain positive number, as SoundCloud ids are.
pub(super) fn numeric_id(id: &str) -> Option<String> {
    id.parse::<u64>()
        .ok()
        .filter(|n| *n > 0)
        .map(|n| n.to_string())
        .filter(|n| n == id)
}

/// `id` (a number or a string), else the tail of `urn`.
pub(super) fn id_of(value: &Value) -> Option<String> {
    let id = match value.at("id") {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        _ => String::new(),
    };
    numeric_id(&id).or_else(|| numeric_id(value.at("urn").as_str()?.rsplit(':').next()?))
}

fn first_text<const N: usize>(options: [String; N]) -> String {
    options
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or_default()
}

pub(super) fn track(value: &Value) -> Option<Track> {
    let id = id_of(value)?;
    let title = text(value, "title");
    if title.is_empty() {
        return None;
    }
    let user = value.at("user");
    let uploader = text(user, "username");
    let streams = streams(value.at("media").at("transcodings"));
    let full = count(value, "full_duration");
    let duration_ms = if !streams.is_empty() {
        count(value, "duration")
    } else if full > 0 {
        full
    } else if value.at("policy") == "SNIP" {
        0
    } else {
        count(value, "duration")
    };
    Some(Track {
        id,
        title,
        artist: first_text([
            text(value.at("publisher_metadata"), "artist"),
            text(value, "metadata_artist"),
            uploader.clone(),
        ]),
        artist_id: id_of(user).unwrap_or_default(),
        artwork: picture(&first_text([
            text(value, "artwork_url"),
            text(user, "avatar_url"),
        ])),
        permalink: picture(&text(value, "permalink_url")),
        duration_ms,
        genre: text(value, "genre").to_lowercase(),
        plays: count(value, "playback_count"),
        authorization: text(value, "track_authorization"),
        uploader,
        streams,
    })
}

/// The whole streams, best first; a 30 second preview is none.
fn streams(transcodings: &Value) -> Vec<Stream> {
    let mut found: Vec<Stream> = transcodings
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item.at("snipped") != &Value::Bool(true))
        .filter_map(|item| {
            let format = item.at("format");
            let hls = match format.at("protocol").as_str()? {
                "hls" => true,
                "progressive" => false,
                _ => return None,
            };
            let aac = match format.at("mime_type").as_str()?.split(';').next()?.trim() {
                "audio/mp4" if hls => true,
                "audio/mpeg" => false,
                _ => return None,
            };
            let url = text(item, "url");
            safe_url(&url).then(|| Stream {
                url,
                hls,
                aac,
                bitrate: if aac {
                    aac_bitrate(item.at("preset"), item.at("quality"))
                } else {
                    128
                },
            })
        })
        .collect();
    found.sort_by_key(|s| std::cmp::Reverse((s.bitrate, s.aac, !s.hls)));
    found
}

/// `aac_160k`, else by the quality name.
fn aac_bitrate(preset: &Value, quality: &Value) -> u32 {
    preset
        .as_str()
        .and_then(|p| p.strip_prefix("aac_"))
        .and_then(|p| p.split('_').next())
        .and_then(|p| p.strip_suffix('k'))
        .and_then(|p| p.parse().ok())
        .unwrap_or(match quality.as_str() {
            Some("hq") => 256,
            Some("sq") => 160,
            _ => 96,
        })
}

pub(super) fn album(value: &Value) -> Option<Album> {
    let id = id_of(value)?;
    let title = text(value, "title");
    if title.is_empty() {
        return None;
    }
    let user = value.at("user");
    let first = value
        .at("tracks")
        .as_array()
        .into_iter()
        .flatten()
        .map(|t| text(t, "artwork_url"))
        .find(|url| !url.is_empty())
        .unwrap_or_default();
    let set = first_text([text(value, "set_type"), text(value, "playlist_type")]);
    let kind = match set.to_ascii_lowercase().as_str() {
        "album" => ReleaseKind::Album,
        "single" => ReleaseKind::Single,
        "ep" => ReleaseKind::Ep,
        "compilation" => ReleaseKind::Compilation,
        "" if value.at("is_album") == &Value::Bool(true) => ReleaseKind::Album,
        _ => ReleaseKind::Playlist,
    };
    let year = value
        .at("release_year")
        .as_u64()
        .filter(|y| *y > 0)
        .or_else(|| text(value, "release_date").get(..4)?.parse().ok())
        .unwrap_or(0);
    Some(Album {
        id,
        title,
        artist: text(user, "username"),
        artist_id: id_of(user).unwrap_or_default(),
        artwork: picture(&first_text([
            text(value, "artwork_url"),
            first,
            text(user, "avatar_url"),
        ])),
        track_count: u32::try_from(count(value, "track_count")).unwrap_or(0),
        kind,
        year: u32::try_from(year).unwrap_or(0),
    })
}

pub(super) fn artist(value: &Value) -> Option<Artist> {
    let id = id_of(value)?;
    let name = text(value, "username");
    if name.is_empty() {
        return None;
    }
    let visuals = value.at("visuals");
    let visuals = visuals
        .as_array()
        .or_else(|| visuals.at("visuals").as_array());
    let visual = visuals
        .into_iter()
        .flatten()
        .map(|v| first_text([text(v, "visual_url"), text(v, "url")]))
        .find(|url| !url.is_empty())
        .unwrap_or_default();
    Some(Artist {
        id,
        name,
        avatar: picture(&text(value, "avatar_url")),
        banner: picture(&first_text([
            text(value, "cover_url"),
            text(value, "banner_url"),
            text(value, "header_url"),
            visual,
        ])),
    })
}

/// A comment tied to a moment; one left on the whole track is none.
pub(super) fn comment(value: &Value) -> Option<Comment> {
    let user = value.at("user");
    let text = text(value, "body");
    (!text.is_empty()).then_some(Comment {
        id: id_of(value)?,
        text,
        author: self::text(user, "username"),
        avatar: picture(&self::text(user, "avatar_url")),
        at_ms: value.at("timestamp").as_u64()?,
    })
}

/// The `collection` of a page.
pub(super) fn items(page: &Value) -> impl Iterator<Item = &Value> {
    page.at("collection").as_array().into_iter().flatten()
}
