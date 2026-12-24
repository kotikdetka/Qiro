//! The start page before signing in (tdesktop `intro_start.cpp`) and the
//! way back between the sign-in steps: one arrow in the corner and Escape,
//! both through `signin_back_to`.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::first_run_state::FirstRun;
use super::signin_motion::SignInForm;
use super::signin_restart::OverQr;
use super::signin_ui::PhoneStep;
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::ids::RequestId;
use qiro::lang::{keys, tr};
use qiro::state::Answer;
use qiro::telegram::envelope::AuthorizationState;

/// The width of every step's fields and buttons, and a button's height
/// (tdesktop `introNextButton`).
pub(super) const FORM_WIDTH: f32 = 300.;
const ACTION_HEIGHT: f32 = 42.;
/// The country button's height: a `.large()` field's.
pub(super) const FIELD_HEIGHT: f32 = 44.;

/// Where the start page is for this sign-in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Welcome {
    /// Telegram has not asked for the number yet.
    #[default]
    Undecided,
    Showing,
    /// Its button asked for the QR code; the page stays until the answer.
    Asking(RequestId),
    /// Left by its button: Back returns to it.
    Passed,
    /// Another account is signed in or the onboarding came first: the QR
    /// code opens at once (tdesktop `EnterPoint::Qr`).
    Skipped,
}

impl Welcome {
    fn on_screen(self) -> bool {
        matches!(self, Self::Showing | Self::Asking(_))
    }
}

/// What the back arrow returns to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SignInBack {
    Qr,
    Code,
    Password,
    Welcome,
    Account,
}

pub(super) fn picks_a_way_in(state: &AuthorizationState) -> bool {
    matches!(
        state,
        AuthorizationState::WaitPhoneNumber
            | AuthorizationState::WaitOtherDeviceConfirmation { .. }
    )
}

impl QiroApp {
    pub(super) fn welcome_visible(&self, state: &AuthorizationState) -> bool {
        picks_a_way_in(state) && self.auth_ui.signin.welcome.on_screen()
    }

    /// Per frame: decide once whether the start page shows, and leave it
    /// when its request is answered.
    pub(super) fn sync_welcome(&mut self, state: &AuthorizationState, cx: &mut Context<Self>) {
        match self.auth_ui.signin.welcome {
            Welcome::Undecided
                if self.live.is_some()
                    && picks_a_way_in(state)
                    && matches!(self.first_run, FirstRun::Done) =>
            {
                let first = qiro::settings::safe_app_root()
                    .is_none_or(|root| qiro::settings::list_accounts(&root).len() < 2);
                self.auth_ui.signin.welcome = if first {
                    Welcome::Showing
                } else {
                    self.request_qr_login(cx);
                    Welcome::Skipped
                };
            }
            Welcome::Asking(request) => {
                let answered = match self.live.as_mut() {
                    Some(live) => {
                        let session = &mut live.driver.session;
                        match session.acks.take(request) {
                            Some(Answer::Done | Answer::Failed(_)) => true,
                            None => session.requests.get(request).is_none(),
                        }
                    }
                    None => true,
                };
                if answered || !matches!(state, AuthorizationState::WaitPhoneNumber) {
                    self.auth_ui.signin.welcome = Welcome::Passed;
                }
            }
            _ => {}
        }
    }

    /// A step that has just come up takes the typing (tdesktop `Step`'s
    /// `setInnerFocus`).
    pub(super) fn focus_signin_step(
        &self,
        state: &AuthorizationState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page = self.signin_page();
        if page == self.auth_ui.signin.logo.page {
            return;
        }
        let ui = &self.auth_ui;
        let field = match (page.map(|page| page.form), state) {
            (Some(SignInForm::Phone), _) => ui.phone_input.focus_handle(cx),
            (Some(SignInForm::Recovery), _) => ui.recovery_code_input.focus_handle(cx),
            (
                Some(SignInForm::Own),
                AuthorizationState::WaitCode { .. } | AuthorizationState::WaitEmailCode { .. },
            ) => ui.code_input.focus_handle(cx),
            (Some(SignInForm::Own), AuthorizationState::WaitPassword { .. }) => {
                ui.password_input.focus_handle(cx)
            }
            // No field: the page itself, so Enter and Escape still work.
            (Some(_), _) => ui.signin.page_focus.clone(),
            (None, _) => return,
        };
        window.focus(&field, cx);
    }

    /// The start page's button: the QR code, asked for unless it is there.
    fn leave_welcome(&mut self, cx: &mut Context<Self>) {
        if self.auth_ui.signin.welcome != Welcome::Showing {
            return;
        }
        self.auth_ui.signin.over_qr = OverQr::Nothing;
        let asked = matches!(self.current_auth(), AuthorizationState::WaitPhoneNumber)
            .then(|| self.request_qr_login(cx))
            .flatten();
        self.auth_ui.signin.welcome = match (asked, self.live.as_mut()) {
            (Some(request), Some(live)) => {
                live.driver.session.acks.expect(request);
                Welcome::Asking(request)
            }
            _ => Welcome::Passed,
        };
        cx.notify();
    }

    /// Enter and Space press the start page's button.
    pub(super) fn signin_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if matches!(event.keystroke.key.as_str(), "enter" | "space")
            && self.welcome_visible(&self.current_auth())
        {
            self.leave_welcome(cx);
        }
    }

    pub(super) fn welcome_form(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let asking = matches!(self.auth_ui.signin.welcome, Welcome::Asking(_));
        div()
            .w_full()
            .child(
                primary_action("signin-start", tr(keys::START_MSGS), asking)
                    .debug_selector(|| "signin-start".into())
                    .on_click(cx.listener(|this, _, _, cx| this.leave_welcome(cx))),
            )
            .into_any_element()
    }

    pub(super) fn signin_back_to(&self) -> Option<SignInBack> {
        if self.signin_page().is_none() || self.auth_ui.signin.picker_open {
            return None;
        }
        let state = self.signin_shown_auth();
        let signin = &self.auth_ui.signin;
        if self.welcome_visible(&state) {
            return None;
        }
        match state {
            // The QR step is being dropped: only the added account's way out.
            _ if matches!(signin.over_qr, OverQr::Restarting(_)) => self
                .added_account_on_screen()
                .then_some(SignInBack::Account),
            AuthorizationState::WaitOtherDeviceConfirmation { .. }
                if signin.over_qr.shows_phone() =>
            {
                Some(SignInBack::Qr)
            }
            AuthorizationState::WaitCode { .. }
                if matches!(signin.phone_step, PhoneStep::Editing { .. }) =>
            {
                Some(SignInBack::Code)
            }
            _ if self.recovery_code_step() => Some(SignInBack::Password),
            _ if picks_a_way_in(&state) && signin.welcome == Welcome::Passed => {
                Some(SignInBack::Welcome)
            }
            _ => self
                .added_account_on_screen()
                .then_some(SignInBack::Account),
        }
    }

    pub(super) fn signin_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(back) = self.signin_back_to() else {
            return;
        };
        let signin = &mut self.auth_ui.signin;
        match back {
            SignInBack::Qr => signin.over_qr = OverQr::Nothing,
            SignInBack::Code => {
                if let PhoneStep::Editing { sent_to } = &mut signin.phone_step {
                    signin.phone_step = PhoneStep::CodeSentTo(std::mem::take(sent_to));
                }
            }
            SignInBack::Password => self.cancel_password_recovery(cx),
            SignInBack::Welcome => {
                signin.welcome = Welcome::Showing;
            }
            SignInBack::Account => self.cancel_added_account(window, cx),
        }
        cx.notify();
    }

    /// The round arrow in the page's corner.
    pub(super) fn signin_back_button(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.signin_back_to()?;
        Some(
            div()
                .absolute()
                .top(px(10.))
                .left(px(10.))
                .child(
                    Button::new("signin-back")
                        .ghost()
                        .icon(gpui_kit::assets::IconName::ArrowLeft)
                        .size(px(40.))
                        .rounded(px(20.))
                        .debug_selector(|| "signin-back".into())
                        .accessibility_label(tr(keys::Q_OPS_BACK))
                        .on_click(cx.listener(|this, _, window, cx| this.signin_back(window, cx))),
                )
                .into_any_element(),
        )
    }
}

/// A step's main action; disabled while a sign-in request is in flight so
/// it can't be submitted twice.
pub(super) fn primary_action(id: &'static str, label: &'static str, busy: bool) -> Button {
    Button::new(id)
        .label(label)
        .primary()
        .w_full()
        .h(px(ACTION_HEIGHT))
        .rounded(px(ACTION_HEIGHT / 2.))
        .loading(busy)
        .disabled(busy)
}

/// Another way on under the main action, in the link colour.
pub(super) fn link_action(id: &'static str, label: impl Into<SharedString>) -> Button {
    Button::new(id).label(label).link().self_center()
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "signin_welcome_tests.rs"]
mod tests;
