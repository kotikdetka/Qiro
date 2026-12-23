//! The blocks a bot's profile adds to the column (mokaGram
//! `DetailsFiller`): the mini app button, permissions, the affiliate
//! program and balance, adding the bot, the owner's rows. Each is a card
//! of its own, its explanation a small note under it.
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::pressable::{panel_card, profile_row};
use crate::ui::settings_window::rows::card_note;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::switch_row::SwitchRowExt as _;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::bot_invite::{Invite, invite_about, invite_label};
use qiro::lang::{keys, tr, tr_with};

/// mokaGram `infoOpenApp`: the mini app button's height.
const OPEN_APP_HEIGHT: f32 = 40.;

impl QiroApp {
    /// The bot's own blocks, top to bottom; none for people.
    pub(in crate::ui) fn bot_profile_blocks(
        &self,
        user_id: i64,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut blocks = Vec::new();
        let Some(user) = self
            .session()
            .and_then(|session| session.user(user_id))
            .filter(|user| user.is_bot)
        else {
            return blocks;
        };
        if user.has_main_web_app {
            blocks.push(
                panel_card(cx)
                    .px_3()
                    .py_3()
                    .child(
                        Button::new("info-panel-open-app")
                            .primary()
                            .rounded_full()
                            .w_full()
                            .h(px(OPEN_APP_HEIGHT))
                            .label(tr(keys::Q_MEDIA_OPEN_APP))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_main_web_app(user_id, "", cx);
                            })),
                    )
                    .into_any_element(),
            );
            blocks.push(mini_app_terms(cx));
        }
        blocks.extend(self.bot_permissions_section(user_id, cx));
        blocks.extend(self.bot_earn_rows(user_id, cx));
        if let Some(facts) = self.bot_invite_facts(user_id)
            && let Some(label) = invite_label(&facts)
        {
            blocks.push(
                panel_card(cx)
                    .child(
                        profile_row(
                            "info-panel-add-bot",
                            IconName::UserPlus,
                            tr(label),
                            false,
                            cx,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_add_bot_dialog(user_id, Invite::default(), cx);
                        })),
                    )
                    .into_any_element(),
            );
            if let Some(about) = invite_about(&facts) {
                blocks.push(card_note(tr(about), cx).into_any_element());
            }
        }
        // The owner of a bot: invite people (tdesktop `makeInviteToBot`),
        // verify accounts with it, edit it.
        let mut own: Vec<AnyElement> = Vec::new();
        if user.can_be_edited {
            own.push(
                profile_row(
                    "info-panel-invite-to-bot",
                    IconName::UserPlus,
                    tr(keys::PROFILE_INVITE_TO_BOT),
                    false,
                    cx,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_invite_to_bot(user_id, cx);
                }))
                .into_any_element(),
            );
        }
        own.extend(self.bot_verify_accounts_row(user_id, cx));
        own.extend(self.bot_edit_row(user_id, cx));
        if !own.is_empty() {
            blocks.push(panel_card(cx).children(own).into_any_element());
        }
        // Only with the experimental option on (mokaGram `FastButtonsMode`).
        if qiro::advanced::experimental::fast_buttons_mode() {
            blocks.push(
                panel_card(cx)
                    .child(
                        switch_line(tr(keys::Q_MEDIA_FAST_BUTTONS_MODE))
                            .child(
                                Switch::new("info-panel-fast-buttons")
                                    .checked(qiro::fast_buttons::is_enabled(user_id))
                                    .accessibility_label(tr(keys::Q_MEDIA_FAST_BUTTONS_MODE))
                                    .on_click(cx.listener(move |this, &next: &bool, _, cx| {
                                        qiro::fast_buttons::set_enabled(user_id, next);
                                        this.rebuild_rows_in_every_window(cx);
                                        cx.notify();
                                    })),
                            )
                            .switch_row(),
                    )
                    .into_any_element(),
            );
            blocks.push(card_note(tr(keys::Q_MEDIA_KEYS_1_TO_9_PRESS), cx).into_any_element());
        }
        blocks
    }
}

/// A profile card's switch row without its switch: 48 high, the label
/// wraps and the switch keeps its place at the end.
pub(in crate::ui) fn switch_line(label: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .min_h(px(48.))
        .py_1p5()
        .pl(px(24.))
        .pr(px(16.))
        .child(div().flex_1().min_w_0().text_size(px(13.)).child(label))
}

/// The note under the mini app button, its terms a link inside the
/// sentence (mokaGram `lng_profile_open_app_about`).
fn mini_app_terms(cx: &mut Context<QiroApp>) -> AnyElement {
    let link = tr(keys::PROFILE_OPEN_APP_TERMS);
    let text = tr_with(keys::Q_MEDIA_OPEN_APP_AGREE, &[("terms", link)]);
    let start = text.find(link).unwrap_or(text.len());
    let range = start..start.saturating_add(link.len()).min(text.len());
    let app = cx.entity().downgrade();
    div()
        .px_4()
        .text_sm()
        .text_center()
        .text_color(cx.theme().muted_foreground)
        .child(
            InteractiveText::new(
                "info-panel-open-app-terms",
                StyledText::new(text).with_highlights(vec![(
                    range.clone(),
                    HighlightStyle {
                        color: Some(crate::ui::chat_theme::accent().into()),
                        ..Default::default()
                    },
                )]),
            )
            .on_click(vec![range], move |_, _, cx| {
                let _ = app.update(cx, |this, cx| {
                    this.open_link(qiro::web_app::MINI_APP_TERMS_URL, cx);
                });
            }),
        )
        .into_any_element()
}
