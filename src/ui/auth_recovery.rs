#![deny(clippy::indexing_slicing)]
use super::app::QiroApp;
use super::signin_welcome::{link_action, primary_action};
use crate::ui::status_note::StatusNote;
use gpui_kit::component::input::{Input, InputContentType};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::composer::should_send_on_enter;
use qiro::lang::{keys, tr};
use qiro::state::PasswordRecovery;
use qiro::telegram::envelope::AuthorizationState;
use zeroize::Zeroize;
/// Slice A10: 2FA password recovery UI. "Forgot password?" on the auth
/// password screen sends `requestAuthenticationPasswordRecovery` (the code
/// is emailed); the screen switches to recovery-code entry, which submits
/// `recoverAuthenticationPassword`. The code is zeroized after the send and
/// never stored — the A2 rule (auth secrets ride the request JSON only).
///
/// Recovery removes 2FA (empty new password/hint); the status note points
/// at Settings → Two-Step Verification to re-enable it (slice A2).
/// `checkAuthenticationPasswordRecoveryCode` is deliberately not called:
/// `recoverAuthenticationPassword` validates the code itself, so the extra
/// round-trip adds nothing.
/// Slice A10: wire Enter in the recovery-code field to submit. Called
/// from `QiroApp::new_with_demo` next to the other auth-input
/// subscriptions.
pub(crate) fn subscribe_recovery_input(
    input: &Entity<TextareaState>,
    window: &mut Window,
    cx: &mut Context<QiroApp>,
) {
    cx.subscribe_in(
        input,
        window,
        |this, state, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { secondary, shift } = event {
                let marked = state.update(cx, |input, cx| input.marked_text_range(window, cx));
                if should_send_on_enter(
                    qiro::composer::enter_event_from_kit(*shift, *secondary, marked),
                    // Recovery-code form: Enter always submits (not a chat
                    // composer — the send-key setting does not apply).
                    qiro::composer::SendKeyMode::Enter,
                ) {
                    this.submit_recovery_code(window, cx);
                }
            }
        },
    )
    .detach();
}

impl QiroApp {
    /// The password screen asks for the emailed code: the server accepted
    /// the recovery request.
    pub(crate) fn recovery_code_step(&self) -> bool {
        self.live.as_ref().is_some_and(|live| {
            live.driver.session.auth_state.password_recovery == PasswordRecovery::CodeSent
        })
    }

    /// Slice A10: start 2FA password recovery. No local cooldown: a
    /// too-early request fails server-side (429) and surfaces via
    /// `last_auth_error`.
    pub(crate) fn request_password_recovery(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(live) = self.live.as_mut() else {
            return;
        };
        if !matches!(
            live.driver.session.auth,
            AuthorizationState::WaitPassword {
                has_recovery_email: true
            }
        ) {
            return;
        }
        let Some(result) = self.send_auth(|driver| driver.request_password_recovery()) else {
            return;
        };
        match result {
            // The code step opens when the server answers `ok`
            // (`PasswordRecovery::CodeSent`); a refusal shows as the auth
            // error on the password step.
            Ok(_) => {
                self.auth_ui
                    .recovery_code_input
                    .update(cx, |input, cx| input.set_value("", window, cx));
            }
            Err(_) => {
                self.set_note(StatusNote::error(tr(
                    keys::Q_MISC_COULD_NOT_REQUEST_A_RECOVERY,
                )));
            }
        }
        cx.notify();
    }

    /// Slice A10: submit the emailed recovery code.
    pub(crate) fn submit_recovery_code(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(live) = self.live.as_mut() else {
            return;
        };
        if !matches!(
            live.driver.session.auth,
            AuthorizationState::WaitPassword { .. }
        ) {
            return;
        }
        let mut code = self
            .screen
            .auth_ui
            .recovery_code_input
            .read(cx)
            .value()
            .to_string();
        let result = self.send_auth(|driver| driver.submit_recovery_code(&code));
        code.zeroize();
        let Some(result) = result else {
            return;
        };
        match result {
            // The field keeps the code until the step is done: a rejected
            // one is corrected, not retyped (`sync_auth_forms` clears it).
            Ok(_) => {
                self.set_note(StatusNote::silent(tr(
                    keys::Q_MISC_RECOVERY_CODE_SUBMITTED_2FA_WILL,
                )));
            }
            Err(_) => {
                self.set_note(StatusNote::error(tr(
                    keys::Q_MISC_COULD_NOT_SUBMIT_RECOVERY_CODE,
                )));
            }
        }
        cx.notify();
    }

    /// Slice A10: leave recovery-code entry, back to password entry.
    pub(crate) fn cancel_password_recovery(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            live.driver.session.cancel_password_recovery();
        }
        cx.notify();
    }

    /// Slice A10: the auth password-screen section — password entry, or
    /// recovery-code entry when `recovery_mode` is set. "Forgot password?"
    /// only appears when the server advertised a recovery email.
    pub(crate) fn auth_password_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let recovery_mode = self.recovery_code_step();
        let busy = self.auth_submit_busy();
        let has_recovery_email = matches!(
            self.current_auth(),
            AuthorizationState::WaitPassword {
                has_recovery_email: true
            }
        );
        let column = div().flex().flex_col().gap_3();
        if recovery_mode {
            column
                .child(
                    Textarea::new(&self.auth_ui.recovery_code_input)
                        .aria_label(tr(keys::Q_MISC_PASSWORD_RECOVERY_CODE))
                        .large(),
                )
                .child(
                    div()
                        .text_xs()
                        .text_center()
                        .text_color(cx.theme().muted_foreground)
                        .child(tr(keys::Q_MISC_RECOVERY_CODE_SENT_CHECK_YOUR))
                        .child(tr(keys::Q_MISC_SENT_SECURELY_TO_TELEGRAM)),
                )
                .child(
                    primary_action("submit-recovery-code", tr(keys::CONTINUE), busy).on_click(
                        cx.listener(|this, _, window, cx| {
                            this.submit_recovery_code(window, cx);
                        }),
                    ),
                )
                .child(
                    link_action("resend-recovery-code", tr(keys::Q_MISC_RESEND_CODE))
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.request_password_recovery(window, cx);
                        })),
                )
        } else {
            column
                .child(
                    Input::new(&self.auth_ui.password_input)
                        .aria_label(tr(keys::Q_MISC_TWO_STEP_VERIFICATION_PASSWORD))
                        .content_type(InputContentType::Password)
                        .large(),
                )
                .child(
                    primary_action("submit-password", tr(keys::CONTINUE), busy).on_click(
                        cx.listener(|this, _, window, cx| {
                            this.submit_password(window, cx);
                        }),
                    ),
                )
                .when(has_recovery_email, |this| {
                    this.child(
                        link_action("forgot-password", tr(keys::Q_MISC_FORGOT_PASSWORD))
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.request_password_recovery(window, cx);
                            })),
                    )
                })
        }
    }
}
