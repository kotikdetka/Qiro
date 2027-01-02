//! A track's audio into a file the player can open: the best stream first,
//! a segmented one joined. The files stay as a cache of a limited size.

use super::http::safe_url;
use super::{Client, Error, Result, Stream, Track};
use crate::json_access::JsonExt as _;
use std::path::{Path, PathBuf};

const MAX_FILE: u64 = 200 * 1024 * 1024;
const MAX_CACHE: u64 = 1024 * 1024 * 1024;
const MAX_CACHED_FILES: usize = 400;
/// A track nobody played for this long goes, as Telegram's files do.
const KEEP_FOR: std::time::Duration =
    std::time::Duration::from_secs(crate::storage_limits::DEFAULT_KEEP as u64);
const MAX_SEGMENTS: usize = 512;
/// Segments asked at once.
const AT_ONCE: usize = 6;

impl Client {
    /// Where the audio files are.
    pub fn audio_dir(&self) -> PathBuf {
        self.dir.join("audio")
    }

    fn cached_audio(&self, id: &str) -> Option<PathBuf> {
        ["m4a", "mp3"]
            .iter()
            .map(|ext| self.audio_dir().join(format!("{id}.{ext}")))
            .find(|path| path.is_file())
    }

    /// The track's audio file, downloaded unless it is here already.
    pub fn audio(&self, track: &Track) -> Result<PathBuf> {
        let id = super::parse::numeric_id(&track.id).ok_or(Error::NoStream)?;
        if let Some(path) = self.cached_audio(&id) {
            // The oldest used go first; a failed touch only ages the file.
            let _ = std::fs::File::options()
                .append(true)
                .open(&path)
                .and_then(|f| f.set_modified(std::time::SystemTime::now()));
            return Ok(path);
        }
        let first = match self.first_stream(track, &id) {
            Ok(path) => return Ok(path),
            Err(error) => error,
        };
        // The streams of a kept track grow old: ask for the track again.
        let Some(fresh) = self.track(&id)? else {
            return Err(first);
        };
        let same = fresh.authorization == track.authorization;
        let fresh = Track {
            streams: fresh
                .streams
                .iter()
                .filter(|s| !(same && track.streams.iter().any(|old| old.url == s.url)))
                .cloned()
                .collect(),
            ..fresh
        };
        self.first_stream(&fresh, &id).map_err(|_| first)
    }

    /// The first stream that loads, best first.
    fn first_stream(&self, track: &Track, id: &str) -> Result<PathBuf> {
        let mut first = None;
        for stream in &track.streams {
            match self.load(stream, &track.authorization) {
                Ok(bytes) => return self.keep(id, stream, &bytes),
                Err(error) => {
                    first.get_or_insert(error);
                }
            }
        }
        Err(first.unwrap_or(Error::NoStream))
    }

    fn load(&self, stream: &Stream, authorization: &str) -> Result<Vec<u8>> {
        let answer = self.json(&stream.url, &[("track_authorization", authorization)])?;
        let url = answer
            .at("url")
            .as_str()
            .filter(|url| safe_url(url))
            .ok_or(Error::NoStream)?;
        if !stream.hls {
            return self.bytes(url, MAX_FILE);
        }
        let list = self.bytes(url, 4 * 1024 * 1024)?;
        let parts = segments(&String::from_utf8_lossy(&list), url).ok_or(Error::NoStream)?;
        let mut whole = Vec::new();
        for batch in parts.chunks(AT_ONCE) {
            let answers: Vec<Result<Vec<u8>>> = std::thread::scope(|scope| {
                let asked: Vec<_> = batch
                    .iter()
                    .map(|part| scope.spawn(move || self.bytes(part, MAX_FILE)))
                    .collect();
                asked
                    .into_iter()
                    .map(|a| {
                        a.join()
                            .unwrap_or_else(|_| Err(Error::Failed("segment".into())))
                    })
                    .collect()
            });
            for bytes in answers {
                whole.extend(bytes?);
            }
            if whole.len() as u64 > MAX_FILE {
                return Err(Error::Failed("size".into()));
            }
        }
        Ok(whole)
    }

    fn keep(&self, id: &str, stream: &Stream, bytes: &[u8]) -> Result<PathBuf> {
        let dir = self.audio_dir();
        let path = dir.join(format!("{id}.{}", if stream.aac { "m4a" } else { "mp3" }));
        crate::settings::write_bytes_atomic(&path, bytes)
            .map_err(|e| Error::Failed(e.to_string()))?;
        trim(&dir, Some(&path));
        Ok(path)
    }
}

/// The addresses of an HLS list in order, its init segment first. `None`
/// when one is not SoundCloud's or there are none.
pub(super) fn segments(list: &str, base: &str) -> Option<Vec<String>> {
    let mut parts = Vec::new();
    for line in list.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let address = if let Some(map) = line.strip_prefix("#EXT-X-MAP:") {
            map.split_once("URI=\"")?.1.split('"').next()?
        } else if line.starts_with('#') {
            continue;
        } else {
            line
        };
        let url = join(base, address);
        if !safe_url(&url) || parts.len() >= MAX_SEGMENTS {
            return None;
        }
        parts.push(url);
    }
    (!parts.is_empty()).then_some(parts)
}

/// `address` seen from the page `base`.
fn join(base: &str, address: &str) -> String {
    if address.contains("://") {
        return address.to_string();
    }
    let page = base.split(['?', '#']).next().unwrap_or(base);
    if address.starts_with('/') {
        let host = super::http::host_of(base).unwrap_or("");
        return format!("https://{host}{address}");
    }
    let folder = page.rsplit_once('/').map_or(page, |(folder, _)| folder);
    format!("{folder}/{address}")
}

/// Drops the longest unused files over the cache's limits, never `keep`.
/// Once per run: songs over the limits go even if the music page is never
/// opened again. Off the calling thread.
pub fn sweep_audio() {
    let Some(root) = crate::settings::safe_app_root() else {
        return;
    };
    let _ = crate::thread_guard::spawn_guarded("qiro-music-sweep", move || {
        trim(&root.join("soundcloud").join("audio"), None);
    });
}

pub(super) fn trim(dir: &Path, keep: Option<&Path>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<_> = entries
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok().filter(|m| m.is_file())?;
            Some((meta.modified().ok()?, meta.len(), e.path()))
        })
        .collect();
    files.sort_by_key(|(used, ..)| std::cmp::Reverse(*used));
    let now = std::time::SystemTime::now();
    let mut size = 0;
    for (index, (used, len, path)) in files.iter().enumerate() {
        size += len;
        // A clock set back makes a file look new, never old.
        let old = now.duration_since(*used).is_ok_and(|age| age > KEEP_FOR);
        if (old || size > MAX_CACHE || index >= MAX_CACHED_FILES) && Some(path.as_path()) != keep {
            // In use on Windows: goes with the next trim.
            let _ = std::fs::remove_file(path);
        }
    }
}
