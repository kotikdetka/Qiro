//! "Qiro Settings" → Deleted (mokaGram «Удалёнки»): keep others' deleted
//! messages and the text before edits (`qiro::kept_history`), how long,
//! and the kept deleted messages themselves.

use super::super::settings_window::rows::{
    CARD_GAP, ROW_CAPTION_SIZE, ROW_TITLE_SIZE, card, card_note, danger_row, group,
    section_heading, stepper_row,
};
use super::kept_box::Kept;
use crate::ui::QiroApp;
use crate::ui::message_text::kit_avatar_element;
use crate::ui::wall_clock::WallClock;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants};
use gpui_kit::component::menu::{ContextMenuExt, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::*;
use gpui_kit::*;
use qiro::ids::{ChatId, MessageId};
use qiro::kept_history::KeptCopy;
use qiro::lang::{keys, tr};
use qiro::state::short_date_time;
use qiro::telegram::envelope::MessageSender;

/// The keep-for choices, in days; 0 keeps for good.
const KEEP_STEPS: [u32; 8] = [1, 3, 7, 14, 30, 90, 365, 0];
/// The kept deleted messages listed at first and with each "Show more".
pub(super) const LISTED: usize = 50;
/// The lines a long message shows.
const TEXT_LINES: usize = 8;

fn step_keep(days: u32, delta: i32) -> u32 {
    let at = KEEP_STEPS.iter().position(|&d| d == days).unwrap_or(4);
    let next = if delta < 0 {
        at.saturating_sub(1)
    } else {
        (at + 1).min(KEEP_STEPS.len() - 1)
    };
    KEEP_STEPS.get(next).copied().unwrap_or(days)
}

const SWITCHES: &[super::PrefSet] = &[
    |c, on| c.history.save_deleted = on,
    |c, on| c.history.dim_deleted = on,
    |c, on| c.history.save_edited = on,
];

fn keep_label(days: u32) -> String {
    if days == 0 {
        tr(keys::Q_EXTRAS_KEEP_FOREVER).to_string()
    } else {
        format!("{days} {}", tr(keys::Q_EXTRAS_KEEP_DAYS_UNIT))
    }
}

impl QiroApp {
    pub(in crate::ui) fn extras_deleted_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let prefs = self.chat_prefs.history;
        let switches = vec![
            self.pref_switch(
                "extras-save-deleted",
                keys::Q_EXTRAS_SAVE_DELETED,
                Some(keys::Q_EXTRAS_SAVE_DELETED_ABOUT),
                prefs.save_deleted,
                |c, on| c.history.save_deleted = on,
                cx,
            ),
            self.pref_switch(
                "extras-dim-deleted",
                keys::Q_EXTRAS_DIM_DELETED,
                Some(keys::Q_EXTRAS_DIM_DELETED_ABOUT),
                prefs.dim_deleted,
                |c, on| c.history.dim_deleted = on,
                cx,
            ),
            self.pref_switch(
                "extras-save-edited",
                keys::Q_EXTRAS_SAVE_EDITED,
                Some(keys::Q_EXTRAS_SAVE_EDITED_ABOUT),
                prefs.save_edited,
                |c, on| c.history.save_edited = on,
                cx,
            ),
        ];
        let switches = self.pref_group(
            "extras-reset-deleted",
            keys::Q_EXTRAS_CHATS_MESSAGES,
            switches,
            SWITCHES,
            cx,
        );
        let keep = vec![stepper_row(
            "extras-keep-days",
            tr(keys::Q_EXTRAS_KEEP_FOR),
            keep_label(prefs.keep_days),
            cx.listener(|this, &delta, _, cx| {
                this.set_chat_prefs(cx, |c| {
                    c.history.keep_days = step_keep(c.history.keep_days, delta)
                })
            }),
            cx,
        )];
        div()
            .flex()
            .flex_col()
            .gap(px(CARD_GAP))
            .child(super::noted(switches, tr(keys::Q_EXTRAS_DELETED_NOTE), cx))
            .child(group(None, keep))
            .children(self.kept_messages(cx))
            .into_any_element()
    }

    /// The kept deleted messages, a card each, newest first; the page's
    /// search looks through all of them.
    fn kept_messages(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let query = self.settings.section_search.query(cx).trim().to_lowercase();
        let (deleted, versions) = qiro::kept_history::counts();
        let mut copies = qiro::kept_history::deleted_copies();
        copies.retain(|copy| holds(copy, &query));
        let listed = LISTED * (self.settings.kept_pages + 1);
        let more = copies.len() > listed;
        let mut out = vec![
            div()
                .mt(px(8.))
                .child(section_heading(tr(keys::Q_EXTRAS_KEPT_TITLE), cx))
                .into_any_element(),
        ];
        out.extend(
            copies
                .into_iter()
                .take(listed)
                .map(|copy| self.kept_card(copy, Kept::AnyChat, cx)),
        );
        if more {
            out.push(
                Button::new("extras-kept-more")
                    .label(tr(keys::Q_CHAT_SHOW_MORE))
                    .ghost()
                    .rounded_full()
                    .self_center()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings.kept_pages += 1;
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        if deleted + versions == 0 {
            out.push(card_note(tr(keys::Q_EXTRAS_KEPT_NONE), cx).into_any_element());
        } else if query.is_empty() {
            let counts = tr(keys::Q_EXTRAS_KEPT_COUNTS)
                .replace("{deleted}", &deleted.to_string())
                .replace("{versions}", &versions.to_string());
            out.push(card_note(&counts, cx).into_any_element());
            let clear = danger_row(
                "extras-kept-clear",
                IconName::Trash,
                tr(keys::Q_EXTRAS_KEPT_CLEAR),
                cx.listener(|_, _, window, cx| confirm_clear(window, cx)),
                cx,
            );
            out.push(group(None, [clear]).into_any_element());
        }
        out
    }

    /// One kept copy: who, when it went or changed, where, and all it said.
    /// A click opens its place in the chat.
    pub(super) fn kept_card(
        &self,
        copy: KeptCopy,
        kept: Kept,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (chat, message) = (ChatId(copy.chat_id), MessageId(copy.message_id));
        let session = self.session();
        let sender = copy
            .sender
            .unwrap_or(MessageSender::Chat { chat_id: chat.0 });
        let photo = session.and_then(|session| match sender {
            MessageSender::User { user_id } => session.user_photo_path(user_id),
            MessageSender::Chat { chat_id } => session.chat_photo_path(ChatId(chat_id)),
        });
        // The box compares with the text now, so the message must be loaded.
        let compared = kept == Kept::Edited
            && session
                .and_then(|session| session.histories.get(&chat.0))
                .is_some_and(|history| history.messages.contains_key(&message.0));
        let known = session
            .is_some_and(|session| session.chats.contains_key(&chat.0) && session.owns_copy(&copy));
        let who = if copy.sender_name.is_empty() {
            copy.chat_title.clone()
        } else {
            copy.sender_name.clone()
        };
        let place =
            (kept == Kept::AnyChat && copy.chat_title != who).then(|| copy.chat_title.clone());
        let clock = WallClock::of(cx);
        let gone = short_date_time(&clock.civil(i64::from(copy.at)), &clock.civil(clock.now()));
        let muted = cx.theme().muted_foreground;
        let hover = cx.theme().secondary_hover;
        let text = copy.text.clone();
        let copied = (cx.weak_entity(), copy.clone());
        card(cx)
            .id(SharedString::from(format!(
                "extras-kept-{}-{}-{}",
                chat.0, message.0, copy.at
            )))
            .px(px(14.))
            .py(px(12.))
            .flex_row()
            .gap(px(12.))
            .child(div().flex_none().child(kit_avatar_element(
                &who,
                photo.map(std::path::Path::new),
                px(40.),
            )))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(ROW_TITLE_SIZE)
                                    .font_semibold()
                                    .child(who),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(ROW_CAPTION_SIZE)
                                    .text_color(muted)
                                    .child(gone),
                            ),
                    )
                    .children(place.map(|place| {
                        div()
                            .truncate()
                            .text_size(ROW_CAPTION_SIZE)
                            .text_color(muted)
                            .child(place)
                    }))
                    .when(!text.is_empty(), |this| {
                        this.child(
                            div()
                                .text_size(ROW_TITLE_SIZE)
                                .line_clamp(TEXT_LINES)
                                .child(text),
                        )
                    })
                    .when(compared, |this| {
                        this.child(
                            Button::new("kept-compare")
                                .label(tr(keys::Q_EXTRAS_WHAT_CHANGED))
                                .ghost()
                                .small()
                                .rounded_full()
                                .self_end()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.open_what_changed(chat, message, cx);
                                })),
                        )
                    }),
            )
            .when(known, |this| {
                this.cursor_pointer()
                    .hover(move |s| s.rounded(px(22.)).bg(hover))
                    .role(Role::Button)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        match kept {
                            Kept::AnyChat => this.close_settings(),
                            Kept::Deleted | Kept::Edited => this.close_kept_box(cx),
                        }
                        this.go_to_message_in(chat, message, window, cx);
                    }))
            })
            .context_menu(move |menu, _, _| {
                let (weak, copy) = copied.clone();
                let text = copy.text.clone();
                let menu = menu.item(
                    PopupMenuItem::new(tr(keys::CONTEXT_COPY_TEXT))
                        .icon(IconName::Copy)
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                        }),
                );
                if kept == Kept::Edited {
                    return menu;
                }
                menu.item(
                    PopupMenuItem::new(tr(keys::Q_EXTRAS_KEPT_REMOVE))
                        .icon(IconName::Trash)
                        .on_click(move |_, _, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                qiro::kept_history::remove_deleted(&copy, now());
                                if let Some(session) = this.session_mut() {
                                    session.drop_kept_row(&copy);
                                }
                                cx.notify();
                            });
                        }),
                )
            })
            .into_any_element()
    }
}

/// Whether the page's search `query` (lowered) is in the message, its
/// writer's name or its chat's.
pub(super) fn holds(copy: &KeptCopy, query: &str) -> bool {
    [&copy.text, &copy.sender_name, &copy.chat_title]
        .iter()
        .any(|part| part.to_lowercase().contains(query))
}

pub(super) fn now() -> i32 {
    i32::try_from(qiro::local_time::now_unix()).unwrap_or(i32::MAX)
}

fn confirm_clear(window: &mut Window, cx: &mut Context<QiroApp>) {
    let this = cx.weak_entity();
    window.open_alert_dialog(cx, move |alert, _, _| {
        let this = this.clone();
        alert
            .description(tr(keys::Q_EXTRAS_KEPT_CLEAR_SURE))
            .ok_text(tr(keys::BOX_DELETE))
            .ok_variant(ButtonVariant::Danger)
            .cancel_text(tr(keys::CANCEL))
            .show_cancel(true)
            .on_ok(move |_, _, cx| {
                qiro::kept_history::clear(now());
                let _ = this.update(cx, |_, cx| cx.notify());
                true
            })
    });
}

#[cfg(test)]
mod tests {
    use super::{KeptCopy, holds, step_keep};
    use std::prelude::v1::test;

    #[test]
    fn the_search_looks_in_the_text_the_writer_and_the_chat() {
        let copy = KeptCopy {
            sender_name: "Маша".into(),
            chat_title: "Work".into(),
            text: "Привет".into(),
            ..KeptCopy::default()
        };
        assert!(["", "прив", "маш", "work"].iter().all(|q| holds(&copy, q)));
        assert!(!holds(&copy, "пока"));
    }

    #[test]
    fn keep_days_step_through_the_choices_and_stop_at_the_ends() {
        assert_eq!(step_keep(30, 1), 90);
        assert_eq!(step_keep(30, -1), 14);
        assert_eq!(step_keep(1, -1), 1);
        assert_eq!(step_keep(365, 1), 0);
        assert_eq!(step_keep(0, 1), 0);
    }
}
