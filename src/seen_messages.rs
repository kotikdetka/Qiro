//! The latest messages Qiro saw from others (mokaGram's history journal),
//! so "Deleted" (`crate::kept_history`) still has the text of one deleted
//! while its chat was not loaded or while Qiro was closed. Written only
//! while the switch is on, to `seen_messages.bin` under the app data root,
//! sealed by `crate::history_vault`. Secret chats and
//! self-destructing messages never get here.
#![deny(clippy::indexing_slicing)]

use crate::kept_history::KeptCopy;
use crate::locks::lock_or_recover;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Mutex;

const FILE: &str = "seen_messages.bin";

/// shortcut: 4000 messages and one whole-file write per batch, move to an
/// append-only table if the cap has to grow.
const KEEP: usize = 4000;
/// New messages between two writes; quitting writes the rest.
const BATCH: usize = 64;

/// The account (0 where the numbers are shared), the chat and the message.
type SeenKey = (i64, i64, i64);

#[derive(Default)]
struct Seen {
    /// Oldest first; every key of `copies` once.
    order: VecDeque<SeenKey>,
    copies: HashMap<SeenKey, KeptCopy>,
    unsaved: usize,
}

static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

impl Seen {
    fn note(&mut self, copy: KeptCopy, cap: usize) {
        let key = (copy.account, copy.chat_id, copy.message_id);
        match self.copies.insert(key, copy) {
            Some(old) if self.copies.get(&key) == Some(&old) => return,
            Some(_) => {}
            None => self.order.push_back(key),
        }
        self.unsaved += 1;
        while self.order.len() > cap
            && let Some(oldest) = self.order.pop_front()
        {
            self.copies.remove(&oldest);
        }
    }

    fn in_order(&self) -> Vec<&KeptCopy> {
        self.order
            .iter()
            .filter_map(|key| self.copies.get(key))
            .collect()
    }
}

fn path() -> Option<PathBuf> {
    if !crate::kept_history::persists() {
        return None;
    }
    crate::settings::safe_app_root().map(|root| root.join(FILE))
}

/// `None` while the file is sealed: no account has connected yet.
fn load() -> Option<Seen> {
    let mut seen = Seen::default();
    let Some(path) = path() else {
        return Some(seen);
    };
    if !crate::history_vault::is_open() {
        return None;
    }
    let parse = |bytes: Vec<u8>| serde_json::from_slice::<Vec<KeptCopy>>(&bytes).ok();
    let file = crate::settings::read_with_pending(&path).unwrap_or_default();
    let sealed = crate::history_vault::unseal(FILE, &file).and_then(parse);
    let is_sealed = sealed.is_some();
    // Versions up to 2026.1230.74 left it readable on Linux and macOS.
    let stored = sealed.or_else(|| crate::platform::unseal_for_user(file).and_then(parse));
    for copy in stored.unwrap_or_default() {
        seen.note(copy, KEEP);
    }
    if is_sealed {
        seen.unsaved = 0;
    }
    save(&mut seen);
    Some(seen)
}

fn loaded(seen: &mut Option<Seen>) -> Option<&mut Seen> {
    if seen.is_none() {
        *seen = load();
    }
    seen.as_mut()
}

/// The file can be opened from now on: read it, so what an earlier version
/// left readable is sealed.
pub(crate) fn opened() {
    let _ = loaded(&mut lock_or_recover(&SEEN));
}

fn save(seen: &mut Seen) {
    if seen.unsaved == 0 {
        return;
    }
    seen.unsaved = 0;
    if let Some(path) = path()
        && let Ok(plain) = serde_json::to_vec(&seen.in_order())
        && let Some(sealed) = crate::history_vault::seal(FILE, &plain)
    {
        crate::settings::write_bytes_deferred(&path, sealed);
    }
}

/// Remember `copy`, replacing what was seen of the message before.
pub(crate) fn note(copy: KeptCopy) {
    let mut guard = lock_or_recover(&SEEN);
    let Some(seen) = loaded(&mut guard) else {
        return;
    };
    seen.note(copy, KEEP);
    if seen.unsaved >= BATCH {
        save(seen);
    }
}

/// What `account` saw of a message, if it is still remembered.
pub(crate) fn find(account: i64, chat_id: i64, message_id: i64) -> Option<KeptCopy> {
    loaded(&mut lock_or_recover(&SEEN))?
        .copies
        .get(&(account, chat_id, message_id))
        .cloned()
}

/// Write what the last batch left out (quitting).
pub fn flush() {
    if let Some(seen) = lock_or_recover(&SEEN).as_mut() {
        save(seen);
    }
}

/// Forget everything, on disk too.
pub(crate) fn clear() {
    *lock_or_recover(&SEEN) = Some(Seen::default());
    if let Some(path) = path()
        && crate::settings::read_with_pending(&path).is_ok()
    {
        crate::settings::write_bytes_deferred(&path, Vec::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copy(message_id: i64, text: &str) -> KeptCopy {
        KeptCopy {
            message_id,
            text: text.into(),
            ..KeptCopy::default()
        }
    }

    #[test]
    fn the_newest_messages_and_their_latest_text_are_kept() {
        let mut seen = Seen::default();
        for id in 1..=4 {
            seen.note(copy(id, "a"), 3);
        }
        assert_eq!(seen.unsaved, 4);
        seen.note(copy(3, "a"), 3);
        assert_eq!(seen.unsaved, 4, "the same message again writes nothing");
        seen.note(copy(3, "b"), 3);
        let texts: Vec<_> = seen
            .in_order()
            .iter()
            .map(|copy| (copy.message_id, copy.text.as_str()))
            .collect();
        assert_eq!(texts, [(2, "a"), (3, "b"), (4, "a")]);
        // Another account has its own message under the same number.
        let mut other = Seen::default();
        other.note(copy(1, "mine"), 3);
        other.note(
            KeptCopy {
                account: 7,
                ..copy(1, "theirs")
            },
            3,
        );
        assert_eq!(other.in_order().len(), 2);
    }
}
