//! Qiro's "Deleted" (mokaGram `history.save_deleted` / `save_edited`):
//! messages other people delete stay in the chat, marked, and a copy is
//! kept; edits keep the text each message had before. The copies live in
//! `kept_history.bin` under the app data root (isolated in demos), sealed
//! by `crate::history_vault`, and are dropped after `keep_days`.
#![deny(clippy::indexing_slicing)]

use crate::telegram::envelope::MessageSender;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::PathBuf;
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};

const FILE: &str = "kept_history.bin";
/// The readable file versions up to 2026.1230.74 kept.
const PLAIN_FILE: &str = "kept_history.json";

/// The Deleted switches, in `chat_prefs.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryPrefs {
    /// Others' deleted messages stay in the chat and are copied.
    pub save_deleted: bool,
    /// The text before each edit is kept.
    pub save_edited: bool,
    /// Deleted messages show half transparent.
    pub dim_deleted: bool,
    /// Days a copy is kept; 0 keeps it for good.
    pub keep_days: u32,
}

impl Default for HistoryPrefs {
    fn default() -> Self {
        Self {
            save_deleted: true,
            save_edited: true,
            dim_deleted: true,
            keep_days: 30,
        }
    }
}

/// One kept copy: a deleted message, or a message's text before an edit.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptCopy {
    /// The account whose chat it is, where each account numbers a chat's
    /// messages itself (private chats and basic groups); 0 where the numbers
    /// are shared, and in copies kept before this was noted.
    #[serde(default)]
    pub account: i64,
    pub chat_id: i64,
    pub message_id: i64,
    /// Who wrote it (absent in copies kept before rows came back).
    #[serde(default)]
    pub sender: Option<MessageSender>,
    /// Who wrote it, as named when it was kept.
    #[serde(default)]
    pub sender_name: String,
    /// The chat's title when it was kept.
    #[serde(default)]
    pub chat_title: String,
    /// When the message was sent.
    pub date: i32,
    pub text: String,
    /// When it was deleted or edited away.
    pub at: i32,
}

/// Which message a copy is of: the chat, the message and when it was sent.
/// Two accounts can have different messages under one number in the same
/// private chat; the time tells them apart.
type CopyKey = (i64, i64, i32);

impl KeptCopy {
    fn key(&self) -> CopyKey {
        (self.chat_id, self.message_id, self.date)
    }

    /// Whether this is a copy of the message `account` sees in this chat.
    /// One kept before accounts were noted passes.
    pub fn is_of(&self, account: i64) -> bool {
        self.account == 0 || self.account == account
    }
}

/// Whether the messages of `chat_id` carry the same numbers for everyone in
/// it: supergroups and channels do.
pub(crate) fn shares_numbers(chat_id: i64) -> bool {
    chat_id < -1_000_000_000_000 && !is_secret(chat_id)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Stored {
    deleted: Vec<KeptCopy>,
    /// `"chat:message"` → the earlier versions, oldest first.
    edits: BTreeMap<String, Vec<KeptCopy>>,
    /// Chats whose history the user cleared, and when: what was sent up to
    /// then does not come back into the chat.
    cleared: BTreeMap<i64, i32>,
    /// Days the user deleted from a chat: the chat, the first and the last
    /// second.
    cleared_days: Vec<(i64, i32, i32)>,
}

static SAVE_DELETED: AtomicBool = AtomicBool::new(false);
static SAVE_EDITED: AtomicBool = AtomicBool::new(false);
static DIM_DELETED: AtomicBool = AtomicBool::new(true);
static KEEP_DAYS: AtomicI32 = AtomicI32::new(30);
static PERSIST: AtomicBool = AtomicBool::new(true);
/// Bumped on every change, so a view can tell its copy went stale.
static REVISION: AtomicU64 = AtomicU64::new(0);
static STORE: RwLock<Option<Stored>> = RwLock::new(None);
/// Deleted messages still shown in this run's chats.
static GHOSTS: RwLock<BTreeSet<CopyKey>> = RwLock::new(BTreeSet::new());
/// Messages Qiro itself was asked to delete: they go for real.
static OWN: RwLock<BTreeSet<(i64, i64)>> = RwLock::new(BTreeSet::new());

/// Make `prefs` the Deleted switches in force (on load and on every change).
pub fn apply_history(prefs: HistoryPrefs) {
    SAVE_DELETED.store(prefs.save_deleted, Ordering::Relaxed);
    SAVE_EDITED.store(prefs.save_edited, Ordering::Relaxed);
    DIM_DELETED.store(prefs.dim_deleted, Ordering::Relaxed);
    KEEP_DAYS.store(
        i32::try_from(prefs.keep_days).unwrap_or(i32::MAX),
        Ordering::Relaxed,
    );
}

pub fn saves_deleted() -> bool {
    SAVE_DELETED.load(Ordering::Relaxed)
}

pub fn saves_edited() -> bool {
    SAVE_EDITED.load(Ordering::Relaxed)
}

pub fn dims_deleted() -> bool {
    DIM_DELETED.load(Ordering::Relaxed)
}

/// Turn disk writes off (tests keep the copies in memory only).
pub fn set_persistence(enabled: bool) {
    PERSIST.store(enabled, Ordering::SeqCst);
}

pub(crate) fn persists() -> bool {
    PERSIST.load(Ordering::SeqCst)
}

/// A secret chat's id (TDLib `dialog_id.h`: -2000000000000 plus a 32-bit
/// secret chat id).
pub(crate) fn is_secret(chat_id: i64) -> bool {
    (chat_id + 2_000_000_000_000).abs() <= 1 << 31
}

pub fn revision() -> u64 {
    REVISION.load(Ordering::Relaxed)
}

fn path() -> Option<PathBuf> {
    crate::settings::safe_app_root().map(|root| root.join(FILE))
}

fn edit_key(chat_id: i64, message_id: i64) -> String {
    format!("{chat_id}:{message_id}")
}

fn seal(stored: &Stored) -> Option<Vec<u8>> {
    crate::history_vault::seal(FILE, &serde_json::to_vec(stored).ok()?)
}

/// `None` while the files are sealed: no account has connected yet.
fn load() -> Option<Stored> {
    if !PERSIST.load(Ordering::SeqCst) {
        return Some(Stored::default());
    }
    let Some(path) = path() else {
        return Some(Stored::default());
    };
    if !crate::history_vault::is_open() {
        return None;
    }
    let mut stored = crate::settings::read_with_pending(&path)
        .ok()
        .and_then(|sealed| crate::history_vault::unseal(FILE, &sealed))
        .and_then(|bytes| serde_json::from_slice::<Stored>(&bytes).ok())
        .unwrap_or_default();
    // The readable file goes only once its copies are sealed on disk.
    let plain = path.with_file_name(PLAIN_FILE);
    if let Ok(bytes) = std::fs::read(&plain)
        && let Ok(old) = serde_json::from_slice::<Stored>(&bytes)
    {
        stored.take_in(old);
        if let Some(sealed) = seal(&stored)
            && crate::settings::write_bytes_atomic(&path, &sealed).is_ok()
        {
            let _ = std::fs::remove_file(&plain);
        }
    }
    Some(stored)
}

/// The files can be opened from now on: read them, so what an earlier
/// version left readable is sealed.
pub(crate) fn opened() {
    let _ = read(|_| ());
    REVISION.fetch_add(1, Ordering::Relaxed);
}

/// Run `f` on the store, then prune old copies and write it out.
fn change(now: i32, f: impl FnOnce(&mut Stored)) {
    let Ok(mut guard) = STORE.write() else {
        return;
    };
    if guard.is_none() {
        *guard = load();
    }
    let Some(stored) = guard.as_mut() else {
        return;
    };
    f(stored);
    let days = KEEP_DAYS.load(Ordering::Relaxed);
    if days > 0 {
        let floor = now.saturating_sub(days.saturating_mul(86_400));
        stored.deleted.retain(|copy| copy.at >= floor);
        for versions in stored.edits.values_mut() {
            versions.retain(|copy| copy.at >= floor);
        }
        stored.edits.retain(|_, versions| !versions.is_empty());
    }
    REVISION.fetch_add(1, Ordering::Relaxed);
    if PERSIST.load(Ordering::SeqCst)
        && let Some(path) = path()
        // With no key an emptied store still empties its file.
        && let Some(bytes) = seal(stored)
            .or_else(|| (*stored == Stored::default()).then(Vec::new))
    {
        crate::settings::write_bytes_deferred(&path, bytes);
    }
}

fn read<T>(f: impl FnOnce(&Stored) -> T) -> Option<T> {
    if let Ok(guard) = STORE.read()
        && let Some(stored) = guard.as_ref()
    {
        return Some(f(stored));
    }
    let Ok(mut guard) = STORE.write() else {
        return None;
    };
    if guard.is_none() {
        *guard = load();
    }
    guard.as_ref().map(f)
}

/// Qiro asked TDLib to delete these: they leave the chat for real.
pub fn note_own_delete(chat_id: i64, message_ids: &[i64]) {
    if let Ok(mut own) = OWN.write() {
        own.extend(message_ids.iter().map(|&id| (chat_id, id)));
    }
}

/// The user clears or deletes the whole chat: what it holds now leaves for
/// real, and its kept copies stay only on the Deleted page.
/// shortcut: it counts for every account with this chat, note the account if
/// one person clears a chat they also have elsewhere.
pub fn note_own_clear(chat_id: i64) {
    if !saves_deleted() {
        return;
    }
    let now = i32::try_from(crate::local_time::now_unix()).unwrap_or(i32::MAX);
    change(now, |stored| {
        stored.cleared.insert(chat_id, now);
    });
}

/// The user deletes what was sent in a chat from `min` to `max`: the same
/// as [`note_own_clear`], for those days alone.
pub fn note_own_clear_days(chat_id: i64, min: i32, max: i32) {
    if !saves_deleted() {
        return;
    }
    let now = i32::try_from(crate::local_time::now_unix()).unwrap_or(i32::MAX);
    change(now, |stored| stored.cleared_days.push((chat_id, min, max)));
}

/// Whether a deleted message should stay in the chat as a kept copy:
/// the switch is on, someone else wrote it and Qiro did not delete it.
pub fn should_keep(copy: &KeptCopy, is_outgoing: bool) -> bool {
    saves_deleted()
        && not_own(copy.chat_id, copy.message_id, is_outgoing)
        && read(|stored| stored.outlives_clear(copy)).unwrap_or(true)
}

impl Stored {
    /// Add what `old` kept and this does not have.
    fn take_in(&mut self, old: Stored) {
        let known: HashSet<_> = self.deleted.iter().map(KeptCopy::key).collect();
        let new = old.deleted.into_iter();
        self.deleted
            .extend(new.filter(|copy| !known.contains(&copy.key())));
        self.deleted.sort_by_key(|copy| copy.at);
        for (message, versions) in old.edits {
            let kept = self.edits.entry(message).or_default();
            for version in versions {
                if !kept.contains(&version) {
                    kept.push(version);
                }
            }
            kept.sort_by_key(|copy| copy.at);
        }
        for (chat, at) in old.cleared {
            let kept = self.cleared.entry(chat).or_insert(at);
            *kept = (*kept).max(at);
        }
        for days in old.cleared_days {
            if !self.cleared_days.contains(&days) {
                self.cleared_days.push(days);
            }
        }
    }

    fn outlives_clear(&self, copy: &KeptCopy) -> bool {
        self.cleared
            .get(&copy.chat_id)
            .is_none_or(|cleared| copy.date > *cleared)
            && !self
                .cleared_days
                .iter()
                .any(|&(chat, min, max)| chat == copy.chat_id && (min..=max).contains(&copy.date))
    }
}

/// The deleted messages to show in a chat.
pub(crate) fn deleted_in(chat_id: i64) -> Vec<KeptCopy> {
    read(|stored| {
        stored
            .deleted
            .iter()
            .filter(|copy| copy.chat_id == chat_id && stored.outlives_clear(copy))
            .cloned()
            .collect()
    })
    .unwrap_or_default()
}

/// Someone else wrote it and Qiro did not delete it (consumes the mark).
fn not_own(chat_id: i64, message_id: i64, is_outgoing: bool) -> bool {
    if is_outgoing {
        return false;
    }
    let own = OWN
        .write()
        .map(|mut own| own.remove(&(chat_id, message_id)))
        .unwrap_or(false);
    !own
}

/// Show this row as a deleted message from now on.
pub(crate) fn mark_ghost(copy: &KeptCopy) {
    if let Ok(mut ghosts) = GHOSTS.write() {
        ghosts.insert(copy.key());
    }
}

/// Keep `copies` as deleted and show their rows as ghosts from now on.
pub fn keep_deleted(copies: Vec<KeptCopy>) {
    let Some(now) = copies.iter().map(|copy| copy.at).max() else {
        return;
    };
    let ids: BTreeSet<CopyKey> = copies.iter().map(KeptCopy::key).collect();
    change(now, |stored| {
        stored.deleted.retain(|copy| !ids.contains(&copy.key()));
        stored.deleted.extend(copies);
    });
    if let Ok(mut ghosts) = GHOSTS.write() {
        ghosts.extend(ids);
    }
}

/// Whether this row is a deleted message kept in the chat.
pub fn is_ghost(chat_id: i64, message_id: i64, date: i32) -> bool {
    GHOSTS
        .read()
        .map(|ghosts| ghosts.contains(&(chat_id, message_id, date)))
        .unwrap_or(false)
}

/// [`is_ghost`] for a reply, which does not know when its message was sent.
/// shortcut: another account's deleted message under the same number also
/// counts, put the time into the reply if that ever shows.
pub(crate) fn is_ghost_reply(chat_id: i64, message_id: i64) -> bool {
    let all = (chat_id, message_id, i32::MIN)..=(chat_id, message_id, i32::MAX);
    GHOSTS
        .read()
        .map(|ghosts| ghosts.range(all).next().is_some())
        .unwrap_or(false)
}

/// Keep `before`, the text a message had until it was edited (the
/// caller checks [`saves_edited`]).
pub fn keep_edit(before: KeptCopy) {
    if before.text.trim().is_empty() {
        return;
    }
    let now = before.at;
    change(now, |stored| {
        let versions = stored
            .edits
            .entry(edit_key(before.chat_id, before.message_id))
            .or_default();
        let last = versions.iter().rev().find(|v| v.date == before.date);
        if last.map(|v| &v.text) != Some(&before.text) {
            versions.push(before);
        }
    });
}

/// The earlier versions of the message sent at `date`, oldest first.
pub fn edits_of(chat_id: i64, message_id: i64, date: i32) -> Vec<KeptCopy> {
    read(|stored| {
        let versions = stored.edits.get(&edit_key(chat_id, message_id));
        versions
            .into_iter()
            .flatten()
            .filter(|copy| copy.date == date)
            .cloned()
            .collect()
    })
    .unwrap_or_default()
}

/// The earlier versions kept of a chat's messages, newest first.
pub fn edits_in(chat_id: i64) -> Vec<KeptCopy> {
    let mut copies: Vec<KeptCopy> = read(|stored| {
        let versions = stored.edits.values().flatten();
        versions.filter(|c| c.chat_id == chat_id).cloned().collect()
    })
    .unwrap_or_default();
    copies.sort_by_key(|copy| std::cmp::Reverse(copy.at));
    copies
}

/// Every kept deleted message, newest first.
pub fn deleted_copies() -> Vec<KeptCopy> {
    read(|stored| stored.deleted.iter().rev().cloned().collect()).unwrap_or_default()
}

/// How many copies are kept: deleted messages and earlier versions.
pub fn counts() -> (usize, usize) {
    read(|stored| {
        (
            stored.deleted.len(),
            stored.edits.values().map(Vec::len).sum(),
        )
    })
    .unwrap_or((0, 0))
}

/// Forget one kept deleted message.
pub fn remove_deleted(copy: &KeptCopy, now: i32) {
    let key = copy.key();
    change(now, |stored| stored.deleted.retain(|c| c.key() != key));
    if let Ok(mut ghosts) = GHOSTS.write() {
        ghosts.remove(&key);
    }
}

/// Drop every kept copy and what was seen of other messages.
pub fn clear(now: i32) {
    if let Ok(mut store) = STORE.write() {
        *store = Some(Stored::default());
    }
    change(now, |_| {});
    if persists()
        && let Some(path) = path()
    {
        let _ = std::fs::remove_file(path.with_file_name(PLAIN_FILE));
    }
    crate::seen_messages::clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copy(chat_id: i64, message_id: i64, text: &str, at: i32) -> KeptCopy {
        KeptCopy {
            chat_id,
            message_id,
            date: at - 10,
            text: text.into(),
            at,
            ..KeptCopy::default()
        }
    }

    // One test: the store is process-wide. The save switches stay off,
    // so other tests' deletes in this process are not kept.
    #[test]
    fn deleted_and_edits_are_kept_pruned_and_cleared() {
        set_persistence(false);
        KEEP_DAYS.store(1, Ordering::Relaxed);
        assert!(!should_keep(&copy(1, 3, "", 0), false), "off by default");
        // Own outgoing and messages Qiro deleted go for real.
        assert!(!not_own(1, 1, true));
        note_own_delete(1, &[2]);
        assert!(!not_own(1, 2, false));
        assert!(not_own(1, 3, false));

        let day = 86_400;
        keep_deleted(vec![copy(1, 3, "gone", 10 * day)]);
        assert!(is_ghost(1, 3, 10 * day - 10) && is_ghost_reply(1, 3));
        // Another account's message under the same number is not it.
        assert!(!is_ghost(1, 3, 9 * day));
        keep_edit(copy(1, 4, "first", 10 * day));
        keep_edit(copy(1, 4, "first", 10 * day));
        keep_edit(copy(1, 4, "second", 10 * day));
        assert_eq!(edits_of(1, 4, 10 * day - 10).len(), 2);
        assert!(edits_of(1, 4, 9 * day).is_empty());
        keep_edit(copy(1, 7, "later", 10 * day + 1));
        let texts: Vec<_> = edits_in(1).into_iter().map(|c| c.text).collect();
        assert_eq!(texts, ["later", "first", "second"]);
        assert!(edits_in(2).is_empty());
        assert_eq!(counts(), (1, 3));

        // Two days later the old copies are past `keep_days`.
        keep_deleted(vec![copy(2, 5, "new", 12 * day)]);
        assert_eq!(counts(), (1, 0));
        assert_eq!(deleted_copies().first().map(|c| c.message_id), Some(5));

        // One forgotten leaves the rest.
        keep_deleted(vec![copy(2, 6, "other", 12 * day)]);
        remove_deleted(&copy(2, 6, "other", 12 * day), 12 * day);
        assert!(!is_ghost_reply(2, 6) && is_ghost_reply(2, 5));
        assert_eq!(counts(), (1, 0));

        // Days the user deleted take their kept copies along.
        assert_eq!(deleted_in(2).len(), 1);
        let sent = 12 * day - 10;
        change(12 * day, |stored| {
            stored.cleared_days.push((2, sent + 1, sent + 5));
        });
        assert_eq!(deleted_in(2).len(), 1, "another day");
        change(12 * day, |stored| {
            stored.cleared_days = vec![(2, sent, sent)];
        });
        assert!(deleted_in(2).is_empty());
        change(12 * day, |stored| stored.cleared_days.clear());

        // A chat the user cleared shows only what was deleted after.
        change(12 * day, |stored| {
            stored.cleared.insert(2, 12 * day);
        });
        assert!(deleted_in(2).is_empty());
        assert_eq!(counts(), (1, 0));
        assert!(is_secret(-2_000_000_000_005) && !is_secret(-1_001_234_567_890));
        assert!(shares_numbers(-1_001_234_567_890));
        assert!(![5, -5, -2_000_000_000_005].into_iter().any(shares_numbers));

        clear(12 * day);
        assert_eq!(counts(), (0, 0));
        KEEP_DAYS.store(30, Ordering::Relaxed);
    }
}
