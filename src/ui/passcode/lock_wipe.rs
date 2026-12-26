//! "Wipe after wrong tries" (mokaGram `passguard.wipe` and
//! `passguard.wipe_action`, `mokagram_passcode_guard.cpp`): after that many
//! wrong passcodes in a row Qiro logs out of every account, as the lock
//! screen's Log out does, or also wipes its own files. Off by default.

use super::*;
use crate::ui::settings_window::rows::choice_row;
use qiro::lang::{keys, tr, tr_with};
use qiro::passcode::WipeAction;

impl QiroApp {
    /// The lock screen's line for a wrong passcode, with the tries left
    /// before the wipe when it is on (mokaGram `AttemptsBeforeWipe`).
    pub(super) fn wrong_passcode_text(&self) -> String {
        let left = self
            .passcode_root()
            .and_then(|root| passcode::tries_before_wipe(&root, &global_unlock()));
        match left {
            Some(n) => tr_with(keys::Q_PREFS_WIPE_TRIES_LEFT, &[("n", &n.to_string())]),
            None => PasscodeError::Wrong.to_string(),
        }
    }

    /// An unlock refused for a reason other than a wrong passcode or a
    /// flood wait: the wipe limit wipes, anything else is shown.
    pub(super) fn unlock_refused(
        &mut self,
        err: PasscodeError,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let PasscodeError::WipeLimit { action } = err else {
            self.lock_failed(err.to_string(), cx);
            return;
        };
        let root = self.passcode_root();
        self.confirm_lock_logout_in(root.clone(), window, cx);
        // Only a wipe that began lifted the lock; one that did not keeps
        // every file, the passcode with them.
        if action == WipeAction::Everything
            && !self.account.passcode.is_locked()
            && let Some(root) = root
        {
            passcode::erase_app_files(&root);
        }
    }

    fn set_wipe(&mut self, after: u32, action: WipeAction, cx: &mut Context<Self>) {
        // A running job saves the config it loaded before hashing.
        if self.account.passcode.job.is_running() {
            return;
        }
        if self.save_passcode_setting(|root| passcode::set_wipe(root, after, action)) {
            let locks = &mut self.account.passcode.lock_inactive;
            locks.wipe_after = after;
            locks.wipe_action = action;
        }
        cx.notify();
    }

    /// The two wipe settings of the passcode box: how many wrong tries,
    /// and (once that is on) what the wipe does.
    pub(super) fn wipe_rows(&mut self, busy: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let locks = self.account.passcode.lock_inactive;
        let tries = passcode::WIPE_AFTER_CHOICES
            .iter()
            .map(|&n| {
                let label = match n {
                    0 => tr(keys::Q_PREFS_LOCK_INACTIVE_OFF).to_string(),
                    n => n.to_string(),
                };
                (n, label.into())
            })
            .collect();
        let owner = cx.entity().downgrade();
        let mut rows = vec![choice_row(
            "passcode-wipe-after",
            tr(keys::Q_PREFS_WIPE_AFTER),
            tries,
            locks.wipe_after,
            busy,
            move |after, _, cx| {
                let _ = owner.update(cx, |this, cx| {
                    let action = this.account.passcode.lock_inactive.wipe_action;
                    this.set_wipe(after, action, cx)
                });
            },
            cx,
        )];
        if locks.wipe_after > 0 {
            let owner = cx.entity().downgrade();
            rows.push(choice_row(
                "passcode-wipe-action",
                tr(keys::Q_PREFS_WIPE_ACTION),
                vec![
                    (
                        WipeAction::LogOut,
                        tr(keys::Q_PREFS_WIPE_ACTION_LOG_OUT).into(),
                    ),
                    (
                        WipeAction::Everything,
                        tr(keys::Q_PREFS_WIPE_ACTION_EVERYTHING).into(),
                    ),
                ],
                locks.wipe_action,
                busy,
                move |action, _, cx| {
                    let _ = owner.update(cx, |this, cx| {
                        let after = this.account.passcode.lock_inactive.wipe_after;
                        this.set_wipe(after, action, cx)
                    });
                },
                cx,
            ));
        }
        rows
    }
}
