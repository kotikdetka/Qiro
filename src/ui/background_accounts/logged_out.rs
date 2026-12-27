//! The account on screen logged out: another signed-in account comes on
//! screen in its place and the logged-out one leaves the list (tdesktop
//! `Main::Domain::activateAuthedAccount`, `removeRedundantAccounts`). The
//! sign-in page is only for when no other account is signed in.

use super::*;
use crate::ui::status_note::StatusNote;
use std::path::Path;

impl QiroApp {
    /// The account to show instead of `gone`: a connected one first, then
    /// one still connecting or not started. Never one that needs a sign-in.
    pub(in crate::ui) fn next_signed_in(
        &self,
        root: &Path,
        gone: &AccountKey,
    ) -> Option<AccountKey> {
        let pending = pending_deletes(root);
        list_accounts(root)
            .into_iter()
            .map(|record| record.key)
            .filter(|key| {
                key != gone && !pending.contains(key) && !self.background.deleting.contains_key(key)
            })
            .filter_map(|key| {
                let order = match self.background.client(&key).map(|client| &client.stage) {
                    Some(ClientStage::Ready(_)) => 0,
                    Some(ClientStage::Connecting(_)) => 1,
                    Some(ClientStage::Down(Down::NeedsSignIn | Down::SignedOut)) => return None,
                    Some(ClientStage::Down(Down::Failed(_))) => 3,
                    None if AccountPaths::for_root(root, &key).database_exists() => 2,
                    None => return None,
                };
                Some((order, key))
            })
            .min_by_key(|(order, _)| *order)
            .map(|(_, key)| key)
    }

    /// The client on screen ended its `logOut`.
    pub(in crate::ui) fn leave_logged_out_account(&mut self, cx: &mut Context<Self>) {
        let gone = self.session().map(|session| session.account.clone());
        let next = self.accounts_root().zip(gone).and_then(|(root, gone)| {
            // An account added twice goes back to the one it repeats.
            let back = self.account.accounts.add_return.clone();
            let next = back
                .filter(|(_, added)| *added == gone)
                .map(|(previous, _)| previous)
                .or_else(|| self.next_signed_in(&root, &gone))?;
            Some((root, gone, next))
        });
        match next {
            Some((root, gone, next)) => self.replace_logged_out(root, gone, next, cx),
            None => self.restart_live_connection(cx),
        }
    }

    pub(super) fn replace_logged_out(
        &mut self,
        root: std::path::PathBuf,
        gone: AccountKey,
        next: AccountKey,
        cx: &mut Context<Self>,
    ) {
        if qiro::settings::set_active_account(&root, &next).is_err() {
            self.restart_live_connection(cx);
            return;
        }
        let accounts = &mut self.account.accounts;
        accounts.add_return = None;
        let duplicate = accounts.duplicate_signed_out.as_ref() == Some(&gone);
        self.payments.marketplace.forget();
        self.clear_device_qr();
        crate::ui::spoiler_fx::forget_reveals();
        self.close_all_notify_windows(cx);
        self.close_screen_client(cx);
        qiro::local_path::sweep_account_media_cache(&gone);
        qiro::icon_badge::invalidate_icon_badge();
        self.disk_account_switched(next.clone(), cx);
        self.remove_account_in(root, &gone, cx);
        let app = cx.entity().downgrade();
        // window-scope: the account switch is the main window's, in place in a defer.
        // screen-scope: runs after the logged-out screen's goodbyes, deferred just before it (`screen_leaves_later`), and fills the empty screen.
        cx.defer(move |cx| {
            let _ = app.update(cx, |this, cx| {
                if this.live.is_some() || this.background.wiping() {
                    return;
                }
                match this.take_background_live(&next, cx) {
                    Some(live) if !this.goodbyes_due() => this.adopt_live(live, cx),
                    Some(live) => {
                        this.close_live_later(live, false, cx);
                        this.start_connection(cx);
                    }
                    None => this.start_connection(cx),
                }
                if duplicate {
                    this.set_note(StatusNote::error(tr(keys::Q_NOTES_ACCOUNT_ALREADY_ADDED)));
                }
            });
        });
    }
}
