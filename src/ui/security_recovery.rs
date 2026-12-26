//! Batch 6: the two-step verification screens added next to the A2 forms —
//! recovery-email code entry (tdesktop `CloudPasswordEmailConfirm`),
//! "Forgot password?" with the emailed code, reset with the 7-day wait
//! and its cancel (`settings_cloud_password_input.cpp`), and the login
//! email (`settings_cloud_password_login_email*.cpp`).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::*;
use crate::ui::settings_window::rows::{
    CARD_GAP, ROW_TITLE_SIZE, card, card_note, field_block, section_heading, side_action,
};
use gpui_kit::component::button::*;
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr, tr_with};
use qiro::state::{TwofaNotice, format_reset_duration};
use qiro::telegram::envelope::PasswordState;
use zeroize::Zeroize;

/// An inline confirmation on the recovery screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TwofaConfirm {
    /// "Reset" the password (7-day wait); `with_email` picks the wording.
    Reset { with_email: bool },
    /// Cancel the pending reset.
    CancelReset,
    /// Abort the pending recovery email (TGX `AbortRecoveryEmailConfirm`).
    /// Inline in the 2FA box like the others: a separate confirm box
    /// would open under it and show only once it closed.
    AbortRecoveryEmail,
}

fn now_secs() -> i64 {
    (qiro::state::unix_ms_now() / 1000) as i64
}

/// The login email for its row, when the account has one: the address
/// with most of it hidden, or "Off".
pub(super) fn login_email_shown(state: &PasswordState) -> Option<SharedString> {
    let pattern = &state.login_email_address_pattern;
    if pattern.is_empty() {
        return None;
    }
    // Telegram sends a blank-ish pattern for "off".
    Some(if pattern.contains(' ') {
        tr(keys::SETTINGS_CLOUD_PASSWORD_OFF).into()
    } else {
        pattern.clone().into()
    })
}

impl QiroApp {
    /// The one-time result line of a finished step (tdesktop's inform
    /// boxes), shown above the status screen.
    pub(super) fn twofa_notice_line(&self) -> Option<String> {
        let notice = self.session()?.auth_state.twofa_flow.notice()?;
        Some(match notice {
            TwofaNotice::PasswordRemoved => tr(keys::CLOUD_PASSWORD_REMOVED).to_string(),
            TwofaNotice::PasswordRecovered => tr(keys::CLOUD_PASSWORD_UPDATED).to_string(),
            TwofaNotice::ResetPending { reset_date } => tr_with(
                keys::SETTINGS_CLOUD_PASSWORD_RESET_IN,
                &[(
                    "duration",
                    &(format_reset_duration(i64::from(reset_date) - now_secs())).to_string(),
                )],
            ),
            TwofaNotice::ResetDeclined { retry_date } => tr_with(
                keys::CLOUD_PASSWORD_RESET_LATER,
                &[(
                    "duration",
                    &(format_reset_duration(i64::from(retry_date) - now_secs())).to_string(),
                )],
            ),
            TwofaNotice::ResetCancelled => tr(keys::Q_PREFS_PASSWORD_RESET_CANCELED).to_string(),
            TwofaNotice::LoginEmailChanged => {
                tr(keys::SETTINGS_CLOUD_LOGIN_EMAIL_SUCCESS).to_string()
            }
            TwofaNotice::RecoveryEmailConfirmed => {
                tr(keys::Q_PREFS_YOUR_RECOVERY_EMAIL_IS_CONFIRMED).to_string()
            }
        })
    }

    /// The field for the code from an email, under what it is for.
    fn twofa_code_field(&self, about: String, name: &'static str) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(CARD_GAP))
            .child(div().px_4().text_size(ROW_TITLE_SIZE).child(about))
            .child(Input::new(&self.twofa.code).aria_label(name).h(px(40.)))
    }

    /// The pending recovery email: code entry, resend, abort. Its Confirm
    /// is the box's wide button.
    pub(super) fn twofa_pending_email_block(
        &self,
        cx: &mut Context<Self>,
        pattern: &str,
        loading: bool,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(CARD_GAP))
            .child(section_heading(tr(keys::CLOUD_PASSWORD_CONFIRM), cx))
            .child(self.twofa_code_field(
                tr_with(keys::CLOUD_PASSWORD_WAITING_CODE, &[("email", pattern)]),
                tr(keys::Q_PREFS_RECOVERY_EMAIL_CONFIRMATION_CODE),
            ))
            .child(
                side_action("twofa-resend-code", tr(keys::CLOUD_PASSWORD_RESEND), cx)
                    .w_full()
                    .disabled(loading)
                    .on_click(cx.listener(|this, _, _, cx| this.resend_twofa_code(cx))),
            )
            .child(
                // TGX `AbortRecoveryEmail`, confirmed in place
                // (`AbortRecoveryEmailConfirm`).
                self.twofa_confirm_or(
                    cx,
                    tr(keys::Q_PREFS_ABORT_RECOVERY_EMAIL_SETUP),
                    tr(keys::Q_PEOPLE_ARE_YOU_SURE_YOU_WANT),
                    TwofaConfirm::AbortRecoveryEmail,
                    tr(keys::Q_PEOPLE_ABORT),
                    tr(keys::CANCEL),
                    loading,
                ),
            )
    }

    pub(super) fn submit_twofa_email_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut code = self.twofa.code.read(cx).value().trim().to_string();
        if code.is_empty() {
            self.twofa
                .set_notice(Some(tr(keys::Q_PREFS_ENTER_THE_CODE_FROM_THE).into()));
            cx.notify();
            return;
        }
        let sent = match self.live.as_mut() {
            Some(live) => live.driver.check_recovery_email_code(&code).is_ok(),
            None => true,
        };
        code.zeroize();
        self.twofa
            .set_notice((!sent).then(|| tr(keys::Q_OPS_REQUEST_NOT_SENT).to_string()));
        let _ = window;
        cx.notify();
    }

    /// "Forgot password?" link under the forms that ask for the current
    /// password.
    pub(super) fn twofa_forgot_link(&self, cx: &mut Context<Self>) -> Button {
        side_action("twofa-forgot", tr(keys::Q_PREFS_FORGOT_PASSWORD), cx)
            .w_full()
            .on_click(cx.listener(|this, _, window, cx| {
                this.goto_twofa_view(TwofaView::Recover, window, cx);
                cx.notify();
            }))
    }

    /// Recovery / reset screen.
    pub(super) fn twofa_recover_body(
        &self,
        cx: &mut Context<Self>,
        body: Div,
    ) -> (Div, Option<Button>) {
        let session = self.session();
        let state = session
            .as_ref()
            .and_then(|s| s.auth_state.password_state.get().cloned());
        let code_sent_to = session
            .as_ref()
            .and_then(|s| s.auth_state.twofa_flow.recovery().map(str::to_string));
        let loading = session
            .as_ref()
            .is_some_and(|s| s.auth_state.password_state_loading());
        let Some(state) = state else {
            return (
                body.children(crate::ui::gift_send_ui::waiting_rows(3)),
                None,
            );
        };
        let line = |text: String| div().px_4().text_size(ROW_TITLE_SIZE).child(text);
        // A reset is already counting down.
        if state.pending_reset_date > 0 {
            let left = i64::from(state.pending_reset_date) - now_secs();
            if left > 0 {
                let body = body
                    .child(line(tr_with(
                        keys::SETTINGS_CLOUD_PASSWORD_RESET_IN,
                        &[("duration", &(format_reset_duration(left)).to_string())],
                    )))
                    .child(self.twofa_confirm_or(
                        cx,
                        tr(keys::CLOUD_PASSWORD_RESET_CANCEL_TITLE),
                        tr(keys::CLOUD_PASSWORD_RESET_CANCEL_SURE),
                        TwofaConfirm::CancelReset,
                        tr(keys::BOX_YES),
                        tr(keys::BOX_NO),
                        loading,
                    ));
                return (body, None);
            }
            let reset = Button::new("twofa-reset-now")
                .label(tr(keys::CLOUD_PASSWORD_RESET_READY))
                .primary()
                .disabled(loading)
                .on_click(cx.listener(|this, _, _, cx| {
                    let sent = this
                        .live
                        .as_mut()
                        .is_none_or(|live| live.driver.reset_twofa_password().is_ok());
                    this.twofa_sent(sent);
                    cx.notify();
                }));
            return (
                body.child(line(
                    tr(keys::Q_PREFS_THE_WAITING_PERIOD_IS_OVER).to_string(),
                )),
                Some(reset),
            );
        }
        let ask_code = cx.listener(|this, _: &ClickEvent, _, cx| {
            let sent = this
                .live
                .as_mut()
                .is_none_or(|live| live.driver.request_twofa_recovery_code().is_ok());
            this.twofa_sent(sent);
            cx.notify();
        });
        if let Some(pattern) = code_sent_to {
            let body = body
                .child(self.twofa_code_field(
                    tr_with(keys::SIGNIN_RECOVER_DESC, &[("email", &pattern)]),
                    tr(keys::Q_PREFS_PASSWORD_RECOVERY_CODE),
                ))
                .child(self.twofa_new_field(cx))
                .child(self.twofa_hint_field(cx))
                .child(card_note(tr(keys::Q_PREFS_LEAVE_THE_PASSWORD_EMPTY_TO), cx))
                .child(
                    side_action("twofa-recover-resend", tr(keys::CLOUD_PASSWORD_RESEND), cx)
                        .w_full()
                        .disabled(loading)
                        .on_click(ask_code),
                )
                .child(self.twofa_reset_by_email(cx, loading));
            let save = Button::new("twofa-recover-submit")
                .label(tr(keys::SETTINGS_SAVE))
                .primary()
                .disabled(loading)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.submit_twofa_recovery(window, cx);
                }));
            return (body, Some(save));
        }
        if state.has_recovery_email_address {
            let send = Button::new("twofa-send-recovery-code")
                .label(tr(keys::Q_PREFS_SEND_CODE))
                .primary()
                .disabled(loading)
                .on_click(ask_code);
            let body = body
                .child(line(tr(keys::Q_PREFS_WELL_SEND_A_CODE_TO).to_string()))
                .child(self.twofa_reset_by_email(cx, loading));
            return (body, Some(send));
        }
        let body = body.child(self.twofa_confirm_or(
            cx,
            tr(keys::CLOUD_PASSWORD_RESET_READY),
            tr(keys::CLOUD_PASSWORD_RESET_NO_EMAIL),
            TwofaConfirm::Reset { with_email: false },
            tr(keys::CLOUD_PASSWORD_RESET_OK),
            tr(keys::CANCEL),
            loading,
        ));
        (body, None)
    }

    /// "Unable to access your email?": the 7-day reset.
    fn twofa_reset_by_email(&self, cx: &mut Context<Self>, loading: bool) -> Div {
        self.twofa_confirm_or(
            cx,
            tr(keys::SIGNIN_TRY_PASSWORD),
            tr(keys::CLOUD_PASSWORD_RESET_WITH_EMAIL),
            TwofaConfirm::Reset { with_email: true },
            tr(keys::CLOUD_PASSWORD_RESET_OK),
            tr(keys::CANCEL),
            loading,
        )
    }

    /// A button's request: say so when the driver refused it, clear the
    /// line when it went.
    fn twofa_sent(&mut self, sent: bool) {
        self.twofa
            .set_notice((!sent).then(|| tr(keys::Q_OPS_REQUEST_NOT_SENT).to_string()));
    }

    /// A link button that opens its own inline confirmation; the
    /// confirmation runs the matching request.
    #[allow(clippy::too_many_arguments)]
    fn twofa_confirm_or(
        &self,
        cx: &mut Context<Self>,
        trigger_label: &'static str,
        question: &'static str,
        confirm: TwofaConfirm,
        yes: &'static str,
        no: &'static str,
        loading: bool,
    ) -> Div {
        if self.twofa.confirm() != Some(confirm) {
            return div().child(
                side_action(
                    SharedString::from(format!("twofa-confirm-open-{trigger_label}")),
                    trigger_label,
                    cx,
                )
                .w_full()
                .disabled(loading)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.twofa.set_confirm(Some(confirm));
                    cx.notify();
                })),
            );
        }
        card(cx)
            .p_4()
            .gap_3()
            .child(div().text_size(ROW_TITLE_SIZE).child(question))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("twofa-confirm-no")
                            .label(no)
                            .secondary()
                            .flex_1()
                            .h(px(44.))
                            .rounded_full()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.twofa.set_confirm(None);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("twofa-confirm-yes")
                            .label(yes)
                            .primary()
                            .flex_1()
                            .h(px(44.))
                            .rounded_full()
                            .disabled(loading)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                // A refused send keeps the box open and says so.
                                let sent = this.live.as_mut().is_none_or(|live| {
                                    match confirm {
                                        TwofaConfirm::Reset { .. } => {
                                            live.driver.reset_twofa_password()
                                        }
                                        TwofaConfirm::CancelReset => {
                                            live.driver.cancel_twofa_password_reset()
                                        }
                                        // `cancelRecoveryEmailAddressVerification`.
                                        TwofaConfirm::AbortRecoveryEmail => {
                                            live.driver.cancel_recovery_email_setup()
                                        }
                                    }
                                    .is_ok()
                                });
                                if sent {
                                    this.twofa.set_confirm(None);
                                }
                                this.twofa_sent(sent);
                                cx.notify();
                            })),
                    ),
            )
    }

    /// Save the recovered password (or turn it off when empty).
    pub(super) fn submit_twofa_recovery(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut code = self.twofa.code.read(cx).value().trim().to_string();
        let mut new = self.twofa.new_password.read(cx).value().to_string();
        let hint = self.twofa.hint.read(cx).value().to_string();
        if code.is_empty() {
            self.twofa
                .set_notice(Some(tr(keys::Q_PREFS_ENTER_THE_CODE_FROM_THE).into()));
            code.zeroize();
            new.zeroize();
            cx.notify();
            return;
        }
        // The fields keep what was typed until the step is done
        // (`sync_twofa_forms`): a rejected code or password is corrected,
        // not retyped, and a request the driver refused says so.
        let sent = match self.live.as_mut() {
            Some(live) => live
                .driver
                .recover_twofa_password(&code, &new, &hint)
                .is_ok(),
            None => true,
        };
        code.zeroize();
        new.zeroize();
        self.twofa
            .set_notice((!sent).then(|| tr(keys::Q_OPS_REQUEST_NOT_SENT).to_string()));
        let _ = window;
        cx.notify();
    }

    /// Per frame: a two-step form whose step is over is emptied. A finished
    /// step reports on the status screen; a login email whose code was sent
    /// moves on to the code field.
    pub(super) fn sync_twofa_forms(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(flow) = self.session().map(|s| &s.auth_state.twofa_flow) else {
            return;
        };
        let finished = flow.notice().is_some();
        let code_sent = flow.login_email().is_some();
        let twofa = &self.twofa;
        let lines = [
            (finished, twofa.code.clone()),
            (finished, twofa.new_password.clone()),
            (finished, twofa.current_password.clone()),
        ];
        let areas = [
            (finished, twofa.hint.clone()),
            (finished || code_sent, twofa.email.clone()),
        ];
        for (stale, input) in lines {
            if stale && !input.read(cx).value().is_empty() {
                input.update(cx, |input, cx| input.set_value("", window, cx));
            }
        }
        for (stale, input) in areas {
            if stale && !input.read(cx).value().is_empty() {
                input.update(cx, |input, cx| input.set_value("", window, cx));
            }
        }
    }

    /// Login email: new address, then the code sent to it.
    pub(super) fn twofa_login_email_body(
        &self,
        cx: &mut Context<Self>,
        body: Div,
    ) -> (Div, Option<Button>) {
        let session = self.session();
        let code_sent_to = session
            .as_ref()
            .and_then(|s| s.auth_state.twofa_flow.login_email().map(str::to_string));
        let loading = session
            .as_ref()
            .is_some_and(|s| s.auth_state.password_state_loading());
        if let Some(pattern) = code_sent_to {
            let body = body
                .child(self.twofa_code_field(
                    tr_with(
                        keys::SETTINGS_CLOUD_LOGIN_EMAIL_CODE_ABOUT,
                        &[("email", &pattern)],
                    ),
                    tr(keys::Q_PREFS_LOGIN_EMAIL_CONFIRMATION_CODE),
                ))
                .child(
                    side_action(
                        "twofa-login-email-resend",
                        tr(keys::CLOUD_PASSWORD_RESEND),
                        cx,
                    )
                    .w_full()
                    .disabled(loading)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let sent = this
                            .live
                            .as_mut()
                            .is_none_or(|live| live.driver.resend_login_email_code().is_ok());
                        this.twofa_sent(sent);
                        cx.notify();
                    })),
                );
            let confirm = Button::new("twofa-login-email-confirm")
                .label(tr(keys::SETTINGS_CLOUD_LOGIN_EMAIL_CONFIRM))
                .primary()
                .disabled(loading)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.submit_login_email_code(window, cx);
                }));
            return (body, Some(confirm));
        }
        let body = body
            .child(field_block(
                tr(keys::SETTINGS_CLOUD_LOGIN_EMAIL_TITLE),
                Textarea::new(&self.twofa.email)
                    .aria_label(tr(keys::Q_PREFS_LOGIN_EMAIL_ADDRESS))
                    .h(px(40.)),
                cx,
            ))
            .child(card_note(tr(keys::SETTINGS_CLOUD_LOGIN_EMAIL_ABOUT), cx));
        let submit = Button::new("twofa-login-email-submit")
            .label(tr(keys::SETTINGS_CLOUD_LOGIN_EMAIL_CONFIRM))
            .primary()
            .disabled(loading)
            .on_click(cx.listener(|this, _, window, cx| {
                this.submit_login_email(window, cx);
            }));
        (body, Some(submit))
    }

    fn submit_login_email(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let email = self.twofa.email.read(cx).value().trim().to_string();
        if email.is_empty() {
            self.twofa
                .set_notice(Some(tr(keys::Q_PREFS_ENTER_THE_NEW_LOGIN_EMAIL).into()));
            cx.notify();
            return;
        }
        let sent = match self.live.as_mut() {
            Some(live) => live.driver.set_login_email(&email).is_ok(),
            None => true,
        };
        self.twofa
            .set_notice((!sent).then(|| tr(keys::Q_OPS_REQUEST_NOT_SENT).to_string()));
        let _ = window;
        cx.notify();
    }

    fn submit_login_email_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut code = self.twofa.code.read(cx).value().trim().to_string();
        if code.is_empty() {
            self.twofa
                .set_notice(Some(tr(keys::Q_PREFS_ENTER_THE_CODE_FROM_THE).into()));
            cx.notify();
            return;
        }
        let sent = match self.live.as_mut() {
            Some(live) => live.driver.check_login_email_code(&code).is_ok(),
            None => true,
        };
        code.zeroize();
        self.twofa
            .set_notice((!sent).then(|| tr(keys::Q_OPS_REQUEST_NOT_SENT).to_string()));
        let _ = window;
        cx.notify();
    }

    /// A recovery / reset / login-email step that finished reports on the
    /// status screen. Run where the answer is drained, never while the
    /// dialog draws. Returns whether the view moved.
    pub(super) fn drain_twofa_step(&mut self) -> bool {
        let finished = self
            .session()
            .is_some_and(|s| s.auth_state.twofa_flow.notice().is_some());
        if !finished
            || !matches!(
                self.twofa.view(),
                TwofaView::Recover | TwofaView::LoginEmail
            )
        {
            return false;
        }
        self.twofa_step_done();
        true
    }
}
