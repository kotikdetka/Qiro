//! Song lyrics from LRCLIB (`https://lrclib.net`), as Qiro's lyrics
//! panel finds them (`qiro/music/qiro_lyrics.cpp`): a search by
//! title and artist, the variant whose length is nearest the track's, its
//! timed (LRC) text when there is one, else the plain text. The time of
//! each word, for the karaoke fill, comes from `https://api.lrcmux.dev`
//! when it knows exactly this recording. For the rest the song itself is
//! listened to (`crate::speech`): [`align`] puts the words heard on a text
//! without times, [`from_words`] makes lines of them when there is no text.
//!
//! Only the title, the artist and the length leave the machine; nothing is
//! logged about the track.
#![deny(clippy::indexing_slicing)]

mod align;
mod heard;

pub use align::align;
pub use heard::{Heard, from_words};

/// One line of lyrics.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LyricLine {
    /// When it is sung; `None` in plain text, and for a line recognition
    /// could not place.
    pub at_ms: Option<u64>,
    /// When it is over, said only before a line nobody could place: until
    /// the next timed line nothing is known to be sung.
    pub until_ms: Option<u64>,
    pub text: String,
    /// When each word is sung, in order; empty when nobody knows.
    pub words: Vec<LyricWord>,
}

/// One word of a line: its bytes in the line's text and its time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LyricWord {
    pub from: usize,
    pub to: usize,
    pub start_ms: u64,
    pub end_ms: u64,
}

/// A song's lyrics: timed lines, or plain ones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lyrics {
    pub synced: bool,
    pub lines: Vec<LyricLine>,
}

impl Lyrics {
    /// The last line that started by `pos_ms`, over or not.
    pub fn started(&self, pos_ms: u64) -> Option<usize> {
        if !self.synced {
            return None;
        }
        self.lines
            .iter()
            .rposition(|line| line.at_ms.is_some_and(|at| at <= pos_ms))
    }

    /// The line being sung at `pos_ms`.
    pub fn current(&self, pos_ms: u64) -> Option<usize> {
        self.started(pos_ms).filter(|line| {
            self.lines
                .get(*line)
                .is_some_and(|line| line.until_ms.is_none_or(|until| pos_ms < until))
        })
    }

    /// How much of `line` is sung at `pos_ms`, 0 to 1 of its text. Timed
    /// words say it exactly; without them a line is sung at an even pace
    /// from `lead_ms` before its time and ends before the next one.
    pub fn progress(&self, line: usize, pos_ms: u64, lead_ms: u64) -> f32 {
        /// A letter of a line without timed words.
        const LETTER_MS: u64 = 85;
        let Some(sung) = self.lines.get(line) else {
            return 0.;
        };
        if let Some(last) = sung.words.last() {
            if pos_ms >= last.end_ms {
                return 1.;
            }
            let Some(word) = sung.words.iter().rfind(|word| word.start_ms <= pos_ms) else {
                return 0.;
            };
            let span = word.end_ms.saturating_sub(word.start_ms).max(1) as f32;
            let part = ((pos_ms - word.start_ms) as f32 / span).min(1.);
            let at = word.from as f32 + (word.to.saturating_sub(word.from)) as f32 * part;
            return at / sung.text.len().max(1) as f32;
        }
        let Some(at_ms) = sung.at_ms else {
            return 0.;
        };
        let mut span = sung.text.chars().count().max(1) as u64 * LETTER_MS;
        if let Some(next) = self.lines.get(line + 1).and_then(|next| next.at_ms) {
            span = span.min(next.saturating_sub(at_ms + 150));
        }
        let passed = (pos_ms + lead_ms).saturating_sub(at_ms);
        (passed as f32 / span.max(250) as f32).min(1.)
    }
}

/// Timed lines from LRC text (`[mm:ss.xx] text`, several stamps a line
/// allowed), sorted by time; tags such as `[ar: ...]` are skipped.
pub fn parse_lrc(text: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while let Some(body) = rest.strip_prefix('[') {
            let Some(end) = body.find(']') else { break };
            let (stamp, after) = body.split_at(end);
            let Some(ms) = parse_stamp(stamp) else { break };
            times.push(ms);
            rest = after.get(1..).unwrap_or("");
        }
        let text = rest.trim();
        lines.extend(times.into_iter().map(|at_ms| LyricLine {
            at_ms: Some(at_ms),
            text: text.to_string(),
            ..LyricLine::default()
        }));
    }
    lines.sort_by_key(|line| line.at_ms);
    lines
}

/// `mm:ss`, `mm:ss.x`, `mm:ss.xx` or `mm:ss.xxx` in milliseconds.
fn parse_stamp(stamp: &str) -> Option<u64> {
    let (min, sec) = stamp.split_once(':')?;
    let (sec, frac) = sec.split_once('.').unwrap_or((sec, ""));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(min) || !digits(sec) || (!frac.is_empty() && !digits(frac)) || min.len() > 4 {
        return None;
    }
    let ms: u64 = match frac.len() {
        0 => 0,
        n => {
            let head: String = frac.chars().take(3).collect();
            head.parse::<u64>().ok()? * 10u64.pow(3 - n.min(3) as u32)
        }
    };
    Some(min.parse::<u64>().ok()? * 60_000 + sec.parse::<u64>().ok()? * 1000 + ms)
}

/// The best of LRCLIB's search answers for a track of `duration_secs`:
/// timed text within 12 s of the track's length first, then the nearest
/// length (Qiro's `Pick`). `None` when no answer has text.
pub fn pick(answer: &serde_json::Value, duration_secs: f64) -> Option<Lyrics> {
    let mut best: Option<(f64, Lyrics)> = None;
    for item in answer.as_array()? {
        let synced = item
            .get("syncedLyrics")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let plain = item
            .get("plainLyrics")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if synced.trim().is_empty() && plain.trim().is_empty() {
            continue;
        }
        let length = item.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.);
        let diff = (length - duration_secs).abs();
        let timed = !synced.trim().is_empty() && (duration_secs <= 0. || diff <= 12.);
        let score = if timed {
            100. - diff
        } else {
            10. - diff.min(9.)
        };
        if best.as_ref().is_some_and(|(kept, _)| *kept >= score) {
            continue;
        }
        let lyrics = if timed {
            Lyrics {
                synced: true,
                lines: parse_lrc(synced),
            }
        } else {
            let text = if plain.trim().is_empty() {
                parse_lrc(synced)
                    .into_iter()
                    .map(|l| l.text)
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                plain.to_string()
            };
            Lyrics {
                synced: false,
                lines: text
                    .lines()
                    .map(|line| LyricLine {
                        text: line.trim().to_string(),
                        ..LyricLine::default()
                    })
                    .collect(),
            }
        };
        if lyrics.lines.iter().any(|line| !line.text.is_empty()) {
            best = Some((score, lyrics));
        }
    }
    best.map(|(_, lyrics)| lyrics)
}

/// Lines with timed words from lrcmux's answer; `None` unless it is about
/// this very recording: the same title and artist, within 3 s of its length.
pub fn parse_words(
    answer: &serde_json::Value,
    title: &str,
    artist: &str,
    duration_secs: f64,
) -> Option<Lyrics> {
    let plain = |text: &str| {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let track = answer.get("track")?;
    let same = |key: &str, ours: &str| {
        track
            .get(key)
            .and_then(|v| v.as_str())
            .is_some_and(|theirs| plain(theirs) == plain(ours))
    };
    let length = track.get("duration")?.as_f64()?;
    let level = answer.get("meta")?.get("level")?.as_str()?;
    if !same("title", title)
        || !same("artist", artist)
        || (length - duration_secs).abs() > 3.
        || level != "word"
    {
        return None;
    }
    let end = ((duration_secs + 3.) * 1000.) as u64;
    let mut lines = Vec::new();
    for entry in answer.get("lines")?.as_array()? {
        let (Some(at_ms), Some(text)) = (
            entry.get("start").and_then(|v| v.as_u64()),
            entry.get("text").and_then(|v| v.as_str()),
        ) else {
            continue;
        };
        let text = text.trim();
        if at_ms > end || text.len() > 4096 {
            continue;
        }
        lines.push(LyricLine {
            at_ms: Some(at_ms),
            until_ms: None,
            text: text.to_string(),
            words: entry
                .get("words")
                .and_then(|v| v.as_array())
                .and_then(|words| timed_words(words, text, at_ms, end))
                .unwrap_or_default(),
        });
    }
    lines.sort_by_key(|line| line.at_ms);
    lines
        .iter()
        .any(|line| !line.words.is_empty())
        .then_some(Lyrics {
            synced: true,
            lines,
        })
}

/// The words found one after another in `text` with times that only grow;
/// `None` when one of them breaks that.
fn timed_words(
    words: &[serde_json::Value],
    text: &str,
    line_ms: u64,
    end: u64,
) -> Option<Vec<LyricWord>> {
    let (mut at, mut time) = (0, line_ms);
    let mut timed = Vec::new();
    for word in words {
        let part = word.get("text")?.as_str()?.trim();
        if part.is_empty() {
            continue;
        }
        let from = at + text.get(at..)?.find(part)?;
        let start_ms = word.get("start")?.as_u64()?;
        let end_ms = word.get("end")?.as_u64()?;
        if start_ms < time || end_ms <= start_ms || end_ms > end {
            return None;
        }
        (at, time) = (from + part.len(), end_ms);
        timed.push(LyricWord {
            from,
            to: at,
            start_ms,
            end_ms,
        });
    }
    Some(timed)
}

/// Ask for the lyrics of `title` by `artist`: with timed words when
/// lrcmux has them, else LRCLIB's. Blocking: run it off the UI thread.
/// `Ok(None)`: the song has no lyrics there.
#[cfg(feature = "ui")]
pub fn fetch(title: &str, artist: &str, duration_secs: f64) -> Result<Option<Lyrics>, String> {
    let (title, artist) = (title.trim(), artist.trim());
    if title.is_empty() {
        return Ok(None);
    }
    std::thread::scope(|scope| {
        // Both at once: the words must not hold the plain lines back.
        let words = (!artist.is_empty() && duration_secs > 0.).then(|| {
            scope.spawn(|| {
                let length = (duration_secs.round() as u64).to_string();
                let query = [
                    ("title", title),
                    ("artist", artist),
                    ("duration", &length),
                    ("level", "word"),
                    ("format", "json"),
                ];
                let answer = ask("https://api.lrcmux.dev/get", &query, 2500).ok()??;
                parse_words(&answer, title, artist, duration_secs)
            })
        });
        let mut query = vec![("track_name", title)];
        if !artist.is_empty() {
            query.push(("artist_name", artist));
        }
        let lines = ask("https://lrclib.net/api/search", &query, 10_000);
        if let Some(words) = words.and_then(|words| words.join().ok().flatten()) {
            return Ok(Some(words));
        }
        Ok(lines?.and_then(|answer| pick(&answer, duration_secs)))
    })
}

/// One lyrics request; `None` when the service does not know the song.
#[cfg(feature = "ui")]
fn ask(
    url: &str,
    query: &[(&str, &str)],
    timeout_ms: u64,
) -> Result<Option<serde_json::Value>, String> {
    use std::io::Read;

    /// The answers are a few kilobytes a song; more is not lyrics.
    const MAX_BYTES: u64 = 2 * 1024 * 1024;
    let agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .timeout_global(Some(std::time::Duration::from_millis(timeout_ms)))
        .http_status_as_error(false)
        .build()
        .new_agent();
    let mut response = agent
        .get(url)
        .query_pairs(query.iter().copied())
        .header("User-Agent", format!("qiro/{}", crate::version::APP))
        .call()
        .map_err(|e| e.to_string())?;
    let status = response.status().as_u16();
    if status == 404 {
        return Ok(None);
    }
    if status != 200 {
        return Err(format!("HTTP {status}"));
    }
    let mut body = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(MAX_BYTES)
        .read_to_end(&mut body)
        .map_err(|e| e.to_string())?;
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lrc_lines_are_timed_and_sorted() {
        let lines = parse_lrc("[ar: Someone]\n[00:12.50]second\n[00:01.00][00:20]twice\nno stamp");
        let got: Vec<(u64, &str)> = lines
            .iter()
            .filter_map(|l| Some((l.at_ms?, l.text.as_str())))
            .collect();
        assert_eq!(
            got,
            vec![(1000, "twice"), (12500, "second"), (20000, "twice")]
        );
    }

    #[test]
    fn pick_prefers_timed_text_of_the_nearest_length() {
        let answer = serde_json::json!([
            { "duration": 300.0, "syncedLyrics": "[00:01.00]far", "plainLyrics": "far" },
            { "duration": 181.0, "syncedLyrics": "[00:01.00]near", "plainLyrics": "near" },
            { "duration": 180.0, "syncedLyrics": null, "plainLyrics": "plain only" },
        ]);
        let lyrics = pick(&answer, 180.).expect("lyrics");
        assert!(lyrics.synced);
        assert_eq!(lyrics.lines.first().map(|l| l.text.as_str()), Some("near"));
        assert_eq!(lyrics.current(500), None);
        assert_eq!(lyrics.current(1500), Some(0));
    }

    fn song(words: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "track": { "title": "Night  Drive", "artist": "Someone", "duration": 180 },
            "meta": { "level": "word" },
            "lines": [{ "text": "oh la la", "start": 1000, "words": words }],
        })
    }

    #[test]
    fn words_fill_the_line_as_they_are_sung() {
        let answer = song(serde_json::json!([
            { "text": "oh ", "start": 1000, "end": 1200 },
            { "text": "la ", "start": 1400, "end": 1600 },
            { "text": "la", "start": 1600, "end": 2000 },
        ]));
        let lyrics = parse_words(&answer, "night drive", "SOMEONE", 181.).expect("words");
        let words: Vec<(usize, usize)> = lyrics
            .lines
            .iter()
            .flat_map(|line| line.words.iter().map(|w| (w.from, w.to)))
            .collect();
        assert_eq!(words, vec![(0, 2), (3, 5), (6, 8)]);
        let at = |ms| (lyrics.progress(0, ms, 120) * 8.).round() as i32;
        assert_eq!(
            [at(900), at(1300), at(1500), at(1800), at(2500)],
            [0, 2, 4, 7, 8]
        );
    }

    #[test]
    fn words_of_another_recording_or_out_of_order_are_not_used() {
        let good = serde_json::json!([{ "text": "oh", "start": 1000, "end": 1200 }]);
        assert!(parse_words(&song(good.clone()), "night drive", "someone", 180.).is_some());
        assert!(parse_words(&song(good.clone()), "night drive", "someone", 190.).is_none());
        assert!(parse_words(&song(good), "another", "someone", 180.).is_none());
        let back = serde_json::json!([
            { "text": "oh", "start": 1500, "end": 1700 },
            { "text": "la", "start": 1200, "end": 1300 },
        ]);
        assert!(parse_words(&song(back), "night drive", "someone", 180.).is_none());
    }

    #[test]
    fn a_line_without_timed_words_ends_before_the_next() {
        let lyrics = Lyrics {
            synced: true,
            lines: parse_lrc("[00:01.00]a rather long line of a song\n[00:02.00]next"),
        };
        assert_eq!(lyrics.progress(0, 500, 120), 0.);
        assert!(lyrics.progress(0, 1300, 120) < 0.6);
        assert_eq!(lyrics.progress(0, 1850, 0), 1.);
    }

    #[test]
    fn pick_falls_back_to_plain_text() {
        let answer = serde_json::json!([{ "duration": 100.0, "plainLyrics": "a\nb" }]);
        let lyrics = pick(&answer, 200.).expect("lyrics");
        assert!(!lyrics.synced);
        assert_eq!(lyrics.lines.len(), 2);
        assert_eq!(pick(&serde_json::json!([]), 1.), None);
    }
}
