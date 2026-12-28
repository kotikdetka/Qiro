//! Asking the services for a song's lyrics, and keeping their answers.

use super::names::{self, Name};
use super::{Lyrics, parse_words, pick};
use std::path::Path;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

const LINES: &str = "https://lrclib.net/api";
const WORDS: &str = "https://api.lrcmux.dev/get";
/// Songs whose lyrics are kept on disk.
const KEEP: usize = 500;
/// Two files of one song differ in length by no more.
const SAME_SECS: f64 = 3.;

/// A song's lyrics on disk, for a recording this long.
#[derive(serde::Serialize, serde::Deserialize)]
struct Kept {
    seconds: f64,
    lyrics: Lyrics,
}

/// The best answer so far, told as soon as it comes.
struct Best<'a> {
    kept: Mutex<Option<Lyrics>>,
    tell: &'a (dyn Fn(&Lyrics) + Sync),
}

impl Best<'_> {
    fn offer(&self, lyrics: Lyrics) {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.as_ref().is_none_or(|old| rank(old) < rank(&lyrics)) {
            (self.tell)(&lyrics);
            *kept = Some(lyrics);
        }
    }

    fn timed(&self) -> bool {
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.as_ref().is_some_and(|lyrics| lyrics.synced)
    }
}

/// Timed words over timed lines over plain ones.
fn rank(lyrics: &Lyrics) -> u8 {
    let words = lyrics.lines.iter().any(|line| !line.words.is_empty());
    u8::from(lyrics.synced) + u8::from(words)
}

/// The lyrics of `title` by `artist`: kept under `root` from before, or
/// from the services, all asked at once. `early` hears each answer better
/// than the last as it comes, the final one too. Blocking: run it off the
/// UI thread. `Ok(None)`: the song has no lyrics there.
pub fn fetch(
    root: Option<&Path>,
    title: &str,
    artist: &str,
    seconds: f64,
    early: &(dyn Fn(&Lyrics) + Sync),
) -> Result<Option<Lyrics>, String> {
    if title.trim().is_empty() {
        return Ok(None);
    }
    // One file for every length of the song: a player's and a file's own
    // length differ by a moment.
    let path = root.and_then(|root| crate::speech::kept_in(root, "lyrics", title, artist, 0.));
    if let Some(kept) = path.as_deref().and_then(read_kept)
        && (kept.seconds - seconds).abs() <= SAME_SECS
    {
        return Ok(Some(kept.lyrics));
    }
    let names = names::candidates(title, artist);
    let best = Best {
        kept: Mutex::new(None),
        tell: early,
    };
    let (words, lines) = std::thread::scope(|scope| {
        let words = scope.spawn(|| ask_words(&names, seconds, &best));
        let lines: Vec<_> = names
            .iter()
            .map(|name| scope.spawn(|| ask_lines(name, seconds, &best)))
            .collect();
        let gone = |_| Err("lyrics: a request panicked".to_string());
        let words = words.join().unwrap_or_else(gone);
        let lines: Result<Vec<()>, String> = lines
            .into_iter()
            .map(|asked| asked.join().unwrap_or_else(gone))
            .collect();
        (words, lines)
    });
    let found = best
        .kept
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner);
    let Some(lyrics) = found else {
        return lines.map(|_| None);
    };
    // Kept only when no service may have something better.
    if (rank(&lyrics) == 2 || (words.is_ok() && lines.is_ok()))
        && let Some(path) = path
    {
        let kept = Kept { seconds, lyrics };
        crate::speech::keep_json(&path, &kept, KEEP);
        return Ok(Some(kept.lyrics));
    }
    Ok(Some(lyrics))
}

fn read_kept(path: &Path) -> Option<Kept> {
    crate::speech::read_json(path)
}

fn ask_words(names: &[Name], seconds: f64, best: &Best) -> Result<(), String> {
    let Some(name) = names.iter().find(|name| !name.artist.is_empty()) else {
        return Ok(());
    };
    if seconds <= 0. {
        return Ok(());
    }
    let length = (seconds.round() as u64).to_string();
    let query = [
        ("title", name.title.as_str()),
        ("artist", &name.artist),
        ("duration", &length),
        ("level", "word"),
        ("format", "json"),
    ];
    let answer = ask(WORDS, &query, Duration::from_millis(3500))?;
    if let Some(lyrics) = answer.and_then(|answer| parse_words(&answer, names, seconds)) {
        best.offer(lyrics);
    }
    Ok(())
}

/// The exact song first: that answer is a tenth of a search's.
fn ask_lines(name: &Name, seconds: f64, best: &Best) -> Result<(), String> {
    let wait = Duration::from_secs(8);
    if !name.artist.is_empty() && seconds > 0. {
        let length = (seconds.round() as u64).to_string();
        let query = [
            ("track_name", name.title.as_str()),
            ("artist_name", &name.artist),
            ("duration", &length),
        ];
        // An error here is the search's to repeat.
        if let Ok(Some(song)) = ask(&format!("{LINES}/get"), &query, wait)
            && let Some(lyrics) = pick(&serde_json::Value::Array(vec![song]), seconds)
        {
            best.offer(lyrics);
        }
        if best.timed() {
            return Ok(());
        }
    }
    let mut query = vec![("track_name", name.title.as_str())];
    if !name.artist.is_empty() {
        query.push(("artist_name", names::lead(&name.artist)));
    }
    let answer = ask(&format!("{LINES}/search"), &query, wait)?;
    if let Some(lyrics) = answer.and_then(|answer| pick(&answer, seconds)) {
        best.offer(lyrics);
    }
    Ok(())
}

/// One request; `None` when the service does not know the song. The
/// connections are kept: a new one takes longer than the answer.
fn ask(
    url: &str,
    query: &[(&str, &str)],
    wait: Duration,
) -> Result<Option<serde_json::Value>, String> {
    use std::io::Read;

    /// The answers are a few kilobytes a song; more is not lyrics.
    const MAX_BYTES: u64 = 2 * 1024 * 1024;
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    let agent = AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .http_status_as_error(false)
            .max_idle_age(Duration::from_secs(60))
            .build()
            .new_agent()
    });
    let mut response = agent
        .get(url)
        .config()
        .timeout_global(Some(wait))
        .build()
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
    use crate::lyrics::{LyricLine, LyricWord};

    fn lyrics(synced: bool, words: bool) -> Lyrics {
        let word = LyricWord {
            from: 0,
            to: 2,
            start_ms: 1,
            end_ms: 2,
        };
        Lyrics {
            synced,
            lines: vec![LyricLine {
                text: "oh".into(),
                words: if words { vec![word] } else { Vec::new() },
                ..LyricLine::default()
            }],
        }
    }

    #[test]
    fn only_a_better_answer_is_told() {
        let told = Mutex::new(Vec::new());
        let tell = |lyrics: &Lyrics| {
            if let Ok(mut told) = told.lock() {
                told.push(rank(lyrics));
            }
        };
        let best = Best {
            kept: Mutex::new(None),
            tell: &tell,
        };
        for (synced, words) in [(false, false), (true, true), (true, false), (true, true)] {
            best.offer(lyrics(synced, words));
        }
        assert!(best.timed());
        assert_eq!(told.into_inner().ok(), Some(vec![0, 2]));
    }

    #[test]
    fn a_kept_song_needs_no_service() {
        let root = std::env::temp_dir().join(format!("qiro-lyrics-{}", std::process::id()));
        let path = crate::speech::kept_in(&root, "lyrics", "Song", "Someone", 0.).expect("path");
        let kept = Kept {
            seconds: 180.,
            lyrics: lyrics(true, true),
        };
        crate::speech::keep_json(&path, &kept, KEEP);
        let got = fetch(Some(&root), "Song", "Someone", 181.4, &|_| {});
        assert_eq!(got, Ok(Some(kept.lyrics)));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `cargo test --features ui --lib messy_titles -- --ignored --nocapture`
    #[test]
    #[ignore = "asks the real services"]
    fn messy_titles_are_found() {
        for (title, artist, seconds) in [
            ("Кино - Группа крови (Official Audio)", "MusicLover", 286.),
            ("Miyagi - Captain.mp3", "uploader", 214.),
            ("Кино - Группа крови (slowed + reverb)", "x", 340.),
            ("01. Queen - Bohemian Rhapsody [HD]", "", 354.),
            ("Blinding Lights", "The Weeknd", 200.),
        ] {
            let at = std::time::Instant::now();
            let got = fetch(None, title, artist, seconds, &|lyrics| {
                println!("  {title}: rank {} at {:?}", rank(lyrics), at.elapsed());
            });
            println!(
                "{title}: {:?} in {:?}",
                got.map(|l| l.map(|l| rank(&l))),
                at.elapsed()
            );
        }
    }
}
