//! "Qiro Settings" → Streamer mode (mokaGram «Режим стримера»): one main
//! switch, then what it hides (`qiro::streamer`).

use super::super::settings_window::rows::CARD_GAP;
use super::PrefSet;
use crate::ui::QiroApp;
use gpui_kit::*;
use qiro::lang::{keys, tr};

const MAIN: &[PrefSet] = &[|c, on| c.streamer.enabled = on];
const HIDDEN: &[PrefSet] = &[
    |c, on| c.streamer.phone = on,
    |c, on| c.streamer.username = on,
    |c, on| c.streamer.name = on,
    |c, on| c.streamer.notify = on,
    |c, on| c.streamer.capture = on,
];

impl QiroApp {
    pub(in crate::ui) fn extras_streamer_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let prefs = self.chat_prefs.streamer;
        let main = vec![self.pref_switch(
            "extras-streamer-on",
            keys::Q_EXTRAS_STREAMER_ON,
            None,
            prefs.enabled,
            |c, on| c.streamer.enabled = on,
            cx,
        )];
        let main = self.pref_group(
            "extras-reset-streamer",
            keys::Q_EXTRAS_STREAMER,
            main,
            MAIN,
            cx,
        );
        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(CARD_GAP))
            .child(super::noted(main, tr(keys::Q_EXTRAS_STREAMER_ABOUT), cx));
        if prefs.enabled {
            let rows = [
                (
                    "extras-streamer-phone",
                    keys::SETTINGS_PHONE_LABEL,
                    prefs.phone,
                ),
                (
                    "extras-streamer-username",
                    keys::SETTINGS_USERNAME_LABEL,
                    prefs.username,
                ),
                (
                    "extras-streamer-name",
                    keys::SETTINGS_NAME_LABEL,
                    prefs.name,
                ),
                (
                    "extras-streamer-notify",
                    keys::Q_EXTRAS_STREAMER_NOTIFY,
                    prefs.notify,
                ),
                (
                    "extras-streamer-capture",
                    keys::Q_EXTRAS_STREAMER_CAPTURE,
                    prefs.capture,
                ),
            ];
            let hidden = rows
                .into_iter()
                .zip(HIDDEN)
                .map(|((id, title, value), set)| self.pref_switch(id, title, None, value, *set, cx))
                .collect();
            page = page.child(self.pref_group(
                "extras-reset-streamer-hide",
                keys::Q_EXTRAS_STREAMER_HIDE,
                hidden,
                HIDDEN,
                cx,
            ));
        }
        page.into_any_element()
    }
}
