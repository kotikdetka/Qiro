use super::*;
use crate::locks::LockExt;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// A data folder of its own, removed at the end.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let name = format!("qiro-keyring-{:032x}", rand::random::<u128>());
        let dir = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Open,
    /// No password store, or one that stayed locked.
    Away,
    /// Says it stored the key and keeps something else.
    Lying,
}

#[derive(Clone)]
struct Fake {
    items: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    mode: Arc<Mutex<Mode>>,
}

impl Fake {
    fn new(mode: Mode) -> Self {
        Self {
            items: Arc::default(),
            mode: Arc::new(Mutex::new(mode)),
        }
    }
    fn set(&self, mode: Mode) {
        *self.mode.lock_or_recover() = mode;
    }
    fn mode(&self) -> Result<Mode, SecretStoreError> {
        match *self.mode.lock_or_recover() {
            Mode::Away => Err(SecretStoreError::Locked),
            mode => Ok(mode),
        }
    }
    fn count(&self) -> usize {
        self.items.lock_or_recover().len()
    }
}

impl Keyring for Fake {
    fn store(&self, id: &str, key: &DatabaseKey) -> Result<(), SecretStoreError> {
        let bytes = match self.mode()? {
            Mode::Lying => vec![0; 32],
            _ => key.as_bytes().to_vec(),
        };
        self.items.lock_or_recover().insert(id.into(), bytes);
        Ok(())
    }
    fn load(&self, id: &str) -> Result<Option<DatabaseKey>, SecretStoreError> {
        self.mode()?;
        let found = self.items.lock_or_recover().get(id).cloned();
        found.map(DatabaseKey::from_bytes).transpose()
    }
    fn remove(&self, id: &str) -> Result<(), SecretStoreError> {
        self.mode()?;
        self.items.lock_or_recover().remove(id);
        Ok(())
    }
}

fn setup(mode: Mode) -> (Scratch, Fake, KeyringStore<Fake>, AccountKey) {
    let dir = Scratch::new();
    let fake = Fake::new(mode);
    let store = KeyringStore::new(dir.0.clone(), fake.clone());
    (dir, fake, store, AccountKey::primary())
}

fn read<K: Keyring>(store: &KeyringStore<K>, account: &AccountKey) -> Option<Vec<u8>> {
    let key = store.get(account).unwrap();
    key.map(|key| key.as_bytes().to_vec())
}

#[test]
fn an_old_key_file_moves_into_the_password_store() {
    let (_dir, fake, store, account) = setup(Mode::Open);
    let key = DatabaseKey::generate();
    store.file.put(&account, &key).unwrap();
    assert_eq!(read(&store, &account).unwrap(), key.as_bytes());
    assert!(!store.file.key_path(&account).exists());
    assert_eq!(fake.count(), 1);
    assert_eq!(read(&store, &account).unwrap(), key.as_bytes());
}

#[test]
fn the_file_stays_until_the_password_store_really_has_the_key() {
    for mode in [Mode::Away, Mode::Lying] {
        let (_dir, fake, store, account) = setup(mode);
        let key = DatabaseKey::generate();
        store.put(&account, &key).unwrap();
        assert_eq!(read(&store, &account).unwrap(), key.as_bytes());
        assert!(store.file.key_path(&account).exists());
        assert!(!store.name_path(&account).exists());
        // The store turns up later: the key moves on the next start.
        fake.set(Mode::Open);
        assert_eq!(read(&store, &account).unwrap(), key.as_bytes());
        assert!(!store.file.key_path(&account).exists());
    }
}

#[test]
fn a_locked_store_is_locked_and_never_missing() {
    let (_dir, fake, store, account) = setup(Mode::Open);
    store.put(&account, &DatabaseKey::generate()).unwrap();
    fake.set(Mode::Away);
    assert_eq!(store.get(&account).unwrap_err(), SecretStoreError::Locked);
    assert_eq!(store.delete(&account), Err(SecretStoreError::Locked));
    fake.set(Mode::Open);
    assert!(read(&store, &account).is_some());
}

#[test]
fn a_new_key_put_while_the_store_is_away_wins_over_the_old_item() {
    let (_dir, fake, store, account) = setup(Mode::Open);
    store.put(&account, &DatabaseKey::generate()).unwrap();
    fake.set(Mode::Away);
    let newer = DatabaseKey::generate();
    store.put(&account, &newer).unwrap();
    fake.set(Mode::Open);
    assert_eq!(read(&store, &account).unwrap(), newer.as_bytes());
    assert_eq!(read(&store, &account).unwrap(), newer.as_bytes());
    assert_eq!(fake.count(), 1);
}

#[test]
fn delete_leaves_nothing_and_two_data_folders_never_share_an_item() {
    let (_dir, fake, store, account) = setup(Mode::Open);
    let other_dir = Scratch::new();
    let other = KeyringStore::new(other_dir.0.clone(), fake.clone());
    let kept = DatabaseKey::generate();
    store.put(&account, &DatabaseKey::generate()).unwrap();
    other.put(&account, &kept).unwrap();
    store.delete(&account).unwrap();
    store.delete(&account).unwrap();
    assert!(read(&store, &account).is_none());
    assert_eq!(read(&other, &account).unwrap(), kept.as_bytes());
    assert_eq!(fake.count(), 1);
}

/// The real thing. Run under `dbus-run-session` with an unlocked keyring.
#[cfg(all(target_os = "linux", feature = "ui"))]
#[test]
#[ignore = "needs a session bus with an unlocked password store"]
fn live_secret_service_keeps_moves_and_forgets_the_key() {
    let dir = Scratch::new();
    let store = KeyringStore::new(dir.0.clone(), SecretService);
    let account = AccountKey::primary();
    let key = DatabaseKey::generate();
    store.file.put(&account, &key).unwrap();
    assert_eq!(read(&store, &account).unwrap(), key.as_bytes());
    assert!(!store.file.key_path(&account).exists());
    assert_eq!(read(&store, &account).unwrap(), key.as_bytes());
    let newer = DatabaseKey::generate();
    store.put(&account, &newer).unwrap();
    assert_eq!(read(&store, &account).unwrap(), newer.as_bytes());
    let id = store.item_id(&account).unwrap().unwrap();
    store.delete(&account).unwrap();
    assert!(SecretService.load(&id).unwrap().is_none());
}

/// Run with no session bus: sign-in must go on with the file.
#[cfg(all(target_os = "linux", feature = "ui"))]
#[test]
#[ignore = "needs a session without a password store"]
fn live_no_secret_service_keeps_the_file() {
    let dir = Scratch::new();
    let store = KeyringStore::new(dir.0.clone(), SecretService);
    let account = AccountKey::primary();
    let key = DatabaseKey::generate();
    store.put(&account, &key).unwrap();
    assert!(store.file.key_path(&account).exists());
    assert_eq!(read(&store, &account).unwrap(), key.as_bytes());
}
