//! Media files that play while TDLib still downloads them.
//!
//! TDLib writes a download into one temporary file and reports which bytes
//! of it are readable. The reducer files those reports here
//! ([`note_file`]); a player opens the path with [`source`] and gets a
//! [`Reader`] that waits for bytes that are not there yet and asks for them
//! ([`take_wanted`], sent by the poll loop as `downloadFile` with an
//! offset). The path a player holds stays good after the download ends and
//! TDLib moves the file: it resolves to the finished one.
#![deny(clippy::indexing_slicing)]

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use crate::ids::FileId;
use crate::locks::lock_or_recover as lock;
use crate::telegram::envelope::ParsedFile;

/// Smaller files land before a player would have opened them.
const MIN_SIZE: u64 = 1024 * 1024;
/// How much of the start must be there before a player opens the file, and
/// how far ahead of the audio thread the bytes must reach.
pub const HEAD: u64 = 256 * 1024;
/// A read this close past what the running download has reached waits for
/// it; one further off moves the download there.
const NEAR: u64 = 1024 * 1024;
/// Files remembered: the growing ones, and the finished ones players may
/// still name by their old path.
const KEEP: usize = 64;
/// How often a waiting reader looks whether its player gave up.
const TICK: Duration = Duration::from_millis(100);
/// Ticks a reader waits on a download that stopped before it gives up.
const STOPPED_TICKS: u32 = 300;

#[derive(Debug, PartialEq, Eq)]
enum Stage {
    /// The download runs.
    Growing,
    /// It stopped short; a reader that needs more asks for it again.
    Stopped,
    /// TDLib dropped the partial file.
    Gone,
    /// All of it is at this path.
    Complete(PathBuf),
}

#[derive(Debug)]
struct State {
    stage: Stage,
    /// The readable bytes: sorted, apart from each other.
    ready: Vec<Range<u64>>,
    /// Where the running download began and how far it got.
    heading: Range<u64>,
    /// Where a reader needs the download to go.
    wanted: Option<u64>,
}

/// One tracked file.
#[derive(Debug)]
pub struct Growing {
    file_id: FileId,
    path: PathBuf,
    /// `path` as `canonicalize` spells it, which is what the sandbox check
    /// hands to players.
    canonical: Option<PathBuf>,
    len: u64,
    /// Its first bytes say `.gif`: decoded whole, never while it grows.
    is_gif: OnceLock<bool>,
    state: Mutex<State>,
    changed: Condvar,
}

static FILES: Mutex<Vec<Arc<Growing>>> = Mutex::new(Vec::new());

fn find(path: &Path) -> Option<Arc<Growing>> {
    lock(&FILES)
        .iter()
        .find(|file| file.path == path || file.canonical.as_deref() == Some(path))
        .cloned()
}

fn add_range(ranges: &mut Vec<Range<u64>>, mut new: Range<u64>) {
    if new.is_empty() {
        return;
    }
    ranges.retain(|old| {
        let apart = old.end < new.start || new.end < old.start;
        if !apart {
            new = old.start.min(new.start)..old.end.max(new.end);
        }
        apart
    });
    ranges.push(new);
    ranges.sort_by_key(|range| range.start);
}

/// File TDLib's latest word on a file. `previous` is the path it had until
/// now: a finished download moved away from it.
pub(crate) fn note_file(previous: Option<&str>, file: &ParsedFile) {
    let path = file.local.path();
    if let Some(previous) = previous.filter(|previous| !previous.is_empty() && *previous != path)
        && let Some(entry) = find(Path::new(previous))
    {
        entry.set_stage(match file.usable_path() {
            Some(done) => Stage::Complete(PathBuf::from(done)),
            None => Stage::Gone,
        });
        return;
    }
    if path.is_empty() {
        return;
    }
    let entry = find(Path::new(path));
    if file.local.is_downloading_active() {
        let len = u64::try_from(file.display_size()).unwrap_or(0);
        if len < MIN_SIZE {
            return;
        }
        entry
            .filter(|entry| entry.len == len)
            .unwrap_or_else(|| track(file.id, Path::new(path), len))
            .grew(file.local.ready_range());
    } else if let Some(entry) = entry {
        entry.set_stage(if file.usable_path().is_some() {
            Stage::Complete(PathBuf::from(path))
        } else {
            Stage::Stopped
        });
    }
}

fn track(file_id: FileId, path: &Path, len: u64) -> Arc<Growing> {
    let entry = Arc::new(Growing {
        file_id,
        path: path.to_path_buf(),
        canonical: std::fs::canonicalize(path).ok(),
        len,
        is_gif: OnceLock::new(),
        state: Mutex::new(State {
            stage: Stage::Growing,
            ready: Vec::new(),
            heading: 0..0,
            wanted: None,
        }),
        changed: Condvar::new(),
    });
    let mut files = lock(&FILES);
    files.retain(|file| file.path != path);
    if files.len() >= KEEP {
        files.remove(0);
    }
    files.push(entry.clone());
    entry
}

/// `path` as a download of `len` bytes with `ready` readable, whatever its
/// size.
#[cfg(test)]
pub(crate) fn track_for_test(path: &Path, len: u64, ready: Range<u64>) -> Arc<Growing> {
    let entry = track(FileId(990_000), path, len);
    entry.grew(ready);
    entry
}

/// Whether a player can open `path` now: enough of its start is there.
pub fn can_start(path: &str) -> bool {
    // shortcut: AVPlayer reads whole files only, so on macOS nothing starts
    // early; give it a resource loader when macOS needs this too.
    !cfg!(target_os = "macos")
        && !path.is_empty()
        && find(Path::new(path)).is_some_and(|file| {
            let enough = {
                let state = lock(&file.state);
                match state.stage {
                    Stage::Complete(_) => return true,
                    Stage::Gone => return false,
                    Stage::Growing | Stage::Stopped => {
                        covered(&state.ready, 0) >= HEAD.min(file.len)
                    }
                }
            };
            enough && !*file.is_gif.get_or_init(|| starts_as_gif(&file.path))
        })
}

fn starts_as_gif(path: &Path) -> bool {
    let mut magic = [0; 4];
    File::open(path)
        .and_then(|mut file| file.read_exact(&mut magic))
        .is_ok_and(|()| &magic == b"GIF8")
}

/// Where the readable run holding `at` ends (`at` itself when it is not
/// readable).
fn covered(ready: &[Range<u64>], at: u64) -> u64 {
    ready
        .iter()
        .find(|range| range.contains(&at))
        .map_or(at, |range| range.end)
}

/// The downloads readers wait on, as (file, offset), of the files `ours`
/// accepts (each account's poll loop asks for its own). Each is given once.
pub fn take_wanted(ours: impl Fn(FileId, &Path) -> bool) -> Vec<(FileId, u64)> {
    let files: Vec<_> = lock(&FILES).clone();
    files
        .iter()
        .filter_map(|file| {
            let mut state = lock(&file.state);
            state.wanted?;
            if !ours(file.file_id, &file.path) {
                return None;
            }
            let at = state.wanted.take()?;
            state.heading = at..at;
            Some((file.file_id, at))
        })
        .collect()
}

/// What a player reads for `path`.
pub enum Source {
    /// A file that is all there, at this path.
    Whole(PathBuf),
    Growing(Arc<Growing>),
}

pub fn source(path: &Path) -> Source {
    let Some(file) = find(path) else {
        return Source::Whole(path.to_path_buf());
    };
    if let Stage::Complete(done) = &lock(&file.state).stage {
        return Source::Whole(done.clone());
    }
    Source::Growing(file)
}

/// Asked while a read waits: true gives up on it.
pub type Cancelled = Box<dyn Fn() -> bool + Send + Sync>;

impl Growing {
    fn set_stage(&self, stage: Stage) {
        lock(&self.state).stage = stage;
        self.changed.notify_all();
    }

    fn grew(&self, range: Range<u64>) {
        let mut state = lock(&self.state);
        state.stage = Stage::Growing;
        add_range(&mut state.ready, range.clone());
        state.heading = range;
        drop(state);
        self.changed.notify_all();
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn reader(self: &Arc<Self>, cancelled: Cancelled) -> io::Result<Reader> {
        let file = File::open(&self.path).or_else(|err| match &lock(&self.state).stage {
            // It finished and moved since `source` looked.
            Stage::Complete(done) => File::open(done),
            _ => Err(err),
        })?;
        Ok(Reader {
            file,
            growing: self.clone(),
            at: Arc::new(AtomicU64::new(0)),
            cancelled,
        })
    }

    /// Have the download go to `at` unless it is on its way there.
    fn want(&self, state: &mut State, at: u64) {
        let near = state.heading.start <= at && at <= state.heading.end.saturating_add(NEAR);
        if (state.stage == Stage::Growing && near) || state.wanted == Some(at) {
            return;
        }
        state.wanted = Some(at);
        crate::wake::UPDATES.poke();
    }

    /// Whether the next [`HEAD`] bytes from `at` are there; asks for them
    /// when not. Never waits: for the audio thread.
    pub fn ahead(&self, at: u64) -> bool {
        let mut state = lock(&self.state);
        if matches!(state.stage, Stage::Complete(_) | Stage::Gone) || at >= self.len {
            return true;
        }
        let end = covered(&state.ready, at);
        if end >= at.saturating_add(HEAD).min(self.len) {
            return true;
        }
        self.want(&mut state, end);
        false
    }

    /// Wait until `at` is readable; the end of the readable run.
    fn wait_for(&self, at: u64, cancelled: &Cancelled) -> io::Result<u64> {
        let mut state = lock(&self.state);
        let mut stopped = 0;
        loop {
            match state.stage {
                Stage::Complete(_) => return Ok(self.len),
                Stage::Gone => return Err(io::ErrorKind::NotFound.into()),
                Stage::Growing => stopped = 0,
                Stage::Stopped => stopped += 1,
            }
            let end = covered(&state.ready, at);
            if end > at {
                return Ok(end);
            }
            if stopped > STOPPED_TICKS {
                return Err(io::ErrorKind::TimedOut.into());
            }
            self.want(&mut state, at);
            // The player's own lock may be behind the check.
            drop(state);
            if cancelled() {
                return Err(io::Error::other("cancelled"));
            }
            state = lock(&self.state);
            if covered(&state.ready, at) > at || matches!(state.stage, Stage::Complete(_)) {
                continue;
            }
            state = self
                .changed
                .wait_timeout(state, TICK)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

/// A growing file and where a reader stands in it.
pub type ReadPlace = (Arc<Growing>, Arc<AtomicU64>);

/// Reads a growing file, waiting for the bytes that are not there yet.
pub struct Reader {
    file: File,
    growing: Arc<Growing>,
    at: Arc<AtomicU64>,
    cancelled: Cancelled,
}

impl Reader {
    /// The file and where this reader stands in it, for a check of what is
    /// ahead ([`Growing::ahead`]) while another thread owns the reader.
    pub fn place(&self) -> ReadPlace {
        (self.growing.clone(), self.at.clone())
    }
}

impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let at = self.at.load(Ordering::Relaxed);
        if buf.is_empty() || at >= self.growing.len {
            return Ok(0);
        }
        let end = self.growing.wait_for(at, &self.cancelled)?;
        let room = usize::try_from(end - at).unwrap_or(usize::MAX);
        let len = buf.len().min(room);
        let read = self.file.read(buf.get_mut(..len).unwrap_or_default())?;
        self.at.store(at + read as u64, Ordering::Relaxed);
        Ok(read)
    }
}

impl Seek for Reader {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        // The file on disk is shorter than what it will be.
        let at = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(by) => self.growing.len.checked_add_signed(by),
            SeekFrom::Current(by) => self.at.load(Ordering::Relaxed).checked_add_signed(by),
        }
        .ok_or(io::ErrorKind::InvalidInput)?;
        self.file.seek(SeekFrom::Start(at))?;
        self.at.store(at, Ordering::Relaxed);
        Ok(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telegram::envelope::LocalFileState;
    use std::io::Write;

    const LEN: u64 = 2 * MIN_SIZE;

    fn file(id: i32, path: &str, active: bool, done: bool, ready: Range<i64>) -> ParsedFile {
        ParsedFile {
            id: FileId(id),
            size: LEN as i64,
            expected_size: LEN as i64,
            remote_unique_id: String::new(),
            local: LocalFileState::from_parts(path, true, active, done, ready.end - ready.start)
                .with_ready(ready.start, ready.end - ready.start),
        }
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("qiro-growing-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        dir
    }

    #[test]
    fn ranges_merge_where_they_touch() {
        let mut ranges = Vec::new();
        add_range(&mut ranges, 0..10);
        add_range(&mut ranges, 20..30);
        add_range(&mut ranges, 5..5);
        assert_eq!(ranges, [0..10, 20..30]);
        add_range(&mut ranges, 10..20);
        assert_eq!(ranges, vec![0..30]);
    }

    #[test]
    fn a_reader_reads_what_is_there_asks_for_the_rest_and_follows_the_move() {
        let dir = scratch("reads");
        let temp = dir.join("part");
        let temp_name = temp.to_str().expect("utf8").to_string();
        let mut out = File::create(&temp).expect("create");
        out.write_all(&[7; HEAD as usize]).expect("write");
        let id = 990_001;

        note_file(None, &file(id, &temp_name, true, false, 0..1024));
        assert!(!can_start(&temp_name));
        note_file(
            Some(&temp_name),
            &file(id, &temp_name, true, false, 0..HEAD as i64),
        );
        assert!(can_start(&temp_name));

        let Source::Growing(growing) = source(&temp) else {
            panic!("tracked");
        };
        // Always cancelled: a read that would wait ends at once.
        let mut reader = growing.reader(Box::new(|| true)).expect("reader");
        let mut buf = vec![0; HEAD as usize + 10];
        assert_eq!(reader.read(&mut buf).expect("ready part"), HEAD as usize);
        assert!(reader.read(&mut buf).is_err());
        // The running download is about to get there: nothing is asked.
        let ours = |file: FileId, _: &Path| file == FileId(id);
        assert!(take_wanted(ours).is_empty());

        // The far end is asked for, once.
        reader.seek(SeekFrom::End(-100)).expect("seek");
        assert!(reader.read(&mut buf).is_err());
        assert_eq!(take_wanted(ours), [(FileId(id), LEN - 100)]);
        assert!(reader.read(&mut buf).is_err());
        assert!(take_wanted(ours).is_empty());
        assert!(!growing.ahead(HEAD - 1));

        // Finished and moved: the old path leads to the new one.
        let done = dir.join("video.mp4");
        note_file(
            Some(&temp_name),
            &file(id, done.to_str().expect("utf8"), false, true, 0..LEN as i64),
        );
        assert!(growing.ahead(HEAD - 1));
        assert!(matches!(source(&temp), Source::Whole(path) if path == done));
    }

    #[test]
    fn a_dropped_partial_file_ends_its_reader() {
        let dir = scratch("dropped");
        let temp = dir.join("part");
        File::create(&temp).expect("create");
        let name = temp.to_str().expect("utf8");
        note_file(None, &file(990_002, name, true, false, 0..0));
        let Source::Growing(growing) = source(&temp) else {
            panic!("tracked");
        };
        let mut reader = growing.reader(Box::new(|| false)).expect("reader");
        note_file(Some(name), &file(990_002, "", false, false, 0..0));
        assert!(reader.read(&mut [0; 8]).is_err());
        assert!(!can_start(name));
    }
}
