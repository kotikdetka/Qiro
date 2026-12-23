//! "Qiro Settings" → Deleted (mokaGram «Удалёнки»): keep others' deleted
//! messages and the text before edits (`qiro::kept_history`), how long,
//! and the kept deleted messages themselves.

use super::super::settings_window::rows::{
    CARD_GAP, ROW_TEXT_X, danger_row, detail_row, group, stepper_row,
};
use crate::ui::QiroApp;
use crate::ui::settings_window::rows::ROW_CAPTION_SIZE;
use gpui_kit::assets::IconName;
use gpui_kit::component::*;
use gpui_kit::prelude::*;
use gpui_kit::*;
use qiro::lang::{keys, tr};

/// The keep-for choices, in days; 0 keeps for good.
const KEEP_STEPS: [u32; 8] = [1, 3, 7, 14, 30, 90, 365, 0];
/// The kept deleted messages listed on the page.
const LISTED: usize = 50;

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
        let (deleted, versions) = qiro::kept_history::counts();
        let mut kept: Vec<AnyElement> = qiro::kept_history::deleted_copies()
            .into_iter()
            .take(LISTED)
            .enumerate()
            .map(|(ix, copy)| {
                let who = match (copy.sender_name.is_empty(), copy.chat_title.is_empty()) {
                    (false, false) => format!("{} · {}", copy.sender_name, copy.chat_title),
                    (false, true) => copy.sender_name.clone(),
                    _ => copy.chat_title.clone(),
                };
                let caption = format!(
                    "{who} · {}",
                    super::super::message_text::format_unix_date_time(i64::from(copy.date))
                );
                let text = copy.text.clone();
                detail_row(
                    ("extras-kept", ix),
                    copy.text,
                    caption,
                    move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(text.clone())),
                    cx,
                )
                .into_any_element()
            })
            .collect();
        if kept.is_empty() {
            kept.push(
                div()
                    .px(px(ROW_TEXT_X))
                    .py(px(12.))
                    .text_size(ROW_CAPTION_SIZE)
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(keys::Q_EXTRAS_KEPT_NONE))
                    .into_any_element(),
            );
        }
        if deleted + versions > 0 {
            kept.push(danger_row(
                "extras-kept-clear",
                IconName::Trash,
                tr(keys::Q_EXTRAS_KEPT_CLEAR),
                cx.listener(|_, _, _, cx| {
                    let now = i32::try_from(qiro::local_time::now_unix()).unwrap_or(i32::MAX);
                    qiro::kept_history::clear(now);
                    cx.notify();
                }),
                cx,
            ));
        }
        if deleted + versions > 0 {
            let counts = tr(keys::Q_EXTRAS_KEPT_COUNTS)
                .replace("{deleted}", &deleted.to_string())
                .replace("{versions}", &versions.to_string());
            kept.insert(
                0,
                div()
                    .px(px(ROW_TEXT_X))
                    .py(px(8.))
                    .text_size(ROW_CAPTION_SIZE)
                    .text_color(cx.theme().muted_foreground)
                    .child(counts)
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(CARD_GAP))
            .child(super::noted(switches, tr(keys::Q_EXTRAS_DELETED_NOTE), cx))
            .child(group(None, keep))
            .child(group(Some(tr(keys::Q_EXTRAS_KEPT_TITLE)), kept))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::step_keep;
    use std::prelude::v1::test;

    #[test]
    fn keep_days_step_through_the_choices_and_stop_at_the_ends() {
        assert_eq!(step_keep(30, 1), 90);
        assert_eq!(step_keep(30, -1), 14);
        assert_eq!(step_keep(1, -1), 1);
        assert_eq!(step_keep(365, 1), 0);
        assert_eq!(step_keep(0, 1), 0);
    }
}
