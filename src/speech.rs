//! Speech recognition on this device: the words of a song, for its karaoke,
//! and the text of a voice message. The recognizer and its models are
//! compiled in (`third_party/tinyasr`); no sound leaves the computer.
//!
//! What was heard in a song is kept on disk, so a song is listened to once.
//! Everything here blocks: run it off the UI thread.
#![deny(clippy::indexing_slicing)]

use crate::lyrics::Heard;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use tinyasr::{DEFAULT_BEAM, Files, Models, Transcription};

/// The sample rate of the sound to recognize (mono).
pub const RATE: u32 = tinyasr::SAMPLE_RATE;
/// Longer music is a mix, not a song.
pub const MAX_SONG_SECS: f64 = 20. * 60.;

/// Transcripts kept on disk, and the size nothing sensible exceeds.
const KEEP: usize = 96;
const MAX_BYTES: u64 = 1024 * 1024;

fn load() -> Option<Models> {
    Models::load(Files {
        asr: include_bytes!("../third_party/tinyasr/models/en-ru-uk.tzf"),
        vad: include_bytes!("../third_party/tinyasr/models/silero_vad.onnx"),
    })
    .inspect_err(|error| log::warn!("speech: models: {error}"))
    .ok()
}

/// Half the processors: the music goes on playing.
fn threads() -> usize {
    let all = std::thread::available_parallelism().map_or(2, |n| n.get());
    (all / 2).clamp(1, 8)
}

/// A song listened to up to a point: where to go on, and its words so far.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Part {
    next: usize,
    words: Vec<Heard>,
}

/// The words of a song. `progress` runs from 0 to 1000 while it is listened
/// to, and `so_far` gets the words from its beginning each time there are
/// more of them. What was heard before a cancel stays beside `kept` for the next time.
/// `None`: cancelled, or the recognizer broke.
pub fn song(
    sound: &[f32],
    title: &str,
    kept: Option<&Path>,
    cancelled: &AtomicBool,
    progress: &AtomicU32,
    so_far: &(dyn Fn(Vec<Heard>) + Sync),
) -> Option<Vec<Heard>> {
    crate::thread_guard::run_guarded(|| {
        let models = load()?.for_songs();
        let part = kept.map(|path| path.with_extension("part"));
        let Part {
            next: first,
            mut words,
        } = part
            .as_deref()
            .and_then(read_json::<Part>)
            .unwrap_or_default();
        let song = Transcription::new_music(&models, sound, languages(title), DEFAULT_BEAM);
        let before = words.clone();
        if !before.is_empty() {
            so_far(before.clone());
        }
        let (more, stopped) = song.music_parallel(threads(), first, &|part, more| {
            progress.fetch_max((part * 1000.) as u32, Ordering::Relaxed);
            if let Some(more) = more {
                let more = more.iter().cloned().map(heard);
                so_far(before.iter().cloned().chain(more).collect());
            }
            !cancelled.load(Ordering::Relaxed)
        });
        words.extend(more.into_iter().map(heard));
        if let Some(next) = stopped {
            if let Some(part) = part.filter(|_| next > first) {
                keep_json(&part, &Part { next, words }, KEEP);
            }
            return None;
        }
        if let Some(kept) = kept {
            keep_json(kept, &words, KEEP);
        }
        if let Some(part) = part {
            let _ = std::fs::remove_file(part);
        }
        Some(words)
    })?
}

/// The text of a voice message, empty when nobody speaks in it. `None`:
/// cancelled, or the recognizer broke.
pub fn voice(sound: &[f32], cancelled: &AtomicBool) -> Option<String> {
    crate::thread_guard::run_guarded(|| {
        let mut models = load()?;
        models.set_threads(threads().min(4));
        let mut text = String::new();
        for words in Transcription::new(&models, sound, &["ru", "en"], DEFAULT_BEAM) {
            if cancelled.load(Ordering::Relaxed) {
                return None;
            }
            for word in words {
                if !text.is_empty() && !word.join {
                    text.push(' ');
                }
                text.push_str(&word.text);
            }
        }
        Some(text)
    })?
}

fn heard(word: tinyasr::Word) -> Heard {
    let ms = |seconds: f32| (f64::from(seconds.max(0.)) * 1000.).round() as u64;
    Heard {
        start_ms: ms(word.start),
        end_ms: ms(word.end),
        text: crate::lyrics::in_english(&word.text),
        join: word.join,
    }
}

/// The languages a song may be in, by its title: what is in brackets there
/// is about the recording, not the song.
fn languages(title: &str) -> &'static [&'static str] {
    let name = match title.find(['(', '[']) {
        Some(at) if at > 0 => title.get(..at).unwrap_or(title),
        _ => title,
    }
    .to_lowercase();
    let russian = name.contains(['ы', 'э', 'ъ', 'ё']);
    let ukrainian = name.contains(['і', 'ї', 'є', 'ґ']);
    if russian != ukrainian {
        if russian { &["ru"] } else { &["uk"] }
    } else if name.contains(|ch| ('\u{400}'..='\u{52F}').contains(&ch)) {
        &["ru", "uk"]
    } else {
        &["en", "ru", "uk"]
    }
}

/// Where the words of one song are kept; the name says nothing about it.
/// `None` for a song without a title: another one could take its words.
pub fn kept_at(root: &Path, title: &str, artist: &str, seconds: f64) -> Option<PathBuf> {
    // «heard» holds what versions before `Models::for_songs` heard.
    kept_in(root, "heard2", title, artist, seconds)
}

pub(crate) fn kept_in(
    root: &Path,
    folder: &str,
    title: &str,
    artist: &str,
    seconds: f64,
) -> Option<PathBuf> {
    use sha2::{Digest, Sha256};
    use std::fmt::Write;
    if title.trim().is_empty() {
        return None;
    }
    let key = format!("1\0{title}\0{artist}\0{}", seconds.round());
    let mut name = String::new();
    for byte in Sha256::digest(key.as_bytes()).iter().take(16) {
        let _ = write!(name, "{byte:02x}");
    }
    Some(root.join(folder).join(name + ".json"))
}

pub fn read_kept(path: &Path) -> Option<Vec<Heard>> {
    read_json(path)
}

pub(crate) fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    if std::fs::metadata(path).ok()?.len() > MAX_BYTES {
        return None;
    }
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// Keep `value`, and of its folder only the `keep` newest songs.
pub(crate) fn keep_json(path: &Path, value: &impl Serialize, keep: usize) {
    let Ok(bytes) = serde_json::to_vec(value) else {
        return;
    };
    if bytes.len() as u64 > MAX_BYTES || crate::settings::write_bytes_atomic(path, &bytes).is_err()
    {
        return;
    }
    let Some(entries) = path.parent().and_then(|dir| std::fs::read_dir(dir).ok()) else {
        return;
    };
    let mut files: Vec<_> = entries
        .flatten()
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    files.sort_by_key(|file| std::cmp::Reverse(file.0));
    for (_, old) in files.into_iter().skip(keep) {
        let _ = std::fs::remove_file(old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_tells_the_language() {
        assert_eq!(languages("Мы (feat. Їжак)"), ["ru"]);
        assert_eq!(languages("Їхали козаки"), ["uk"]);
        assert_eq!(languages("Город"), ["ru", "uk"]);
        assert_eq!(languages("Night Drive"), ["en", "ru", "uk"]);
        assert_eq!(languages("(Intro)"), ["en", "ru", "uk"]);
    }

    #[test]
    fn the_models_load_and_silence_has_no_words() {
        let silence = vec![0.; RATE as usize];
        assert_eq!(
            voice(&silence, &AtomicBool::new(false)),
            Some(String::new())
        );
    }

    #[test]
    fn a_kept_song_reads_back() {
        let root = std::env::temp_dir().join(format!("qiro-heard-{}", std::process::id()));
        let path = kept_at(&root, "Город", "Кто-то", 180.4).expect("path");
        assert_eq!(kept_at(&root, "Город", "Кто-то", 179.6), Some(path.clone()));
        assert_ne!(kept_at(&root, "Город", "Другой", 180.4), Some(path.clone()));
        assert_eq!(kept_at(&root, " ", "", 180.), None);
        let words = vec![Heard {
            start_ms: 1,
            end_ms: 2,
            text: "Город".into(),
            join: false,
        }];
        keep_json(&path, &words, KEEP);
        assert_eq!(read_kept(&path), Some(words.clone()));
        let (part, half) = (path.with_extension("part"), Part { next: 3, words });
        keep_json(&part, &half, KEEP);
        assert_eq!(read_json(&part), Some(half));
        let _ = std::fs::remove_dir_all(&root);
    }
}
