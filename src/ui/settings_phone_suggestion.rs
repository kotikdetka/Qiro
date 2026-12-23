//! The "Is +X still your number?" block at the top of Settings (tdesktop
//! `SetupValidatePhoneNumberSuggestion`). It shows while TDLib has
//! `suggestedActionCheckPhoneNumber` pending. Yes hides the suggestion;
//! No explains that the number is changed in the official app.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::group_panels::format_phone;
use crate::ui::settings_window::rows::{ROW_CAPTION_SIZE, ROW_TITLE_SIZE};
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::chatlist_suggestions::{PhoneSuggestion, Suggestion};
use qiro::lang::{keys, tr};

impl QiroApp {
    /// The prompt, or `None` when TDLib has no phone suggestion pending.
    pub(super) fn settings_phone_suggestion(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let phone = self.session()?.chat_list.suggestions.phone;
        if phone == PhoneSuggestion::Absent {
            return None;
        }
        self.settings_phone_suggestion_body(cx)
    }

    /// `settings_phone_suggestion` past its cheap check. A debug build reserves this
    /// builder's whole frame on entry, so frames that show nothing skip
    /// it (docs/decisions/main-thread-stack.md).
    /// The outer function repeats this body's first check; keep the two in step.
    #[inline(never)]
    fn settings_phone_suggestion_body(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let session = self.session()?;
        if session.chat_list.suggestions.phone == PhoneSuggestion::Absent {
            return None;
        }
        let phone = session
            .my_user_id
            .and_then(|me| session.user(me))
            .map(|user| format_phone(&user.phone_number))
            .unwrap_or_default();
        let (muted, fill) = (cx.theme().muted_foreground, cx.theme().tokens.group_box);
        let note = session.chat_list.suggestions.phone == PhoneSuggestion::NotMine;
        Some(
            div()
                .id("settings-phone-suggestion")
                .flex()
                .flex_col()
                .gap_1()
                .px_3()
                .py_2()
                .rounded(px(16.))
                .bg(fill)
                .child(
                    div()
                        .text_size(ROW_TITLE_SIZE)
                        .font_semibold()
                        .child(qiro::phone_suggestion::title(&phone)),
                )
                .child(
                    div()
                        .text_size(ROW_CAPTION_SIZE)
                        .text_color(muted)
                        .child(qiro::phone_suggestion::about()),
                )
                .child(
                    div().flex().gap_2().pt_1().children([
                        Button::new("settings-phone-yes")
                            .label(tr(keys::BOX_YES))
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dismiss_suggestion(&Suggestion::CheckPhone, cx);
                            }))
                            .into_any_element(),
                        Button::new("settings-phone-no")
                            .label(tr(keys::BOX_NO))
                            .small()
                            .ghost()
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(session) = this.session_mut() {
                                    session.chat_list.suggestions.answer_phone_no();
                                }
                                cx.notify();
                            }))
                            .into_any_element(),
                        Button::new("settings-phone-learn-more")
                            .label(tr(keys::Q_PREFS_LEARN_MORE))
                            .small()
                            .ghost()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_link(qiro::phone_suggestion::LEARN_MORE_URL, cx)
                            }))
                            .into_any_element(),
                    ]),
                )
                .when(note, |this| {
                    this.child(
                        div()
                            .pt_1()
                            .text_size(ROW_CAPTION_SIZE)
                            .child(qiro::phone_suggestion::change_note()),
                    )
                })
                .into_any_element(),
        )
    }
}
