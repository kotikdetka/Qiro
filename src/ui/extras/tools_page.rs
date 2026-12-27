//! "Qiro Settings" → Tools (mokaGram «Инструменты»): the data-centre ping
//! (`qiro::dc_ping`).

use super::super::settings_window::rows::{CARD_GAP, group, link_row};
use crate::ui::QiroApp;
use gpui_kit::*;
use qiro::dc_ping::{City, DATACENTERS};
use qiro::lang::{keys, tr};

/// One DC's row: the connect under way holds its task, so starting over
/// (or leaving) drops it and a late answer has nowhere to land.
#[derive(Default)]
pub(in crate::ui) enum DcPing {
    #[default]
    NotRun,
    Measuring {
        _task: Task<()>,
    },
    Answered(u32),
    NoAnswer,
}

impl QiroApp {
    pub(in crate::ui) fn ping_datacenters(&mut self, cx: &mut Context<Self>) {
        for (ix, (_, _, ip)) in DATACENTERS.into_iter().enumerate() {
            let task = self.spawn_screen(cx, async move |this, cx| {
                let ms = cx
                    .background_spawn(async move { qiro::dc_ping::measure(ip) })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if let Some(row) = this.settings.dc_ping.get_mut(ix) {
                        *row = ms.map_or(DcPing::NoAnswer, DcPing::Answered);
                    }
                    cx.notify();
                });
            });
            if let Some(row) = self.settings.dc_ping.get_mut(ix) {
                *row = DcPing::Measuring { _task: task };
            }
        }
        cx.notify();
    }

    pub(in crate::ui) fn extras_tools_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut rows: Vec<AnyElement> = DATACENTERS
            .iter()
            .zip(self.settings.dc_ping.iter())
            .map(|((dc, city, _), row)| {
                let city = tr(match city {
                    City::Miami => keys::Q_EXTRAS_DC_MIAMI,
                    City::Amsterdam => keys::Q_EXTRAS_DC_AMSTERDAM,
                    City::Singapore => keys::Q_EXTRAS_DC_SINGAPORE,
                });
                let value: SharedString = match row {
                    DcPing::NotRun | DcPing::Measuring { .. } => "…".into(),
                    DcPing::Answered(ms) => format!("{ms} {}", tr(keys::Q_EXTRAS_PING_MS)).into(),
                    DcPing::NoAnswer => tr(keys::Q_EXTRAS_PING_NO_ANSWER).into(),
                };
                link_row(
                    ("extras-dc", *dc as usize),
                    format!("DC{dc} · {city}"),
                    Some(value),
                    |_, _, _| {},
                    cx,
                )
                .into_any_element()
            })
            .collect();
        rows.push(
            link_row(
                "extras-dc-again",
                tr(keys::Q_EXTRAS_PING_AGAIN),
                None,
                cx.listener(|this, _, _, cx| this.ping_datacenters(cx)),
                cx,
            )
            .into_any_element(),
        );
        let devtools = self.pref_switch(
            "extras-mini-app-devtools",
            keys::Q_EXTRAS_DEVTOOLS,
            Some(keys::Q_EXTRAS_DEVTOOLS_ABOUT),
            self.chat_prefs.mini_app_devtools,
            |c, on| c.mini_app_devtools = on,
            cx,
        );
        let devtools = self.pref_group(
            "extras-reset-devtools",
            keys::EDIT_PRIVACY_MINIAPPS,
            vec![devtools],
            &[|c, on| c.mini_app_devtools = on],
            cx,
        );
        div()
            .flex()
            .flex_col()
            .gap(px(CARD_GAP))
            .child(super::noted(
                group(Some(tr(keys::Q_EXTRAS_PING_TITLE)), rows).into_any_element(),
                tr(keys::Q_EXTRAS_PING_NOTE),
                cx,
            ))
            .child(devtools)
            .into_any_element()
    }
}
