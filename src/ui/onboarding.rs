//! Sign-in flow: one centered card per authorization step, shown in place
//! of the chat layout until the account is ready.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::signin_motion::{LOGO, START_LOGO, appearing};
use super::signin_qr::QR_LOGO;
use super::signin_restart::OverQr;
use super::signin_welcome::{FORM_WIDTH, link_action, primary_action};
use gpui_kit::component::alert::Alert;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::auth::{AuthAction, AuthView};
use qiro::lang::{keys, tr};
use qiro::state::ConnectionIndicator;
use qiro::telegram::envelope::AuthorizationState;

const CARD_WIDTH: f32 = 380.;
/// The least a step's height is, so a line that comes or goes (an error, a
/// countdown) does not move the logo and the fields.
const STEP_HEIGHT: f32 = 440.;
/// The least room over the page: the connection strip's.
const ABOVE: f32 = 40.;

impl QiroApp {
    pub(super) fn onboarding(
        &mut self,
        auth: &AuthView,
        show_phone: bool,
        show_code: bool,
        show_password: bool,
        show_qr: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = self.signin_shown_auth();
        let disk_full = self.disk_full_view();
        let signin_open = disk_full.is_none();
        let auth = &disk_full.unwrap_or_else(|| self.signin_view(auth, &state));
        let welcome = signin_open && self.welcome_visible(&state);
        // "Wrong number?" swaps the code form for the phone form.
        let editing_phone = signin_open && self.signin_phone_visible(&state) && !show_phone;
        let show_phone = (show_phone || editing_phone) && !welcome;
        let show_code = show_code && !editing_phone;
        // "Log in by phone number" put the phone form over the QR.
        let show_qr = show_qr && !self.auth_ui.signin.over_qr.shows_phone() && !welcome;
        let busy = self.auth_submit_busy();
        let can_qr = signin_open
            && !welcome
            && qiro::auth::can_request_qr_login(&state)
            && (self.live.is_some() || self.auth_demo.demo_inputs || self.phone_restarting());
        let live_or_demo = self.live.is_some() || self.auth_demo.demo_inputs;
        let show_retry = matches!(auth.action, AuthAction::StartupFailed)
            || (matches!(auth.action, AuthAction::Closed)
                && (self.live.is_some() || self.auth_demo.demo_inputs));
        // On the QR's white the Q needs its tile from the start.
        let look = self.signin_look(cx.theme().is_dark() && !show_qr, cx);
        let rise = self.signin_page_rise(cx);
        let logo_side = match (show_qr, welcome) {
            (true, _) => QR_LOGO,
            (_, true) => START_LOGO,
            _ => LOGO,
        };
        let mut head = self.signin_logo(look, logo_side, cx);
        if show_qr {
            let link = match &state {
                AuthorizationState::WaitOtherDeviceConfirmation { link } => link.as_str(),
                _ => "",
            };
            head = div()
                .relative()
                .top(rise)
                .child(self.signin_qr(link, head, cx))
                .into_any_element();
        }
        let mut card = div()
            .id("onboarding-card")
            .w(px(CARD_WIDTH))
            .max_w_full()
            .when(!welcome, |this| this.min_h(px(STEP_HEIGHT)))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .gap_5()
            .child(head)
            .child(
                appearing(div(), look.title, rise)
                    .max_w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("auth-title")
                            .role(Role::Heading)
                            .aria_label(auth.title)
                            .text_size(px(if show_qr { 20. } else { 22. }))
                            .text_center()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(auth.title),
                    )
                    .when(!auth.body.is_empty(), |this| {
                        this.child(
                            div()
                                .id("auth-explanation")
                                .role(Role::Label)
                                .aria_label(auth.body.clone())
                                .text_sm()
                                .text_center()
                                .text_color(cx.theme().muted_foreground)
                                .child(auth.body.clone()),
                        )
                    })
                    .children(self.disk_full_reveal(cx)),
            );
        let mut form = appearing(div(), look.form, rise)
            .w(px(FORM_WIDTH))
            .max_w_full()
            .flex()
            .flex_col()
            .gap_3();
        if welcome {
            form = form.child(self.welcome_form(cx));
        }
        if matches!(auth.action, AuthAction::Register) && self.live.is_some() {
            form = form.child(self.registration_form(cx));
        }
        if matches!(auth.action, AuthAction::EnterEmail) && self.live.is_some() {
            form = form
                .child(
                    Textarea::new(&self.auth_ui.email_input)
                        .aria_label(tr(keys::Q_MISC_EMAIL_ADDRESS))
                        .large(),
                )
                .child(
                    primary_action("submit-login-email", tr(keys::CONTINUE), busy)
                        .on_click(cx.listener(|this, _, window, cx| this.submit_email(window, cx))),
                );
        }
        let (error_elements, locked) = self.signin_error_elements(cx);
        if show_phone {
            for element in self.signin_phone_section(busy, locked, cx) {
                form = form.child(element);
            }
        }
        if show_code {
            for element in self.signin_code_section(busy, locked, cx) {
                form = form.child(element);
            }
        }
        if show_phone || show_code {
            for element in error_elements {
                form = form.child(element);
            }
        }
        if show_password {
            // Slice A10: password / recovery-code entry (`auth_recovery.rs`).
            form = form.child(self.auth_password_section(cx));
        }
        if show_qr {
            // tdesktop's intro: the QR, then three numbered steps.
            let step = |n: &'static str, text: &'static str| {
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .child(
                        div()
                            .flex_none()
                            .w(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(n),
                    )
                    .child(div().flex_1().min_w_0().child(text))
            };
            form = form
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .text_sm()
                        .child(step("1.", tr(keys::Q_MISC_QR_STEP_OPEN)))
                        .child(step(
                            "2.",
                            tr(keys::Q_MISC_TELEGRAM_SETTINGS_DEVICES_LINK_DESKTOP),
                        ))
                        .child(step("3.", tr(keys::Q_MISC_QR_STEP_SCAN))),
                )
                .child(
                    link_action("qr-by-phone", tr(keys::Q_MISC_QR_BY_PHONE)).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.auth_ui.signin.over_qr = OverQr::PhoneForm;
                            cx.notify();
                        },
                    )),
                );
            // tdesktop puts "Log in using passkey" under the QR steps
            // (`intro_qr.cpp` `setupPasskeyLink`).
            if let Some(link) = self.passkey_login_link(cx) {
                form = form.child(link);
            }
        }
        // Back to the QR from the phone form it covered.
        if self.auth_ui.signin.over_qr.shows_phone()
            && matches!(
                state,
                AuthorizationState::WaitOtherDeviceConfirmation { .. }
            )
        {
            form = form.child(
                link_action("qr-login", tr(keys::Q_MISC_SIGN_IN_WITH_QR_CODE)).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.auth_ui.signin.over_qr = OverQr::Nothing;
                        cx.notify();
                    }),
                ),
            );
        }
        if can_qr && !show_qr {
            form = form.child(
                link_action("qr-login", tr(keys::Q_MISC_SIGN_IN_WITH_QR_CODE))
                    .disabled(busy)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.request_qr_login(cx);
                    })),
            );
        }
        if matches!(auth.action, AuthAction::PremiumRequired)
            && let AuthorizationState::WaitPremiumPurchase {
                support_email_address,
                support_email_subject,
                ..
            } = &state
            && let Some(mailto) =
                qiro::signin::premium_support_mailto(support_email_address, support_email_subject)
        {
            form = form.child(
                link_action("premium-support", tr(keys::Q_MISC_EMAIL_TELEGRAM_SUPPORT))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_link(&mailto, cx))),
            );
        }
        if show_retry {
            form = form.child(
                primary_action("retry-connection", tr(keys::BOT_DOWNLOAD_RETRY), false)
                    .on_click(cx.listener(|this, _, _, cx| this.restart_live_connection(cx))),
            );
        }
        if let AuthAction::UnsupportedHalt { reason } = &auth.action {
            form = form.child(
                div()
                    .text_sm()
                    .text_center()
                    .text_color(cx.theme().danger)
                    .child(reason.to_string()),
            );
        }
        let has_form = live_or_demo
            || welcome
            || show_phone
            || show_code
            || show_password
            || show_qr
            || show_retry
            || matches!(
                auth.action,
                AuthAction::UnsupportedHalt { .. } | AuthAction::PremiumRequired
            );
        if has_form {
            card = card.child(form);
        }
        // Telegram API terms 2.2: say in the intro that this is a third-party
        // app built on the Telegram API.
        let notice = appearing(div(), look.notice, rise)
            .id("auth-unofficial-notice")
            .role(Role::Label)
            .aria_label(qiro::about::intro_notice())
            .flex_none()
            .max_w(px(CARD_WIDTH))
            .pb_5()
            .text_xs()
            .text_center()
            .text_color(cx.theme().muted_foreground)
            .child(qiro::about::intro_notice());
        div()
            .id("onboarding")
            .size_full()
            .track_focus(&self.auth_ui.signin.page_focus)
            .on_key_down(cx.listener(|this, event, _, cx| this.signin_key(event, cx)))
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .overflow_y_scroll()
            .px_6()
            .bg(cx.theme().background)
            .child(div().flex_1().min_h(px(ABOVE)))
            .child(card)
            .child(div().flex_1().min_h_5())
            .child(notice)
            .children(self.signin_back_button(cx))
            // The intro says "Test Mode" in its corner while the account on
            // screen belongs to the test environment.
            .when(self.preferences.advanced.test_environment(), |this| {
                this.child(
                    div()
                        .id("auth-test-mode-label")
                        .debug_selector(|| "auth-test-mode-label".into())
                        .role(Role::Label)
                        .aria_label(tr(keys::Q_MISC_TEST_MODE))
                        .absolute()
                        .top(px(12.))
                        .right(px(16.))
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(tr(keys::Q_MISC_TEST_MODE)),
                )
            })
            .into_any_element()
    }
}

impl QiroApp {
    /// What the connection is doing, over the top of the sign-in screen:
    /// it comes and goes without moving the page. Offline is the kit's
    /// warning banner, the rest a spinner and the state's label.
    pub(super) fn connection_strip(
        &self,
        connection: Option<ConnectionIndicator>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let over = div().absolute().top_0().left_0().right_0();
        Some(match connection? {
            ConnectionIndicator::Offline => over
                .child(
                    Alert::warning("connection-indicator", tr(keys::Q_MISC_WAITING_FOR_NETWORK))
                        .banner(),
                )
                .into_any_element(),
            ConnectionIndicator::Transitioning(label) => over
                .flex()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .py(px(4.))
                // tdesktop's connecting widget spins
                // (`Window::ConnectionState`).
                .child(
                    gpui_kit::component::spinner::Spinner::new()
                        .xsmall()
                        .color(cx.theme().muted_foreground),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(label),
                )
                .child(self.proxy_strip_link(cx))
                .into_any_element(),
        })
    }
}
