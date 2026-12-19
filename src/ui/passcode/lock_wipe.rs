//! "Wipe after wrong tries" (mokaGram `passguard.wipe` and
//! `passguard.wipe_action`, `mokagram_passcode_guard.cpp`): after that many
//! wrong passcodes in a row Qiro logs out of every account, as the lock
//! screen's Log out does, or also wipes its own files. Off by default.

use super::*;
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
    pub(super) fn wipe_section(&mut self, busy: bool, cx: &mut Context<Self>) -> Div {
        let locks = self.account.passcode.lock_inactive;
        let mut after = div().flex().flex_wrap().gap_1();
        for n in passcode::WIPE_AFTER_CHOICES {
            let label = match n {
                0 => tr(keys::Q_PREFS_LOCK_INACTIVE_OFF).to_string(),
                n => n.to_string(),
            };
            after = after.child(
                Button::new(SharedString::from(format!("wipe-after-{n}")))
                    .label(label)
                    .outline()
                    .selected(n == locks.wipe_after)
                    .disabled(busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let action = this.account.passcode.lock_inactive.wipe_action;
                        this.set_wipe(n, action, cx)
                    })),
            );
        }
        let mut action = div().flex().flex_wrap().gap_1();
        for (id, choice, key) in [
            (
                "log-out",
                WipeAction::LogOut,
                keys::Q_PREFS_WIPE_ACTION_LOG_OUT,
            ),
            (
                "everything",
                WipeAction::Everything,
                keys::Q_PREFS_WIPE_ACTION_EVERYTHING,
            ),
        ] {
            action = action.child(
                Button::new(SharedString::from(format!("wipe-action-{id}")))
                    .label(tr(key))
                    .outline()
                    .selected(choice == locks.wipe_action)
                    .disabled(busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let after = this.account.passcode.lock_inactive.wipe_after;
                        this.set_wipe(after, choice, cx)
                    })),
            );
        }
        let muted = cx.theme().muted_foreground;
        let title = |key| div().text_sm().font_semibold().child(tr(key));
        let note = |key| div().text_xs().text_color(muted).child(tr(key));
        let what = (locks.wipe_after > 0).then(|| {
            div()
                .pt_2()
                .flex()
                .flex_col()
                .gap_1()
                .child(title(keys::Q_PREFS_WIPE_ACTION))
                .child(action)
                .child(note(keys::Q_PREFS_WIPE_ACTION_NOTE))
        });
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(title(keys::Q_PREFS_WIPE_AFTER))
            .child(after)
            .child(note(keys::Q_PREFS_WIPE_AFTER_NOTE))
            .children(what)
    }
}
