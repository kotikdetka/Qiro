//! "Log in by phone number" under the QR code. TDLib takes no number on the
//! QR step, so Continue drops the unfinished sign-in
//! (`ConnectDriver::restart_sign_in`) and the next client is sent the
//! number. The page keeps the phone form, its button busy, all the way.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::on_screen::OnScreen;
use super::signin_clock::Ticker;
use super::signin_welcome::Welcome;
use crate::ui::status_note::StatusNote;
use gpui_kit::*;
use qiro::ids::AccountKey;
use qiro::ids::RequestId;
use qiro::lang::{keys, tr};
use qiro::phone::Country;
use qiro::state::ShutdownPhase;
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
    /// The `logOut` that drops the QR step.
    pub(super) request: RequestId,
    pub(super) number: String,
    /// The number as the phone field groups it.
    pub(super) shown: String,
    pub(super) countries: Vec<Country>,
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
    /// The `logOut` was refused: the QR step is still there.
    Refused,
    /// The client on screen has nothing to do with it.
    Drop,
}

impl PhoneRestart {
    fn step(
        &self,
        account: &AccountKey,
        auth: &AuthorizationState,
        shutdown: &ShutdownPhase,
    ) -> RestartStep {
        if *account != self.account {
            return RestartStep::Drop;
        }
        match auth {
            AuthorizationState::WaitPhoneNumber => RestartStep::Send,
            AuthorizationState::WaitOtherDeviceConfirmation { .. } if shutdown.is_running() => {
                RestartStep::Refused
            }
            AuthorizationState::WaitOtherDeviceConfirmation { .. }
            | AuthorizationState::WaitTdlibParameters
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
        let Some(live) = self.live.as_mut() else {
            return;
        };
        match live.driver.restart_sign_in() {
            Ok(request) => {
                let account = live.driver.session.account.clone();
                self.auth_ui.signin.over_qr = OverQr::Restarting(PhoneRestart {
                    account,
                    request,
                    number,
                    shown,
                    countries,
                });
                self.auth_ui.signin.picker_open = false;
                self.auth_ui.signin.error_clock.clear();
            }
            Err(_) => self.phone_not_sent(),
        }
        cx.notify();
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
        let step = restart.step(&session.account, auth, &session.shutdown);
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
    use super::{PhoneRestart, RestartStep};
    use qiro::ids::{AccountKey, RequestId};
    use qiro::state::ShutdownPhase;
    use qiro::telegram::envelope::AuthorizationState;

    #[test]
    fn the_number_waits_for_the_next_client_and_a_refusal_gives_the_form_back() {
        let restart = PhoneRestart {
            account: AccountKey::primary(),
            request: RequestId(7),
            number: "+15550100000".into(),
            shown: "+1 555 010 0000".into(),
            countries: Vec::new(),
        };
        let own = AccountKey::primary();
        let qr = AuthorizationState::WaitOtherDeviceConfirmation {
            link: String::new(),
        };
        let out = ShutdownPhase::LogoutRequested(RequestId(7));
        let running = ShutdownPhase::Active;
        for (auth, shutdown, step) in [
            (&qr, &out, RestartStep::Wait),
            (
                &AuthorizationState::LoggingOut,
                &ShutdownPhase::CloseRequested,
                RestartStep::Wait,
            ),
            (
                &AuthorizationState::WaitTdlibParameters,
                &running,
                RestartStep::Wait,
            ),
            (
                &AuthorizationState::WaitPhoneNumber,
                &running,
                RestartStep::Send,
            ),
            (&qr, &running, RestartStep::Refused),
            (&AuthorizationState::Ready, &running, RestartStep::Drop),
        ] {
            assert_eq!(restart.step(&own, auth, shutdown), step, "{auth:?}");
        }
        let other = AccountKey::new("other").unwrap();
        assert_eq!(
            restart.step(&other, &AuthorizationState::WaitPhoneNumber, &running),
            RestartStep::Drop
        );
    }
}
