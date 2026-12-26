//! "Log in by phone number" under the QR code. TDLib takes no number on the
//! QR step, so Continue closes the client, deletes the unfinished sign-in's
//! database and connects again (`ConnectDriver::can_restart_sign_in`); the
//! new client is sent the number. None of it waits for the network. The page keeps the phone form, its button busy, all the way.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::on_screen::OnScreen;
use super::signin_clock::Ticker;
use super::signin_welcome::Welcome;
use crate::ui::status_note::StatusNote;
use gpui_kit::*;
use qiro::ids::AccountKey;
use qiro::lang::{keys, tr};
use qiro::phone::Country;
use qiro::settings::AccountPaths;
use qiro::telegram::envelope::AuthorizationState;

/// What covers the QR code.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum OverQr {
    #[default]
    Nothing,
    PhoneForm,
    /// Continue was pressed: the QR step is being dropped, and the number
    /// goes out once the new client asks for it.
    Restarting(PhoneRestart),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct PhoneRestart {
    pub(super) account: AccountKey,
    pub(super) old_step: OldStep,
    pub(super) number: String,
    /// The number as the phone field groups it.
    pub(super) shown: String,
    pub(super) countries: Vec<Country>,
}

/// The QR step TDLib keeps in the account's database.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OldStep {
    Kept,
    /// Its database was deleted: never twice, the next one may be signed in.
    Deleted,
}

impl OverQr {
    pub(super) fn shows_phone(&self) -> bool {
        !matches!(self, Self::Nothing)
    }
}

/// What a frame does with a restart.
#[derive(Debug, PartialEq, Eq)]
enum RestartStep {
    Wait,
    Send,
    /// The database could not be deleted: the QR step is still there.
    Refused,
    /// The client on screen has nothing to do with it.
    Drop,
}

impl PhoneRestart {
    fn step(&self, account: &AccountKey, auth: &AuthorizationState) -> RestartStep {
        if *account != self.account {
            return RestartStep::Drop;
        }
        match auth {
            AuthorizationState::WaitPhoneNumber => RestartStep::Send,
            AuthorizationState::WaitOtherDeviceConfirmation { .. } => RestartStep::Refused,
            AuthorizationState::WaitTdlibParameters
            | AuthorizationState::LoggingOut
            | AuthorizationState::Closing
            | AuthorizationState::Closed
            // Its Retry connects again, and the number goes out then.
            | AuthorizationState::StartupFailed(_) => RestartStep::Wait,
            _ => RestartStep::Drop,
        }
    }
}

impl QiroApp {
    pub(super) fn phone_restarting(&self) -> bool {
        matches!(self.auth_ui.signin.over_qr, OverQr::Restarting(_))
    }

    /// The state the sign-in page draws: during a restart the phone form
    /// stays through the states between the two clients. A failed start or
    /// a dead connection still shows itself, with its Retry.
    pub(super) fn signin_shown_auth(&self) -> AuthorizationState {
        let auth = self.current_auth();
        if self.phone_restarting()
            && matches!(
                auth,
                AuthorizationState::WaitOtherDeviceConfirmation { .. }
                    | AuthorizationState::WaitTdlibParameters
                    | AuthorizationState::LoggingOut
                    | AuthorizationState::Closing
            )
        {
            return AuthorizationState::WaitPhoneNumber;
        }
        auth
    }

    /// The page names a refused request under its button, so no toast does.
    pub(super) fn signin_error_inline(&self) -> bool {
        let state = self.signin_shown_auth();
        !self.welcome_visible(&state)
            && (self.signin_phone_visible(&state)
                || matches!(
                    state,
                    AuthorizationState::WaitCode { .. } | AuthorizationState::WaitEmailCode { .. }
                ))
    }

    /// Continue on the phone form over the QR code.
    pub(super) fn restart_with_phone(
        &mut self,
        number: String,
        shown: String,
        cx: &mut Context<Self>,
    ) {
        let countries = self.signin_countries();
        let Some(live) = self.live.as_ref() else {
            return;
        };
        if live.driver.can_restart_sign_in() {
            self.auth_ui.signin.over_qr = OverQr::Restarting(PhoneRestart {
                account: live.driver.session.account.clone(),
                old_step: OldStep::Kept,
                number,
                shown,
                countries,
            });
            self.auth_ui.signin.picker_open = false;
            self.auth_ui.signin.error_clock.clear();
            self.restart_live_connection(cx);
        } else {
            self.phone_not_sent();
        }
        cx.notify();
    }

    /// Before the restart's client opens `account`, its last one closed:
    /// delete the unfinished sign-in. Only TDLib's database: the account's
    /// settings stay.
    pub(super) fn delete_old_qr_step(&mut self, account: &AccountKey, paths: &AccountPaths) {
        let OverQr::Restarting(restart) = &mut self.screen.auth_ui.signin.over_qr else {
            return;
        };
        if restart.account != *account || restart.old_step == OldStep::Deleted {
            return;
        }
        restart.old_step = OldStep::Deleted;
        let folder = &paths.tdlib_database;
        if let Err(err) =
            std::fs::remove_dir_all(folder).and_then(|()| std::fs::create_dir_all(folder))
        {
            eprintln!("qiro: the unfinished sign-in stays: {}", err.kind());
        }
    }

    fn phone_not_sent(&mut self) {
        self.set_note(StatusNote::error(tr(
            keys::Q_NOTES_COULDNT_SUBMIT_THE_PHONE_NUMBER,
        )));
    }

    /// Per frame: send the number once the new client asks for it. With no
    /// client on screen (between the two) there is nothing to do yet.
    pub(super) fn sync_phone_restart(&mut self, auth: &AuthorizationState, cx: &mut Context<Self>) {
        let OverQr::Restarting(restart) = &self.auth_ui.signin.over_qr else {
            return;
        };
        let Some(session) = self.live.as_ref().map(|live| &live.driver.session) else {
            return;
        };
        let step = restart.step(&session.account, auth);
        if step == RestartStep::Wait {
            return;
        }
        let over = std::mem::take(&mut self.auth_ui.signin.over_qr);
        match (step, over) {
            (RestartStep::Send, OverQr::Restarting(restart)) => {
                self.send_phone(&restart.number, restart.shown, cx);
            }
            (RestartStep::Refused, _) => {
                self.auth_ui.signin.over_qr = OverQr::PhoneForm;
                self.phone_not_sent();
            }
            // Another account's sign-in decides its own start page.
            _ => self.auth_ui.signin.welcome = Welcome::default(),
        }
        cx.notify();
    }

    /// The new screen (`replace_screen`) keeps the page of a restart under
    /// way: the form, its text and its focus.
    pub(super) fn keep_phone_restart(&mut self, old: &mut OnScreen) {
        if matches!(old.auth_ui.signin.over_qr, OverQr::Restarting(_)) {
            let new = &mut self.screen.auth_ui;
            std::mem::swap(&mut new.signin, &mut old.auth_ui.signin);
            std::mem::swap(&mut new.phone_input, &mut old.auth_ui.phone_input);
            // Its tick was the old screen's.
            new.signin.ticker = Ticker::Idle;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{OldStep, PhoneRestart, RestartStep};
    use qiro::ids::AccountKey;
    use qiro::telegram::envelope::AuthorizationState;

    #[test]
    fn the_number_waits_for_the_next_client_and_a_refusal_gives_the_form_back() {
        let restart = PhoneRestart {
            account: AccountKey::primary(),
            old_step: OldStep::Kept,
            number: "+15550100000".into(),
            shown: "+1 555 010 0000".into(),
            countries: Vec::new(),
        };
        let own = AccountKey::primary();
        let qr = AuthorizationState::WaitOtherDeviceConfirmation {
            link: String::new(),
        };
        for (auth, step) in [
            (AuthorizationState::WaitTdlibParameters, RestartStep::Wait),
            (AuthorizationState::WaitPhoneNumber, RestartStep::Send),
            (qr, RestartStep::Refused),
            (AuthorizationState::Ready, RestartStep::Drop),
        ] {
            assert_eq!(restart.step(&own, &auth), step, "{auth:?}");
        }
        let other = AccountKey::new("other").unwrap();
        assert_eq!(
            restart.step(&other, &AuthorizationState::WaitPhoneNumber),
            RestartStep::Drop
        );
    }
}
