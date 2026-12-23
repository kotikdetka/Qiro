//! Sign-in flow: one centered card per authorization step, shown in place
//! of the chat layout until the account is ready.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::signin_motion::{self, appearing};
use gpui_kit::component::alert::Alert;
use gpui_kit::component::button::*;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::auth::{AuthAction, AuthView};
use qiro::lang::{keys, tr};
use qiro::state::ConnectionIndicator;
use qiro::telegram::envelope::AuthorizationState;

const CARD_WIDTH: f32 = 380.;
/// Every step is laid out in the height of the tallest, the QR's, so the
/// logo stays where it is from one step to the next.
const CARD_HEIGHT: f32 = 690.;
/// Half the phone step's height: the window's middle is that step's, as
/// far as the QR's still fits under the same logo.
const PHONE_HALF: f32 = 215.;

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
        let state = self.current_auth();
        let disk_full = self.disk_full_view();
        let signin_open = disk_full.is_none();
        let auth = &disk_full.unwrap_or_else(|| self.signin_view(auth, &state));
        // "Wrong number?" swaps the code form for the phone form.
        let editing_phone = signin_open && self.signin_phone_visible(&state) && !show_phone;
        let show_phone = show_phone || editing_phone;
        let show_code = show_code && !editing_phone;
        // "Log in by phone number" put the phone form over the QR.
        let show_qr = show_qr && !self.auth_ui.signin.by_phone;
        let busy = self.auth_submit_busy();
        let can_qr = signin_open
            && qiro::auth::can_request_qr_login(&self.current_auth())
            && (self.live.is_some() || self.auth_demo.demo_inputs);
        let live_or_demo = self.live.is_some() || self.auth_demo.demo_inputs;
        let show_retry = matches!(auth.action, AuthAction::StartupFailed)
            || (matches!(auth.action, AuthAction::Closed)
                && (self.live.is_some() || self.auth_demo.demo_inputs));
        let look = self.signin_look(cx);
        let rise = self.signin_page_rise(cx);
        let mut card = div()
            .id("onboarding-card")
            .w(px(CARD_WIDTH))
            .max_w_full()
            .h(px(CARD_HEIGHT))
            .mt(px(-PHONE_HALF))
            .flex()
            .flex_col()
            .items_center()
            .gap_4()
            .child(signin_motion::logo(look))
            .child(
                appearing(div(), look.title, rise)
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("auth-title")
                            .role(Role::Heading)
                            .aria_label(auth.title)
                            .text_2xl()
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
            .w_full()
            .flex()
            .flex_col()
            .gap_3();
        if matches!(auth.action, AuthAction::Register) && self.live.is_some() {
            form = form.child(self.registration_form(cx));
        }
        if matches!(auth.action, AuthAction::EnterEmail) && self.live.is_some() {
            form = form
                .child(
                    Textarea::new(&self.auth_ui.email_input)
                        .aria_label(tr(keys::Q_MISC_EMAIL_ADDRESS))
                        .h(px(40.)),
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
            let link = match self.current_auth() {
                AuthorizationState::WaitOtherDeviceConfirmation { link } => link,
                _ => String::new(),
            };
            let qr: AnyElement = match self.qr_login_image(&link) {
                Some(image) => div()
                    .p_3()
                    .rounded(px(22.))
                    .bg(gpui_kit::white())
                    .child(
                        img(ImageSource::from(image))
                            .size(px(208.))
                            .aspect_square()
                            .object_fit(ObjectFit::Contain),
                    )
                    .into_any_element(),
                None => div()
                    .size(px(232.))
                    .rounded(px(22.))
                    .bg(cx.theme().secondary)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(keys::Q_MISC_PREPARING_QR_CODE))
                    .into_any_element(),
            };
            // tdesktop's intro: the QR, then three numbered steps.
            let step = |n: usize, text: &'static str, cx: &App| {
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .child(
                        div()
                            .flex_none()
                            .size(px(22.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(cx.theme().primary)
                            .text_color(cx.theme().primary_foreground)
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(n.to_string()),
                    )
                    .child(div().flex_1().min_w_0().text_sm().child(text))
            };
            form = form.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_4()
                    .child(qr)
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .p_4()
                            .rounded(px(22.))
                            .bg(cx.theme().tokens.group_box)
                            .child(step(1, tr(keys::Q_MISC_QR_STEP_OPEN), cx))
                            .child(step(
                                2,
                                tr(keys::Q_MISC_TELEGRAM_SETTINGS_DEVICES_LINK_DESKTOP),
                                cx,
                            ))
                            .child(step(3, tr(keys::Q_MISC_QR_STEP_SCAN), cx)),
                    )
                    .child(
                        Button::new("qr-by-phone")
                            .label(tr(keys::Q_MISC_QR_BY_PHONE))
                            .ghost()
                            .w_full()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.auth_ui.signin.by_phone = true;
                                cx.notify();
                            })),
                    ),
            );
            // tdesktop puts "Log in using passkey" under the QR steps
            // (`intro_qr.cpp` `setupPasskeyLink`).
            if let Some(link) = self.passkey_login_link(cx) {
                form = form.child(link);
            }
        }
        // Back to the QR from the phone form it covered.
        if self.auth_ui.signin.by_phone
            && matches!(
                state,
                AuthorizationState::WaitOtherDeviceConfirmation { .. }
            )
        {
            form = form.child(
                Button::new("qr-login")
                    .label(tr(keys::Q_MISC_SIGN_IN_WITH_QR_CODE))
                    .ghost()
                    .w_full()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.auth_ui.signin.by_phone = false;
                        cx.notify();
                    })),
            );
        }
        if can_qr && !show_qr {
            form = form.child(
                Button::new("qr-login")
                    .label(tr(keys::Q_MISC_SIGN_IN_WITH_QR_CODE))
                    .ghost()
                    .w_full()
                    .disabled(busy)
                    .on_click(cx.listener(|this, _, _, cx| this.request_qr_login(cx))),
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
                Button::new("premium-support")
                    .label(tr(keys::Q_MISC_EMAIL_TELEGRAM_SUPPORT))
                    .ghost()
                    .w_full()
                    .on_click(cx.listener(move |this, _, _, cx| this.open_link(&mailto, cx))),
            );
        }
        if show_retry {
            form = form.child(
                Button::new("retry-connection")
                    .label(tr(keys::Q_MISC_RETRY))
                    .primary()
                    .w_full()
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
        card = card.child(
            appearing(div(), look.notice, rise)
                .id("auth-unofficial-notice")
                .role(Role::Label)
                .aria_label(qiro::about::intro_notice())
                .text_xs()
                .text_center()
                .text_color(cx.theme().muted_foreground)
                .child(qiro::about::intro_notice()),
        );
        // Gives way before the card does, down to the margin the card
        // takes back.
        let mut above = div().h(relative(0.5)).min_h(px(PHONE_HALF));
        above.style().flex_shrink = Some(1000.);
        div()
            .id("onboarding")
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .overflow_y_scroll()
            .p_6()
            .bg(cx.theme().background)
            .child(above)
            .child(card)
            .children(self.added_account_back(cx))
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

/// Full-width primary step action; disabled while a sign-in request is in
/// flight so it can't be submitted twice.
fn primary_action(id: &'static str, label: &'static str, busy: bool) -> Button {
    Button::new(id)
        .label(label)
        .primary()
        .w_full()
        .loading(busy)
        .disabled(busy)
}
