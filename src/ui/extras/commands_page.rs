//! "Qiro Settings" → Quick commands (mokaGram «Быстрые команды»): the
//! composer's inline answers (`qiro::inline_calc`) and dot commands
//! (`qiro::dot_commands`).

use super::super::settings_window::rows::CARD_GAP;
use super::PrefSet;
use crate::ui::QiroApp;
use gpui_kit::*;
use qiro::lang::{keys, tr};

const ANSWERS: &[PrefSet] = &[
    |c, on| c.inline.enabled = on,
    |c, on| c.inline.math = on,
    |c, on| c.inline.units = on,
    |c, on| c.inline.time_zones = on,
    |c, on| c.inline.degrees = on,
];
const DOTS: &[PrefSet] = &[|c, on| c.commands.enabled = on];

impl QiroApp {
    pub(in crate::ui) fn extras_commands_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let inline = self.chat_prefs.inline;
        let commands = self.chat_prefs.commands;
        let mut answers = vec![self.pref_switch(
            "extras-inline",
            keys::Q_EXTRAS_INLINE,
            Some(keys::Q_EXTRAS_INLINE_ABOUT),
            inline.enabled,
            |c, on| c.inline.enabled = on,
            cx,
        )];
        if inline.enabled {
            let parts = [
                (
                    "extras-inline-math",
                    keys::Q_EXTRAS_INLINE_MATH,
                    inline.math,
                ),
                (
                    "extras-inline-units",
                    keys::Q_EXTRAS_INLINE_UNITS,
                    inline.units,
                ),
                (
                    "extras-inline-zones",
                    keys::Q_EXTRAS_INLINE_ZONES,
                    inline.time_zones,
                ),
                (
                    "extras-inline-degrees",
                    keys::Q_EXTRAS_INLINE_DEGREES,
                    inline.degrees,
                ),
            ];
            for ((id, title, value), set) in parts.into_iter().zip(ANSWERS.iter().skip(1)) {
                answers.push(self.pref_switch(id, title, None, value, *set, cx));
            }
        }
        let dots = vec![self.pref_switch(
            "extras-dot-commands",
            keys::Q_EXTRAS_DOT_COMMANDS,
            Some(keys::Q_EXTRAS_DOT_COMMANDS_ABOUT),
            commands.enabled,
            |c, on| c.commands.enabled = on,
            cx,
        )];
        let answers = self.pref_group(
            "extras-reset-inline",
            keys::Q_EXTRAS_INLINE,
            answers,
            ANSWERS,
            cx,
        );
        let dots = self.pref_group(
            "extras-reset-dots",
            keys::Q_EXTRAS_DOT_COMMANDS,
            dots,
            DOTS,
            cx,
        );
        div()
            .flex()
            .flex_col()
            .gap(px(CARD_GAP))
            .child(answers)
            .child(super::noted(dots, tr(keys::Q_EXTRAS_DOT_COMMANDS_LIST), cx))
            .into_any_element()
    }
}
