//! The database key in the desktop's password store (Secret Service: GNOME
//! Keyring, KWallet, KeePassXC), with the 0600 file as the fallback.
//!
//! `{app_root}/keyring-items/{account}` names the item: a random id, so two
//! data folders with an account of the same name never share one. While the
//! key file exists it wins; it goes only after the item was read back and its
//! name written, so no failure in between can lose the key.

use super::{DatabaseKey, FileSecretStore, SecretStore, SecretStoreError};
use crate::ids::AccountKey;
use rand::Rng;
use std::path::PathBuf;

/// The password store, by item id.
pub(super) trait Keyring: Send + Sync {
    /// Never asks the user anything: with no store, or a locked one, it fails.
    fn store(&self, id: &str, key: &DatabaseKey) -> Result<(), SecretStoreError>;
    /// May ask the user to unlock. `Ok(None)` only when the store is open and
    /// has no such item; anything unsure is `Locked`.
    fn load(&self, id: &str) -> Result<Option<DatabaseKey>, SecretStoreError>;
    fn remove(&self, id: &str) -> Result<(), SecretStoreError>;
}

pub(super) struct KeyringStore<K> {
    file: FileSecretStore,
    keyring: K,
}

impl<K: Keyring> KeyringStore<K> {
    pub(super) fn new(app_root: PathBuf, keyring: K) -> Self {
        Self {
            file: FileSecretStore::new(app_root),
            keyring,
        }
    }

    fn name_path(&self, account: &AccountKey) -> PathBuf {
        self.file.app_root().join("keyring-items").join(&account.0)
    }

    fn item_id(&self, account: &AccountKey) -> Result<Option<String>, SecretStoreError> {
        match std::fs::read_to_string(self.name_path(account)) {
            Ok(id) if !id.is_empty() => Ok(Some(id)),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            _ => Err(SecretStoreError::Platform),
        }
    }

    /// Put `key` in the password store and name its item. The caller deletes
    /// the file only after this succeeded.
    fn place(&self, account: &AccountKey, key: &DatabaseKey) -> Result<(), SecretStoreError> {
        let id = match self.item_id(account) {
            Ok(Some(id)) => id,
            _ => {
                let mut bytes = [0u8; 16];
                rand::rng().fill_bytes(&mut bytes);
                bytes.iter().map(|b| format!("{b:02x}")).collect()
            }
        };
        self.keyring.store(&id, key)?;
        let kept = self.keyring.load(&id)?;
        if kept.as_ref().map(DatabaseKey::as_bytes) != Some(key.as_bytes()) {
            return Err(SecretStoreError::Platform);
        }
        crate::autostart::write_atomic(&self.name_path(account), &id)
            .map_err(|_| SecretStoreError::Platform)
    }
}

impl<K: Keyring> SecretStore for KeyringStore<K> {
    fn get(&self, account: &AccountKey) -> Result<Option<DatabaseKey>, SecretStoreError> {
        if let Some(key) = self.file.get(account)? {
            if self.place(account, &key).is_ok() {
                // Left behind, the file is simply moved again next time.
                let _ = self.file.delete(account);
            }
            return Ok(Some(key));
        }
        match self.item_id(account)? {
            Some(id) => self.keyring.load(&id),
            None => Ok(None),
        }
    }

    fn put(&self, account: &AccountKey, key: &DatabaseKey) -> Result<(), SecretStoreError> {
        match self.place(account, key) {
            // A leftover file would win over the new item.
            Ok(()) => self.file.delete(account),
            Err(_) => self.file.put(account, key),
        }
    }

    fn delete(&self, account: &AccountKey) -> Result<(), SecretStoreError> {
        self.file.delete(account)?;
        if let Some(id) = self.item_id(account)? {
            self.keyring.remove(&id)?;
            std::fs::remove_file(self.name_path(account))
                .map_err(|_| SecretStoreError::Platform)?;
        }
        Ok(())
    }
}

#[cfg(all(target_os = "linux", feature = "ui"))]
pub(super) use service::SecretService;

#[cfg(all(target_os = "linux", feature = "ui"))]
mod service {
    use super::{DatabaseKey, Keyring, SecretStoreError};
    use crate::tray_sni::within;
    use oo7::dbus::{Collection, Error, Item, Service};
    use std::time::Duration;

    /// Nobody is asked anything: a store that hangs must not hold the start.
    const QUIET_LIMIT: Duration = crate::child_timeout::DESKTOP_QUERY_LIMIT;
    /// The user may be typing the password of the store.
    const PROMPT_LIMIT: Duration = Duration::from_secs(120);

    /// `org.freedesktop.secrets` on the session bus.
    pub(in crate::platform) struct SecretService;

    fn attributes(id: &str) -> [(&'static str, &str); 2] {
        [
            ("xdg:schema", crate::platform::KEYCHAIN_SERVICE),
            ("item", id),
        ]
    }

    /// Every collection, the default one first, or `None` with no default
    /// collection: creating one would ask the user for a new password.
    async fn collections(service: &Service) -> Result<Option<Vec<Collection>>, Error> {
        let Some(default) = service.with_alias(Service::DEFAULT_COLLECTION).await? else {
            return Ok(None);
        };
        let mut all = vec![default];
        for other in service.collections().await? {
            if all.iter().all(|known| known.path() != other.path()) {
                all.push(other);
            }
        }
        Ok(Some(all))
    }

    /// The items with this id. `None` when a store that stayed locked, or is
    /// not there, could still hold one.
    async fn find(service: &Service, id: &str) -> Result<Option<Vec<Item>>, Error> {
        let Some(all) = collections(service).await? else {
            return Ok(None);
        };
        let mut sure = true;
        for (index, collection) in all.iter().enumerate() {
            if collection.is_locked().await? {
                // Only the default collection is worth a password prompt
                // before anything was found in it.
                if index == 0 {
                    collection.unlock(None).await?;
                } else {
                    sure = false;
                }
            }
            let items = collection.search_items(&attributes(id)).await?;
            if !items.is_empty() {
                if collection.is_locked().await? {
                    collection.unlock(None).await?;
                }
                return Ok(Some(items));
            }
        }
        Ok(sure.then(Vec::new))
    }

    /// A store that is gone, hangs, or whose prompt was closed is `Locked`:
    /// the key may well be in it.
    fn answer<T>(
        limit: Duration,
        step: impl Future<Output = Result<Option<T>, Error>>,
    ) -> Result<T, SecretStoreError> {
        match within(limit, step) {
            Some(Ok(Some(value))) => Ok(value),
            _ => Err(SecretStoreError::Locked),
        }
    }

    impl Keyring for SecretService {
        fn store(&self, id: &str, key: &DatabaseKey) -> Result<(), SecretStoreError> {
            answer(QUIET_LIMIT, async {
                let service = Service::new().await?;
                let Some(default) = service.with_alias(Service::DEFAULT_COLLECTION).await? else {
                    return Ok(None);
                };
                if default.is_locked().await? {
                    return Ok(None);
                }
                let secret = oo7::Secret::blob(key.as_bytes());
                default
                    .create_item("Qiro", &attributes(id), secret, true, None)
                    .await?;
                Ok(Some(()))
            })
        }

        fn load(&self, id: &str) -> Result<Option<DatabaseKey>, SecretStoreError> {
            let secret = answer(PROMPT_LIMIT, async {
                let service = Service::new().await?;
                let Some(items) = find(&service, id).await? else {
                    return Ok(None);
                };
                match items.first() {
                    Some(item) => Ok(Some(Some(item.secret().await?))),
                    None => Ok(Some(None)),
                }
            })?;
            secret
                .map(|secret| DatabaseKey::from_bytes(secret.as_bytes().to_vec()))
                .transpose()
        }

        fn remove(&self, id: &str) -> Result<(), SecretStoreError> {
            answer(PROMPT_LIMIT, async {
                let service = Service::new().await?;
                let Some(items) = find(&service, id).await? else {
                    return Ok(None);
                };
                for item in items {
                    item.delete(None).await?;
                }
                Ok(Some(()))
            })
        }
    }
}

#[cfg(test)]
#[path = "linux_keyring_tests.rs"]
mod tests;
