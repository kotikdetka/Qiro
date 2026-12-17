//! Song lyrics from LRCLIB (`https://lrclib.net`), as Qiro's lyrics
//! panel finds them (`qiro/music/qiro_lyrics.cpp`): a search by
//! title and artist, the variant whose length is nearest the track's, its
//! timed (LRC) text when there is one, else the plain text.
//!
//! Only the title, the artist and the length leave the machine; nothing is
//! logged about the track.
#![deny(clippy::indexing_slicing)]

/// One line of lyrics; `at_ms` is when it is sung (0 for plain text).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LyricLine {
    pub at_ms: u64,
    pub text: String,
}

/// A song's lyrics: timed lines, or plain ones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lyrics {
    pub synced: bool,
    pub lines: Vec<LyricLine>,
}

impl Lyrics {
    /// The line being sung at `pos_ms`: the last one that started.
    pub fn current(&self, pos_ms: u64) -> Option<usize> {
        if !self.synced {
            return None;
        }
        self.lines.iter().rposition(|line| line.at_ms <= pos_ms)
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
            at_ms,
            text: text.to_string(),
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
                        at_ms: 0,
                        text: line.trim().to_string(),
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

/// Ask LRCLIB for the lyrics of `title` by `artist`. Blocking: run it off
/// the UI thread. `Ok(None)`: the song has no lyrics there.
#[cfg(feature = "ui")]
pub fn fetch(title: &str, artist: &str, duration_secs: f64) -> Result<Option<Lyrics>, String> {
    use std::io::Read;

    /// LRCLIB's answers are a few kilobytes a song; more is not lyrics.
    const MAX_BYTES: u64 = 2 * 1024 * 1024;
    if title.trim().is_empty() {
        return Ok(None);
    }
    let agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .timeout_global(Some(std::time::Duration::from_secs(10)))
        .http_status_as_error(false)
        .build()
        .new_agent();
    let mut request = agent
        .get("https://lrclib.net/api/search")
        .query("track_name", title.trim())
        .header("User-Agent", format!("qiro/{}", crate::version::APP));
    if !artist.trim().is_empty() {
        request = request.query("artist_name", artist.trim());
    }
    let mut response = request.call().map_err(|e| e.to_string())?;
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
    let answer: serde_json::Value = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    Ok(pick(&answer, duration_secs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lrc_lines_are_timed_and_sorted() {
        let lines = parse_lrc("[ar: Someone]\n[00:12.50]second\n[00:01.00][00:20]twice\nno stamp");
        let got: Vec<(u64, &str)> = lines.iter().map(|l| (l.at_ms, l.text.as_str())).collect();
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

    #[test]
    fn pick_falls_back_to_plain_text() {
        let answer = serde_json::json!([{ "duration": 100.0, "plainLyrics": "a\nb" }]);
        let lyrics = pick(&answer, 200.).expect("lyrics");
        assert!(!lyrics.synced);
        assert_eq!(lyrics.lines.len(), 2);
        assert_eq!(pick(&serde_json::json!([]), 1.), None);
    }
}
