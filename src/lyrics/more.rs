//! Two more services, asked when LRCLIB and lrcmux have nothing to sing
//! along with: `NetEase` (timed lines) and Genius (the plain text; the song
//! itself is listened to for its times). Both know many songs in Russian
//! the first two do not, with their English words written in English.
//!
//! Carried over from mokaGram (`mokagram_lyrics.cpp`; GPL-3.0-or-later, see
//! THIRD_PARTY.md).

use super::names::{self, Name};
use super::service::{SAME_SECS, ask, ask_text};
use super::{LyricLine, Lyrics, parse_lrc};
use serde_json::Value;
use std::time::Duration;

const NETEASE: &str = "https://music.163.com/api";
const GENIUS: &str = "https://genius.com/";
const WAIT: Duration = Duration::from_secs(8);
/// Songs of one search whose text is asked for.
const TRIES: usize = 3;
/// A song under another spelling of the artist: the same title, and a
/// length no other song would have.
const EXACT_SECS: f64 = 1.;
/// Who wrote the song, told by `NetEase` as its first lines.
const CREDITS: [&str; 13] = [
    "作词", "作詞", "作曲", "编曲", "編曲", "制作", "製作", "词", "曲", "lyrics", "composer",
    "producer", "arranger",
];

pub(super) fn netease(names: &[Name], seconds: f64) -> Result<Option<Lyrics>, String> {
    for name in names.iter().filter(|name| !name.artist.is_empty()) {
        let words = format!("{} {}", names::lead(&name.artist), name.title);
        let query = [("type", "1"), ("limit", "8"), ("s", &words)];
        let answer = ask(&format!("{NETEASE}/search/get"), &query, WAIT)?;
        let songs = answer.map_or_else(Vec::new, |answer| netease_songs(name, &answer, seconds));
        for (id, apart) in songs.into_iter().take(TRIES) {
            let id = id.to_string();
            let query = [("lv", "1"), ("tv", "-1"), ("id", &id)];
            let answer = ask(&format!("{NETEASE}/song/lyric"), &query, WAIT)?;
            let lyrics = answer.and_then(|answer| netease_text(&answer, apart <= SAME_SECS));
            if lyrics.is_some() {
                return Ok(lyrics);
            }
        }
    }
    Ok(None)
}

/// The songs of a search that are ours, with how far apart the lengths are,
/// the nearest first.
fn netease_songs(name: &Name, answer: &Value, seconds: f64) -> Vec<(u64, f64)> {
    let songs = answer.pointer("/result/songs").and_then(Value::as_array);
    let mut ours: Vec<(u64, f64)> = songs
        .into_iter()
        .flatten()
        .filter_map(|song| {
            let title = song.get("name")?.as_str()?;
            let length = song.get("duration")?.as_f64()? / 1000.;
            let apart = if seconds > 0. {
                (length - seconds).abs()
            } else {
                f64::MAX
            };
            let artists = song.get("artists")?.as_array()?;
            let known = artists
                .iter()
                .filter_map(|artist| artist.get("name")?.as_str())
                .any(|artist| names::same_song(name, title, artist));
            (known || (apart <= EXACT_SECS && names::same_title(name, title)))
                .then_some((song.get("id")?.as_u64()?, apart))
        })
        .collect();
    ours.sort_by(|one, other| one.1.total_cmp(&other.1));
    ours
}

/// The song's lines; without their times when the recording is not ours.
fn netease_text(answer: &Value, timed: bool) -> Option<Lyrics> {
    let mut lines = parse_lrc(answer.pointer("/lrc/lyric")?.as_str()?);
    lines.retain(|line| !credits(&line.text));
    if !timed {
        for line in &mut lines {
            line.at_ms = None;
        }
    }
    sung(lines, timed)
}

fn credits(line: &str) -> bool {
    line.split_once([':', '：']).is_some_and(|(what, _)| {
        let what = what.trim().to_lowercase();
        CREDITS.iter().any(|credit| what.starts_with(credit))
    })
}

pub(super) fn genius(names: &[Name]) -> Result<Option<Lyrics>, String> {
    for name in names.iter().filter(|name| !name.artist.is_empty()) {
        let words = format!("{} {}", names::lead(&name.artist), name.title);
        let answer = ask(&format!("{GENIUS}api/search/multi"), &[("q", &words)], WAIT)?;
        let Some(page) = answer.and_then(|answer| genius_page(name, &answer)) else {
            continue;
        };
        if let Some(html) = ask_text(&page, &[], WAIT)? {
            let lyrics = genius_text(&String::from_utf8_lossy(&html));
            if lyrics.is_some() {
                return Ok(lyrics);
            }
        }
    }
    Ok(None)
}

/// The address of our song's page, on Genius itself only.
fn genius_page(name: &Name, answer: &Value) -> Option<String> {
    let sections = answer.pointer("/response/sections")?.as_array()?;
    sections
        .iter()
        .filter(|section| section.get("type").and_then(Value::as_str) == Some("song"))
        .filter_map(|section| section.get("hits")?.as_array())
        .flatten()
        .filter_map(|hit| {
            let song = hit.get("result")?;
            let title = song.get("title")?.as_str()?;
            let artist = song.pointer("/primary_artist/name")?.as_str()?;
            let page = song.get("url")?.as_str()?;
            (page.starts_with(GENIUS) && names::same_song(name, title, artist))
                .then(|| page.to_string())
        })
        .next()
}

/// The text of a song's page: what is in its lyrics blocks, without the
/// blocks about the song inside them. «[Chorus]» parts the verses.
fn genius_text(html: &str) -> Option<Lyrics> {
    let mut text = String::new();
    let mut rest = html;
    while let Some((_, block)) = rest.split_once("data-lyrics-container=\"true\"") {
        let (block, after) = divided_at_end(block.split_once('>')?.1);
        rest = after;
        // How deep in a block to leave out.
        let mut out = 0usize;
        let mut part = block;
        while let Some((before, tag)) = part.split_once('<') {
            if out == 0 {
                text.push_str(before);
            }
            let Some((tag, after)) = tag.split_once('>') else {
                part = "";
                break;
            };
            part = after;
            if tag.starts_with("/div") {
                out = out.saturating_sub(1);
            } else if tag.starts_with("div")
                && (out > 0 || tag.contains("data-exclude-from-selection=\"true\""))
            {
                out += 1;
            } else if tag.starts_with("br") && out == 0 {
                text.push('\n');
            }
        }
        if out == 0 {
            text.push_str(part);
        }
        text.push('\n');
    }
    let mut lines: Vec<LyricLine> = Vec::new();
    for line in text.lines() {
        let line = without_entities(line);
        let line = line.trim();
        let label = line.starts_with('[') && line.ends_with(']');
        let line = if label { "" } else { line };
        // One blank line between verses, none before the first.
        if line.is_empty() && lines.last().is_none_or(|last| last.text.is_empty()) {
            continue;
        }
        lines.push(LyricLine {
            text: line.to_string(),
            ..LyricLine::default()
        });
    }
    if lines.last().is_some_and(|last| last.text.is_empty()) {
        lines.pop();
    }
    sung(lines, false)
}

/// `html` parted where the block it starts in ends.
fn divided_at_end(html: &str) -> (&str, &str) {
    let mut depth = 1usize;
    for (at, _) in html.match_indices('<') {
        let (before, tag) = html.split_at(at);
        if tag.starts_with("<div") {
            depth += 1;
        } else if tag.starts_with("</div") {
            depth -= 1;
            if depth == 0 {
                return (before, tag);
            }
        }
    }
    (html, "")
}

fn without_entities(text: &str) -> String {
    [
        ("&#x27;", "'"),
        ("&#39;", "'"),
        ("&quot;", "\""),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&nbsp;", " "),
        ("&amp;", "&"),
    ]
    .iter()
    .fold(text.to_string(), |text, (from, to)| text.replace(from, to))
}

fn sung(lines: Vec<LyricLine>, synced: bool) -> Option<Lyrics> {
    // One line is a note such as «instrumental».
    let words = lines.iter().filter(|line| !line.text.is_empty()).count();
    (words > 1).then_some(Lyrics { synced, lines })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn name(title: &str, artist: &str) -> Name {
        names::candidates(title, artist).remove(0)
    }

    fn texts(lyrics: &Lyrics) -> Vec<&str> {
        lyrics.lines.iter().map(|line| line.text.as_str()).collect()
    }

    #[test]
    fn only_our_song_is_taken_from_netease() {
        let song = |id: u64, name: &str, artist: &str, ms: u64| json!({ "id": id, "name": name, "artists": [{ "name": artist }], "duration": ms });
        let answer = json!({ "result": { "songs": [
            song(1, "Night (Remix)", "Someone", 180_000),
            song(2, "Night", "Someone, Other", 190_000),
            song(3, "Night", "Sameone", 180_500),
            song(4, "Night", "Stranger", 184_000),
        ] } });
        let found = |seconds| -> Vec<u64> {
            let songs = netease_songs(&name("Night", "Someone"), &answer, seconds);
            songs.into_iter().map(|(id, _)| id).collect()
        };
        assert_eq!(found(180.), [3, 2]);
        assert_eq!(found(0.), [2], "without a length only by name");
        assert!(netease_songs(&name("Night", "Someone"), &json!({}), 180.).is_empty());
    }

    #[test]
    fn netease_lines_come_without_the_credits() {
        let answer = json!({ "lrc": { "lyric":
            "[00:00.00] 作词 : Someone\n[00:01.00] 作曲 : Other\n[00:05.00]Он сказал: go\n[00:07.00]дальше" } });
        let lyrics = netease_text(&answer, true).expect("lyrics");
        assert_eq!(texts(&lyrics), ["Он сказал: go", "дальше"]);
        assert_eq!(lyrics.lines.first().and_then(|line| line.at_ms), Some(5000));
        let plain = netease_text(&answer, false).expect("lyrics");
        assert!(!plain.synced && plain.lines.iter().all(|line| line.at_ms.is_none()));
        let note = json!({ "lrc": { "lyric": "[00:05.00]纯音乐，请欣赏" } });
        assert_eq!(netease_text(&note, true), None);
    }

    #[test]
    fn the_genius_page_is_our_songs_and_its_own() {
        let hit = |title: &str, artist: &str, url: &str| json!({ "result": { "title": title, "primary_artist": { "name": artist }, "url": url } });
        let answer = |hits: Vec<Value>| {
            json!({ "response": { "sections": [
                { "type": "top_hit", "hits": [] },
                { "type": "song", "hits": hits },
            ] } })
        };
        let ours = name("Вокруг шум", "Каста");
        let good = "https://genius.com/Kasta-noise-around-lyrics";
        let hits = vec![
            hit(
                "Каста - Вокруг шум (Translation)",
                "Genius",
                "https://genius.com/other",
            ),
            hit("Вокруг шум (Noise Around)", "Каста (Kasta)", good),
        ];
        assert_eq!(genius_page(&ours, &answer(hits)).as_deref(), Some(good));
        let away = vec![hit(
            "Вокруг шум",
            "Каста",
            "https://genius.com.evil.example/x",
        )];
        assert_eq!(genius_page(&ours, &answer(away)), None);
    }

    #[test]
    fn a_genius_page_gives_its_verses() {
        let html = concat!(
            "<div><div data-lyrics-container=\"true\" class=\"a\">",
            "<div data-exclude-from-selection=\"true\"><div>17 Contributors</div>About</div>",
            "[Verse 1: A &amp; <i>B</i>]<br/>Don&#x27;t <a href=\"/1\"><span>stop<br/>shawty</span></a>",
            "<br/><br/>[Chorus]<br/>эй</div><div>an ad</div>",
            "<div data-lyrics-container=\"true\">ещё<br/></div></div>",
        );
        let lyrics = genius_text(html).expect("lyrics");
        assert!(!lyrics.synced);
        assert_eq!(texts(&lyrics), ["Don't stop", "shawty", "", "эй", "ещё"]);
        assert_eq!(genius_text("<html>nothing"), None);
        assert_eq!(genius_text("data-lyrics-container=\"true\""), None);
    }
}
