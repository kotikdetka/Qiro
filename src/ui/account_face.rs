//! How an account is shown wherever accounts are listed: the first and last
//! name and the photo of its Telegram user, as tdesktop's account rows do.
//! `accounts.json` keeps the name for the moments before its client runs.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use qiro::ids::AccountKey;
use qiro::lang::tr;
use qiro::settings::{AccountRecord, safe_app_root};
use qiro::state::Session;
use qiro::telegram::envelope::AuthorizationState;
use std::path::PathBuf;

/// What one account's row shows.
pub(in crate::ui) struct AccountFace {
    pub(in crate::ui) name: String,
    pub(in crate::ui) photo: Option<PathBuf>,
}

/// The name of the user `session` is signed in as.
fn own_name(session: &Session) -> Option<String> {
    if !matches!(session.auth, AuthorizationState::Ready) {
        return None;
    }
    let name = session.user(session.my_user_id?)?.display_name();
    (!name.trim().is_empty()).then_some(name)
}

/// The kept name; the first account's built-in "Primary" is not a name.
fn kept_name(record: &AccountRecord) -> String {
    let name = record.display_name.trim();
    if name.is_empty() || (record.key == AccountKey::primary() && name == "Primary") {
        return tr(qiro::settings_catalog::Page::Account.title()).to_string();
    }
    name.to_string()
}

impl QiroApp {
    /// The face of the account on screen.
    pub(in crate::ui) fn on_screen_account_face(&self) -> AccountFace {
        let root = safe_app_root();
        let key = match (self.session(), &root) {
            (Some(session), _) => session.account.clone(),
            (None, Some(root)) => qiro::settings::active_account(root),
            (None, None) => AccountKey::primary(),
        };
        let kept = root.and_then(|root| {
            let accounts = qiro::settings::list_accounts(&root);
            accounts.into_iter().find(|record| record.key == key)
        });
        self.account_face(&kept.unwrap_or(AccountRecord {
            key,
            display_name: String::new(),
        }))
    }

    pub(in crate::ui) fn account_face(&self, record: &AccountRecord) -> AccountFace {
        let on_screen = self.session().filter(|s| s.account == record.key);
        let other = self
            .background
            .client(&record.key)
            .and_then(|client| client.live());
        let session = on_screen.or_else(|| other.map(|live| &live.driver.session));
        let name = session
            .and_then(own_name)
            .unwrap_or_else(|| kept_name(record));
        let photo = session.and_then(|session| {
            let path = session.user_photo_path(session.my_user_id?)?;
            if on_screen.is_some() {
                return qiro::local_path::sandboxed_display_path(path, &self.media_display_roots());
            }
            qiro::local_path::sandboxed_display_path(path, &other?.driver.tdlib_media_roots())
        });
        AccountFace {
            name: qiro::streamer::shown(qiro::streamer::Field::Name, &name),
            photo,
        }
    }

    /// Keep each signed-in account's Telegram name in `accounts.json`, where
    /// the tray and Dock menus and the next start read it.
    pub(in crate::ui) fn keep_account_names(&mut self) {
        let on_screen = self.live.as_ref().map(|live| &live.driver.session);
        let others = self
            .background
            .clients()
            .iter()
            .filter_map(|client| client.live())
            .map(|live| &live.driver.session);
        let fresh: Vec<(AccountKey, String)> = on_screen
            .into_iter()
            .chain(others)
            .filter_map(|session| Some((session.account.clone(), own_name(session)?)))
            .filter(|(key, name)| self.account.accounts.kept_names.get(key) != Some(name))
            .collect();
        if fresh.is_empty() {
            return;
        }
        let Some(root) = safe_app_root() else {
            return;
        };
        for (key, name) in fresh {
            // A failed write is not tried again until the name changes: the
            // rows read the live name anyway.
            let _ = qiro::settings::set_account_name(&root, &key, &name);
            self.account.accounts.kept_names.insert(key, name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn the_built_in_primary_label_is_never_shown() {
        let record = |key: AccountKey, name: &str| AccountRecord {
            key,
            display_name: name.to_string(),
        };
        let neutral = tr(qiro::settings_catalog::Page::Account.title());
        assert_eq!(
            kept_name(&record(AccountKey::primary(), "Primary")),
            neutral
        );
        assert_eq!(
            kept_name(&record(AccountKey::primary(), "Ann Lee")),
            "Ann Lee"
        );
    }
}
