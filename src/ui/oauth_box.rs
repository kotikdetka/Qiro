//! "Log in to {domain}": signing in on a website or in an app through
//! Telegram (tdesktop `boxes/url_auth_box.cpp`,
//! `url_auth_box_content.cpp`). One box; its page follows
//! `bots.oauth` (`src/state/domains/bots/oauth.rs`). Nothing is given to
//! the site before the user's click.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::group_panels::format_phone;
use super::screenshot_demo::{DemoSpec, register_demos};
use super::shell::{DialogKind, QiroShell, one_shot_dialog_content};
use super::text_muted;
use crate::ui::status_note::StatusNote;
use gpui_base::Disableable;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::ids::RequestId;
use qiro::lang::format::split_bold;
use qiro::lang::{keys, tr, tr_with};
use qiro::state::{OauthAsk, OauthOutcome, OauthStage};
use qiro::telegram::envelope::{OauthLinkInfo, SecretCode};
use std::time::Duration;

/// `boxWideWidth` of the box and `boxWidth` of its questions.
const WIDTH: f32 = 364.;
const ASK_WIDTH: f32 = 320.;
const PAD: f32 = 24.;
const FADE: Duration = Duration::from_millis(200);

/// Text with its `**bold**` parts.
fn marked(text: &str) -> StyledText {
    let (text, bold) = split_bold(text);
    let look = HighlightStyle {
        font_weight: Some(FontWeight::SEMIBOLD),
        ..Default::default()
    };
    StyledText::new(text).with_highlights(
        bold.into_iter()
            .map(|range| (range, look))
            .collect::<Vec<_>>(),
    )
}

/// `defaultLightButton`: accent on its own light tint, the box's width.
fn light_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    height: f32,
    cx: &App,
) -> Button {
    let accent = cx.theme().primary;
    Button::new(id)
        .custom(
            ButtonCustomVariant::new(cx)
                .color(accent.opacity(0.12))
                .foreground(accent)
                .hover(accent.opacity(0.18))
                .active(accent.opacity(0.24)),
        )
        .label(label)
        .w_full()
        .h(px(height))
        .rounded_full()
        .font_semibold()
        .text_size(px(14.))
}

fn red_button(id: &'static str, label: &'static str) -> Button {
    crate::ui::confirm_boxes::box_button(id, label, true)
}

fn title(text: impl IntoElement) -> Div {
    div()
        .w_full()
        .text_center()
        .text_size(px(16.))
        .line_height(px(22.))
        .font_semibold()
        .child(text)
}

/// The site's name, or the app's.
fn asker(info: &OauthLinkInfo) -> SharedString {
    if !info.from_app {
        info.domain.clone().into()
    } else if info.verified_app_name.is_empty() {
        tr(keys::URL_AUTH_UNVERIFIED_APP).into()
    } else {
        info.verified_app_name.clone().into()
    }
}

/// "Log in to {domain}", the site in the link colour.
fn login_title(info: &OauthLinkInfo, cx: &App) -> StyledText {
    let name = asker(info);
    let text = tr_with(keys::URL_AUTH_LOGIN_TITLE, &[("domain", &name)]);
    let look = HighlightStyle {
        color: (!info.from_app).then(|| cx.theme().link),
        ..Default::default()
    };
    let range = text.find(name.as_ref()).map(|at| at..at + name.len());
    StyledText::new(text).with_highlights(range.map(|range| (range, look)))
}

/// An icon, its label, and on the right a value over a quieter one.
fn info_row(icon: &'static str, label: &'static str, value: &str, about: &str) -> Option<Div> {
    if value.is_empty() && about.is_empty() {
        return None;
    }
    Some(
        h_flex()
            .w_full()
            .items_start()
            .text_size(px(14.))
            .line_height(px(20.))
            .child(
                div().w(px(37.)).flex_none().child(
                    Icon::empty()
                        .path(icon)
                        .size(px(20.))
                        .text_color(text_muted()),
                ),
            )
            .child(div().flex_none().child(label))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .pl(px(12.))
                    .text_right()
                    .when(!value.is_empty(), |rows| {
                        rows.child(div().w_full().child(value.to_string()))
                    })
                    .when(!about.is_empty(), |rows| {
                        rows.child(
                            div()
                                .w_full()
                                .text_size(px(13.))
                                .text_color(text_muted())
                                .child(about.to_string()),
                        )
                    }),
            ),
    )
}

fn about(text: impl IntoElement) -> Div {
    div()
        .w_full()
        .text_size(px(12.))
        .line_height(px(17.))
        .text_color(text_muted())
        .child(text)
}

impl QiroApp {
    /// A `tg://oauth` link: who asks is looked up, then the box opens.
    pub(super) fn open_oauth_link(&mut self, url: SecretCode, cx: &mut Context<Self>) {
        self.open_box(DialogKind::OauthLogin);
        self.ask_oauth(url, false);
        cx.notify();
    }

    fn ask_oauth(&mut self, url: SecretCode, quiet: bool) {
        let sent = self.live.as_mut().is_some_and(|live| {
            // A newer link takes the box from an unanswered one.
            live.driver.dismiss_oauth();
            live.driver.request_oauth_info(url, quiet).is_ok()
        });
        if !sent && !quiet {
            self.set_note(StatusNote::error(tr(keys::Q_CHAT_COULD_NOT_OPEN_LINK)));
        }
    }

    /// The poll loop's part: a sign-in TDLib offers, and how one ended.
    pub(super) fn poll_oauth(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        let bots = &mut live.driver.session.bots;
        if let Some(outcome) = bots.oauth.take_outcome() {
            self.oauth_finished(outcome, cx);
            return true;
        }
        if bots.oauth != OauthStage::Idle {
            return false;
        }
        let Some(url) = bots.oauth_offer.take() else {
            return false;
        };
        self.as_asked_by(None, |this| {
            this.open_box(DialogKind::OauthLogin);
            this.ask_oauth(url, true);
        });
        true
    }

    fn oauth_finished(&mut self, outcome: OauthOutcome, cx: &mut Context<Self>) {
        let note = match outcome {
            OauthOutcome::LoggedIn {
                domain,
                url,
                without_phone,
            } => {
                if !url.0.is_empty() {
                    self.open_web_link(&url.0, tr(keys::Q_CHAT_COULD_NOT_OPEN_LINK), cx);
                }
                let text = if without_phone {
                    keys::URL_AUTH_PHONE_TOAST_GOOD_NO_PHONE
                } else {
                    keys::URL_AUTH_PHONE_TOAST_GOOD
                };
                StatusNote::info(tr_with(text, &[("domain", &domain)]))
            }
            OauthOutcome::Failed { domain } => StatusNote::error(tr_with(
                keys::URL_AUTH_PHONE_TOAST_BAD,
                &[("domain", &domain)],
            )),
            OauthOutcome::Expired => StatusNote::error(tr(keys::URL_AUTH_PHONE_TOAST_BAD_EXPIRED)),
        };
        self.set_note(note);
        cx.notify();
    }

    /// Closing the box says no; a sign-in already sent keeps it.
    pub(super) fn close_oauth_box(&mut self, cx: &mut Context<Self>) {
        match self.live.as_mut() {
            Some(live) => live.driver.dismiss_oauth(),
            None => {
                if let Some(session) = self.demo_session.as_mut() {
                    session.bots.oauth.dismiss();
                }
            }
        }
        cx.notify();
    }

    fn oauth_stage_mut(&mut self) -> Option<&mut OauthStage> {
        self.session_mut().map(|session| &mut session.bots.oauth)
    }

    fn accept_oauth(&mut self, allow_phone: bool, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut()
            && live.driver.accept_oauth(allow_phone).is_err()
        {
            self.set_note(StatusNote::error(tr(keys::Q_CHAT_COULD_NOT_OPEN_LINK)));
        }
        cx.notify();
    }

    fn oauth_log_in(&mut self, cx: &mut Context<Self>) {
        if self.oauth_stage_mut().is_some_and(OauthStage::next_page) {
            self.accept_oauth(false, cx);
        }
        cx.notify();
    }

    fn oauth_code(&mut self, code: String, cx: &mut Context<Self>) {
        let Some(stage) = self.oauth_stage_mut() else {
            return;
        };
        if matches!(stage, OauthStage::CodeFirst { .. }) {
            if let Some(live) = self.live.as_mut()
                && live.driver.check_oauth_code(code).is_err()
            {
                self.set_note(StatusNote::error(tr(keys::Q_CHAT_COULD_NOT_OPEN_LINK)));
            }
        } else if stage.picked(code) {
            self.accept_oauth(false, cx);
        }
        cx.notify();
    }

    fn oauth_confirm_page(&self, ask: &OauthAsk, busy: bool, cx: &mut Context<Self>) -> Div {
        let info = &ask.info;
        let bot = self
            .session()
            .and_then(|session| session.user(info.bot_user_id))
            .map(|user| user.display_name())
            .unwrap_or_else(|| asker(info).to_string());
        let receives = if info.from_app {
            keys::URL_AUTH_APP_ACCESS
        } else {
            keys::URL_AUTH_SITE_ACCESS
        };
        let device = info_row(
            "icons/monitor-smartphone.svg",
            tr(keys::URL_AUTH_DEVICE_LABEL),
            &info.platform,
            &info.browser,
        );
        let ip = info_row(
            "icons/globe.svg",
            tr(keys::URL_AUTH_IP_LABEL),
            &info.ip_address,
            &info.location,
        );
        let from_device = device.is_some() || ip.is_some();
        v_flex()
            .pt(px(24.))
            .when(info.request_write_access, |page| {
                page.child(
                    h_flex()
                        .justify_center()
                        .pb(px(16.))
                        .child(self.user_avatar(info.bot_user_id, &bot, 80.)),
                )
            })
            .child(title(login_title(info, cx)).pb(px(8.)))
            .child(about(marked(tr(receives))).text_center().pb(px(16.)))
            .children(device.map(|row| row.pb(px(16.))))
            .children(ip.map(|row| row.pb(px(16.))))
            .when(from_device, |page| {
                page.child(about(tr(keys::URL_AUTH_LOGIN_ATTEMPT)).pb(px(8.)))
            })
            .when(info.request_write_access, |page| {
                page.child(
                    h_flex()
                        .justify_between()
                        .py(px(8.))
                        .text_size(px(14.))
                        .child(tr(keys::URL_AUTH_ALLOW_MESSAGES_LABEL))
                        .child(
                            Switch::new("oauth-allow-messages")
                                .checked(ask.allow_write)
                                .disabled(busy)
                                .accessibility_label(tr(keys::URL_AUTH_ALLOW_MESSAGES_LABEL))
                                .on_click(cx.listener(|this, &on, _, cx| {
                                    if let Some(stage) = this.oauth_stage_mut() {
                                        stage.set_allow_write(on);
                                    }
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    about(tr_with(
                        keys::URL_AUTH_ALLOW_MESSAGES_ABOUT,
                        &[("bot", &bot)],
                    ))
                    .pb(px(8.)),
                )
            })
            .child(
                div().py(px(8.)).child(
                    Button::new("oauth-log-in")
                        .label(tr(keys::URL_AUTH_LOGIN_BUTTON))
                        .primary()
                        .w_full()
                        .h(px(44.))
                        .rounded_full()
                        .font_semibold()
                        .loading(busy)
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, _, cx| this.oauth_log_in(cx))),
                ),
            )
            .child(crate::ui::shell::box_buttons(
                h_flex().child(
                    red_button("oauth-decline", tr(keys::COMMUNITY_REQUEST_DECLINE))
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.close_oauth_box(cx);
                            this.close_kit_dialog_if_done(DialogKind::OauthLogin, window, cx);
                        })),
                ),
            ))
    }

    fn oauth_code_page(&self, ask: &OauthAsk, busy: bool, cx: &mut Context<Self>) -> Div {
        let codes = ask.info.match_codes.iter().enumerate().map(|(ix, code)| {
            let picked = code.clone();
            div().flex_1().child(
                light_button(("oauth-code", ix), code.clone(), 58., cx)
                    .text_size(px(20.))
                    .disabled(busy)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.oauth_code(picked.clone(), cx)),
                    ),
            )
        });
        v_flex()
            .pt(px(24.))
            .child(title(tr(keys::URL_AUTH_MATCH_CODE_TITLE)).pb(px(16.)))
            .child(h_flex().w_full().gap(px(12.)).children(codes))
            .child(
                about(login_title(&ask.info, cx))
                    .text_center()
                    .pt(px(16.))
                    .pb(px(8.)),
            )
            .child(crate::ui::shell::box_buttons(
                h_flex().child(
                    red_button("oauth-code-cancel", tr(keys::CANCEL))
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, window, cx| {
                            let after_log_in = this
                                .oauth_stage_mut()
                                .filter(|stage| matches!(stage, OauthStage::PickCode { .. }));
                            if let Some(stage) = after_log_in {
                                stage.back();
                                cx.notify();
                            } else {
                                this.close_oauth_box(cx);
                                this.close_kit_dialog_if_done(DialogKind::OauthLogin, window, cx);
                            }
                        })),
                ),
            ))
    }

    fn oauth_phone_page(&self, ask: &OauthAsk, cx: &mut Context<Self>) -> Div {
        let phone = self
            .session()
            .and_then(|session| session.user(session.my_user_id?))
            .map(|user| format_phone(&user.phone_number))
            .unwrap_or_default();
        let text = tr_with(
            keys::URL_AUTH_PHONE_SURE_TEXT,
            &[("domain", &asker(&ask.info)), ("phone", &phone)],
        );
        v_flex()
            .pt(px(22.))
            .gap(px(14.))
            .text_size(px(14.))
            .line_height(px(22.))
            .child(crate::ui::confirm_boxes::confirm_head(
                None,
                tr(keys::URL_AUTH_PHONE_SURE_TITLE),
            ))
            .child(marked(&text))
            .child(crate::ui::shell::box_buttons(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        crate::ui::confirm_boxes::box_button(
                            "oauth-phone-deny",
                            tr(keys::URL_AUTH_PHONE_SURE_DENY),
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.accept_oauth(false, cx))),
                    )
                    .child(
                        crate::ui::confirm_boxes::box_button(
                            "oauth-phone-allow",
                            tr(keys::Q_MEDIA_ALLOW),
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.accept_oauth(true, cx))),
                    ),
            ))
    }

    fn build_oauth_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::OauthLogin, |this, _, cx| {
                this.close_oauth_box(cx);
            });
        app.update(cx, |this, cx| {
            let Some(stage) = this.session().map(|session| session.bots.oauth.clone()) else {
                return dialog.on_close(on_close);
            };
            let Some(ask) = stage.ask() else {
                return dialog.on_close(on_close);
            };
            let accepting = stage.accepting();
            let (page, width, body) = match &stage {
                OauthStage::CodeFirst { .. }
                | OauthStage::CheckingCode { .. }
                | OauthStage::PickCode { .. } => {
                    let busy = matches!(stage, OauthStage::CheckingCode { .. });
                    ("code", ASK_WIDTH, this.oauth_code_page(ask, busy, cx))
                }
                OauthStage::AskPhone { .. } => ("phone", ASK_WIDTH, this.oauth_phone_page(ask, cx)),
                _ => ("box", WIDTH, this.oauth_confirm_page(ask, accepting, cx)),
            };
            let body = body
                .id("oauth-box")
                .debug_selector(|| "oauth-box".into())
                .w_full()
                .px(px(PAD))
                .pb(px(12.))
                .with_animation(
                    ElementId::Name(format!("oauth-page-{page}").into()),
                    Animation::new(FADE),
                    |page, shown| page.opacity(shown),
                );
            dialog
                .overlay(true)
                .centered()
                .close_button(false)
                .w(px(width))
                .p_0()
                .content(one_shot_dialog_content(body.into_any_element()))
                // Sent: the box stays until the answer, whatever closes it.
                .overlay_closable(!accepting)
                .keyboard(!accepting)
                .on_close(on_close)
        })
    }

    /// `QIRO_DEMO_OAUTH` picks the page: unset for a site, `bot`, `app`,
    /// `code`, `phone` or `busy`.
    fn demo_oauth(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let page = std::env::var("QIRO_DEMO_OAUTH").unwrap_or_default();
        if let Some(stage) = self.oauth_stage_mut() {
            *stage = demo_stage(&page);
        }
        self.open_box(DialogKind::OauthLogin);
        cx.notify();
    }
}

fn demo_stage(page: &str) -> OauthStage {
    let ask = OauthAsk {
        url: SecretCode::default(),
        info: OauthLinkInfo {
            domain: "example.org".into(),
            from_app: page == "app",
            bot_user_id: 502,
            request_write_access: page == "bot",
            platform: "Windows".into(),
            browser: "Chrome".into(),
            ip_address: "192.0.2.17".into(),
            location: "Amsterdam".into(),
            match_codes: ["🐶", "🍋", "🚀"].map(String::from).to_vec(),
            ..Default::default()
        },
        allow_write: false,
    };
    let code = String::new();
    match page {
        "code" => OauthStage::PickCode { ask },
        "phone" => OauthStage::AskPhone { ask, code },
        "busy" => OauthStage::Accepting {
            request: RequestId(1),
            ask,
            code,
            allow_phone: false,
        },
        _ => OauthStage::Confirm { ask, code },
    }
}

register_demos![
    DemoSpec::ready(
        "ready-oauth",
        super::demo::seed_ready_chats_session,
        "screenshot demo — logging in on a website (injected, no live Telegram)"
    )
    .setup(QiroApp::demo_oauth),
];

crate::ui::shell::register_dialogs! {
    /// `oauth` link: who asks to sign in, from where, and "Log in".
    OauthLogin => DialogSpec::new(
        2921,
        |app| app.session().is_some_and(|s| s.bots.oauth.ask().is_some()),
        QiroApp::build_oauth_dialog,
    )
    .close(|app, _, cx| app.close_oauth_box(cx)),
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "oauth_box_tests.rs"]
mod tests;
