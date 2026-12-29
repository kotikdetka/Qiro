//! Where the account-level sync updates show up: the frozen-account
//! banner and info dialog (tdesktop `FrozenWriteRestriction` /
//! `FrozenInfoBox`), the live-location strip, the free transcription
//! counter and the age verification prompt (tdesktop
//! `ShowAgeVerification`).
#![deny(clippy::indexing_slicing)]

use super::account_state::OpenNotice;
use super::ai_compose::marked_link;
use super::app::QiroApp;
use super::list_notices::{LiveCard, LiveRow};
use crate::ui::status_note::StatusNote;
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{Key, keys, tr, tr_with};
use qiro::state::{
    age_verification_about, age_verification_bot_url, freeze_deadline_label, live_left_label,
    live_strip_label, speech_trial_reset_label, speech_trial_toast,
};
use qiro::telegram::envelope::SpeechTrialUpdate;

/// The free-transcription quota last seen, so a change can toast once.
/// Each account has its own quota: the value is the account's that set it
/// (`OwnedBy`), and the first one seen after a switch is only recorded, so
/// switching between two accounts toasts nothing.
#[derive(Default)]
struct SpeechTrialSeen(qiro::ids::OwnedBy<Option<SpeechTrialUpdate>>);

impl Global for SpeechTrialSeen {}

/// How many running shares the strip lists before it summarizes.
const LIVE_STRIP_ROWS: usize = 3;

/// The two paragraphs of the frozen-account dialog: title key, text key.
const FROZEN_ROWS: [(Key, Key); 2] = [
    (keys::Q_LEFTOVERS_VIOLATION_OF_TERMS, keys::FROZEN_TEXT1),
    (keys::Q_LEFTOVERS_READ_ONLY_MODE, keys::FROZEN_TEXT2),
];

impl QiroApp {
    /// Toast the free transcription quota when a transcription changed it,
    /// as tdesktop does; nothing is shown under the voice rows.
    pub(super) fn sync_speech_trial_hint(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((trial, premium, account)) = self
            .session()
            .and_then(|s| Some((s.sync.speech_trial?, s.my_is_premium(), s.account.clone())))
        else {
            return;
        };
        let seen = cx.default_global::<SpeechTrialSeen>().0.for_owner(&account);
        let previous = *seen;
        if previous == Some(trial) {
            return;
        }
        *seen = Some(trial);
        let now = qiro::local_time::now_unix();
        let Some(text) = speech_trial_toast(previous, trial, premium, now) else {
            return;
        };
        if trial.left_count > 0 {
            self.set_note(StatusNote::info(text));
            return;
        }
        // tdesktop `ShowTrialTranscribesToast`: "Telegram Premium" opens
        // the voice-to-text preview.
        let date = format!("**{}**", speech_trial_reset_label(&trial, now));
        let marked = marked_link(
            &tr_with(keys::AUDIO_TRANSCRIBE_TRIALS_OVER, &[("date", &date)]),
            "link",
            tr(keys::SETTINGS_PRIVACY_PREMIUM_LINK),
        );
        let toast = Self::marked_toast("speech-trial-toast", marked, cx, |this, _, cx| {
            this.open_premium_at(qiro::premium_hub::PremiumFeature::VoiceRecognition, cx);
        });
        cx.defer_in(window, move |_, window, cx| {
            window.push_notification(toast, cx);
        });
    }

    /// The details of the frozen account.
    pub(crate) fn open_frozen_notice(&mut self, cx: &mut Context<Self>) {
        self.account_boxes.notice = OpenNotice::Frozen;
        self.open_box(crate::ui::shell::DialogKind::AccountNotice);
        cx.notify();
    }

    /// The live locations of ours that run now: where, how long is left and
    /// whether someone looked. Drawn by `list_notices`.
    pub(in crate::ui) fn live_card(&self) -> Option<LiveCard> {
        let session = self.session()?;
        let now = qiro::local_time::now_unix();
        let count = session.sync.live_shares_at(now).count();
        if count == 0 {
            return None;
        }
        let rows = session
            .sync
            .live_shares_at(now)
            .take(LIVE_STRIP_ROWS)
            .map(|share| {
                let mut detail = live_left_label(share.expires_at, now);
                if share.viewed {
                    detail.push_str(tr(keys::Q_OPS_VIEWED));
                }
                LiveRow {
                    title: session
                        .chats
                        .get(&share.chat_id.0)
                        .map(|chat| chat.title.clone())
                        .unwrap_or_else(|| tr(keys::Q_OPS_CHAT_2).to_string()),
                    detail,
                    chat: share.chat_id,
                    message: share.message_id,
                }
            })
            .collect();
        Some(LiveCard {
            label: live_strip_label(count),
            rows,
            more: (count > LIVE_STRIP_ROWS).then(|| {
                tr_with(
                    keys::Q_OPS_AND_MORE,
                    &[("len", &(count - LIVE_STRIP_ROWS).to_string())],
                )
            }),
        })
    }

    /// Dialog body for the frozen account (tdesktop `FrozenInfoBox`).
    pub(crate) fn frozen_dialog_parts(
        &self,
        cx: &mut Context<Self>,
    ) -> (SharedString, AnyElement, AnyElement, bool) {
        let info = self.session().and_then(|s| s.sync.freeze.clone());
        let Some(info) = info else {
            return (
                "".into(),
                div().into_any_element(),
                div().into_any_element(),
                false,
            );
        };
        let deadline = freeze_deadline_label(&info, qiro::local_time::now_unix());
        let appeal = tr_with(
            keys::Q_OPS_APPEAL_VIA_SPAMBOT_BEFORE_OR,
            &[("deadline", &deadline.to_string())],
        );
        let row = |title: &str, text: String, cx: &mut Context<Self>| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_sm().font_semibold().child(title.to_string()))
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(text),
                )
        };
        let mut body = div().flex().flex_col().gap_3();
        for (title, text) in FROZEN_ROWS {
            body = body.child(row(tr(title), tr(text).to_string(), cx));
        }
        body = body.child(row(tr(keys::Q_OPS_APPEAL_BEFORE_DEACTIVATION), appeal, cx));
        let url = info.appeal_link.clone();
        let footer = div()
            .flex()
            .justify_end()
            .gap_2()
            .flex_wrap_reverse()
            .child(
                Button::new("frozen-close")
                    .label(tr(keys::CLOSE))
                    .ghost()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.account_boxes.notice.close();
                        cx.notify();
                    })),
            )
            .when(!url.is_empty(), |this| {
                this.child(
                    Button::new("frozen-appeal")
                        .label(tr(keys::Q_OPS_SUBMIT_AN_APPEAL))
                        .primary()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_link(&url, cx);
                        })),
                )
            });
        (
            tr(keys::FROZEN_TITLE).into(),
            body.into_any_element(),
            footer.into_any_element(),
            false,
        )
    }

    /// Dialog body for age verification (tdesktop `ShowAgeVerification`).
    pub(crate) fn age_verify_dialog_parts(
        &self,
        cx: &mut Context<Self>,
    ) -> (SharedString, AnyElement, AnyElement, bool) {
        let params = self
            .session()
            .and_then(|s| s.sync.age_verification.as_ref().map(|v| v.params.clone()));
        let Some(params) = params else {
            return (
                "".into(),
                div().into_any_element(),
                div().into_any_element(),
                false,
            );
        };
        let bot_url = age_verification_bot_url(&params);
        let body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_sm().child(age_verification_about(&params)))
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(keys::Q_OPS_THIS_IS_A_ONE_TIME)),
            );
        let footer = div()
            .flex()
            .justify_end()
            .gap_2()
            .flex_wrap_reverse()
            .child(
                Button::new("age-verify-close")
                    .label(tr(keys::CLOSE))
                    .ghost()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.account_boxes.notice.close();
                        cx.notify();
                    })),
            )
            .when_some(bot_url, |this, url| {
                this.child(
                    Button::new("age-verify-open")
                        .label(tr(keys::Q_OPS_VERIFY_MY_AGE))
                        .primary()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(session) = this.session_mut() {
                                session.sync.start_age_check();
                            }
                            this.open_link(&url, cx);
                        })),
                )
            });
        (
            tr(keys::Q_OPS_AGE_VERIFICATION).into(),
            body.into_any_element(),
            footer.into_any_element(),
            false,
        )
    }

    /// The "Show 18+ Content" switch. Turning it on while the server asks
    /// for age verification opens the prompt first (tdesktop
    /// `ShowAgeVerificationRequired`); once the user has started the
    /// verification, the server decides.
    pub(super) fn toggle_sensitive_content(&mut self, on: bool, cx: &mut Context<Self>) {
        let needs_verification = self
            .session()
            .is_some_and(|s| s.sync.age_verification.is_some());
        if qiro::state::age_gate_blocks(
            on,
            needs_verification,
            self.session().is_some_and(|s| s.sync.age_check_started()),
        ) {
            self.account_boxes.notice = OpenNotice::AgeVerify;
            self.open_box(crate::ui::shell::DialogKind::AccountNotice);
            cx.notify();
        } else {
            self.set_sensitive_content(on, cx);
        }
    }
}
