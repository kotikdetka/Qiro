//! The key that seals the messages Qiro keeps itself: the copies of deleted
//! and edited ones (`crate::kept_history`) and the latest ones it saw
//! (`crate::seen_messages`).
//!
//! Those files hold every account's chats, so one random key seals them. It
//! is on disk only wrapped, in `history-keys.json`: once for each account,
//! under a key derived from that account's TDLib database key. The first
//! account to connect opens the files, and with a local passcode they wait
//! for it as the databases do.
#![deny(clippy::indexing_slicing)]

use crate::ids::AccountKey;
use crate::locks::lock_or_recover;
use crate::passcode::{self, MasterKey};
use crate::platform::DatabaseKey;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use hkdf::Hkdf;
use sha2::Sha256;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use zeroize::Zeroizing;

const FILE: &str = "history-keys.json";
const CONTEXT: &[u8] = b"qiro-history-v1";

/// Account id → the files' key, wrapped for that account (base64).
type Slots = BTreeMap<String, String>;

enum Vault {
    /// No account has opened the files yet. `early` are the connected ones
    /// that have no copy of the key: they get theirs when it opens.
    Closed {
        early: Vec<(AccountKey, MasterKey)>,
    },
    Open(MasterKey),
}

static VAULT: Mutex<Vault> = Mutex::new(Vault::Closed { early: Vec::new() });

/// `account` is about to connect and its database key is known: open the
/// kept messages with it. Reads and writes the disk.
pub fn unlock(app_root: &Path, account: &AccountKey, database_key: &DatabaseKey) {
    if crate::settings::safe_app_root().as_deref() != Some(app_root) {
        return;
    }
    let wrapping = wrapping_key(database_key);
    if lock_or_recover(&VAULT).unlock(&app_root.join(FILE), account, wrapping) {
        // Files an earlier version left readable are sealed now.
        crate::kept_history::opened();
        crate::seen_messages::opened();
    }
}

/// `account` logged out or was removed: its copy of the key goes. Call it
/// after the kept messages were cleared.
pub fn forget(app_root: &Path, account: &AccountKey) {
    lock_or_recover(&VAULT).forget(&app_root.join(FILE), account);
}

pub(crate) fn is_open() -> bool {
    matches!(*lock_or_recover(&VAULT), Vault::Open(_))
}

/// `plain` sealed for the store named `store`, `None` while closed.
pub(crate) fn seal(store: &str, plain: &[u8]) -> Option<Vec<u8>> {
    match &*lock_or_recover(&VAULT) {
        Vault::Open(key) => passcode::seal(key, store.as_bytes(), plain).ok(),
        Vault::Closed { .. } => None,
    }
}

/// What [`seal`] sealed for `store`.
pub fn unseal(store: &str, sealed: &[u8]) -> Option<Vec<u8>> {
    match &*lock_or_recover(&VAULT) {
        Vault::Open(key) => passcode::open(key, store.as_bytes(), sealed).ok(),
        Vault::Closed { .. } => None,
    }
}

fn wrapping_key(database_key: &DatabaseKey) -> MasterKey {
    let mut key = Zeroizing::new([0u8; 32]);
    // 32 bytes is always a valid HKDF-SHA-256 output length.
    let _ = Hkdf::<Sha256>::new(None, database_key.as_bytes()).expand(CONTEXT, key.as_mut_slice());
    MasterKey::from_bytes(*key)
}

/// The wrapped keys. An error is a file that is there but cannot be read
/// now: it must not be replaced.
fn read_slots(file: &Path) -> std::io::Result<Slots> {
    match std::fs::read(file) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Slots::new()),
        Err(err) => Err(err),
    }
}

fn write_slots(file: &Path, slots: &Slots) -> std::io::Result<()> {
    crate::settings::write_bytes_atomic(file, &serde_json::to_vec(slots)?)
}

fn wrap(slots: &mut Slots, account: &AccountKey, wrapping: &MasterKey, key: &MasterKey) {
    if let Ok(sealed) = passcode::seal(wrapping, account.0.as_bytes(), key.as_bytes()) {
        slots.insert(account.0.to_string(), STANDARD.encode(sealed));
    }
}

fn unwrap(slots: &Slots, account: &AccountKey, wrapping: &MasterKey) -> Option<MasterKey> {
    let sealed = STANDARD.decode(slots.get(account.0.as_str())?).ok()?;
    let plain = Zeroizing::new(passcode::open(wrapping, account.0.as_bytes(), &sealed).ok()?);
    Some(MasterKey::from_bytes(plain.as_slice().try_into().ok()?))
}

impl Vault {
    /// Whether the vault is open afterwards.
    fn unlock(&mut self, file: &Path, account: &AccountKey, wrapping: MasterKey) -> bool {
        let Ok(mut slots) = read_slots(file) else {
            return matches!(self, Self::Open(_));
        };
        let mine = unwrap(&slots, account, &wrapping);
        match self {
            Self::Open(key) => {
                if mine.is_none_or(|mine| mine.as_bytes() != key.as_bytes()) {
                    wrap(&mut slots, account, &wrapping, key);
                    let _ = write_slots(file, &slots);
                }
            }
            Self::Closed { early } => {
                early.retain(|(known, _)| known != account);
                let others = slots.keys().any(|id| id.as_str() != account.0.as_str());
                if mine.is_none() && others {
                    early.push((account.clone(), wrapping));
                    return false;
                }
                let is_new = mine.is_none();
                let key = mine.unwrap_or_else(MasterKey::generate);
                if is_new || !early.is_empty() {
                    early.push((account.clone(), wrapping));
                    for (account, wrapping) in early.iter() {
                        wrap(&mut slots, account, wrapping, &key);
                    }
                    // A key that is not on disk must not seal anything.
                    if write_slots(file, &slots).is_err() && is_new {
                        return false;
                    }
                }
                *self = Self::Open(key);
            }
        }
        true
    }

    fn forget(&mut self, file: &Path, account: &AccountKey) {
        if let Self::Closed { early } = self {
            early.retain(|(known, _)| known != account);
        }
        let Ok(mut slots) = read_slots(file) else {
            return;
        };
        if slots.remove(account.0.as_str()).is_none() {
            return;
        }
        if slots.is_empty() {
            // Nobody could open the files with this key again: the next
            // account to connect makes a new one.
            let _ = std::fs::remove_file(file);
            *self = Self::Closed { early: Vec::new() };
        } else {
            let _ = write_slots(file, &slots);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(id: &str) -> AccountKey {
        AccountKey(id.into())
    }

    fn wrapping(byte: u8) -> MasterKey {
        wrapping_key(&DatabaseKey::from_bytes(vec![byte; 32]).expect("key"))
    }

    fn closed() -> Vault {
        Vault::Closed { early: Vec::new() }
    }

    fn key_of(vault: &Vault) -> Option<[u8; 32]> {
        match vault {
            Vault::Open(key) => Some(*key.as_bytes()),
            Vault::Closed { .. } => None,
        }
    }

    fn temp(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("qiro-vault-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("folder");
        dir
    }

    #[test]
    fn every_connected_account_opens_the_same_key_and_no_other_does() {
        let dir = temp("accounts");
        let file = dir.join(FILE);
        let (a, b) = (account("a"), account("b"));
        let mut vault = closed();
        assert!(vault.unlock(&file, &a, wrapping(1)));
        assert!(vault.unlock(&file, &b, wrapping(2)));
        let key = key_of(&vault);

        for (account, byte) in [(&a, 1), (&b, 2)] {
            let mut later = closed();
            assert!(later.unlock(&file, account, wrapping(byte)));
            assert_eq!(key_of(&later), key);
        }

        // Another database key does not open it, and does not replace what
        // the other account can still open. It gets its copy after that.
        let mut later = closed();
        assert!(!later.unlock(&file, &a, wrapping(9)));
        assert!(later.unlock(&file, &b, wrapping(2)));
        assert_eq!(key_of(&later), key);
        let mut again = closed();
        assert!(again.unlock(&file, &a, wrapping(9)));
        assert_eq!(key_of(&again), key);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_last_account_to_leave_takes_the_key_along() {
        let dir = temp("forget");
        let file = dir.join(FILE);
        let (a, b) = (account("a"), account("b"));
        let mut vault = closed();
        vault.unlock(&file, &a, wrapping(1));
        vault.unlock(&file, &b, wrapping(2));
        let key = key_of(&vault);
        vault.forget(&file, &a);
        assert_eq!(key_of(&vault), key, "the other account still uses it");
        vault.forget(&file, &b);
        assert_eq!(key_of(&vault), None);
        assert!(!file.exists());
        assert!(vault.unlock(&file, &a, wrapping(1)));
        assert_ne!(key_of(&vault), key, "a new key for who comes next");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_key_that_cannot_be_saved_is_not_used() {
        let dir = temp("unsaved");
        // A folder where the file should be: neither read nor replaced.
        let file = dir.join(FILE);
        std::fs::create_dir_all(file.join("in the way")).expect("folder");
        let mut vault = closed();
        assert!(!vault.unlock(&file, &account("a"), wrapping(1)));
        let _ = std::fs::remove_dir_all(dir);
    }
}
