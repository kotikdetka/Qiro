//! "Qiro Settings" → Privacy → Ghost: its switches, its schedule and the
//! chats read as usual (`qiro::extras::GhostPrefs`).

use super::super::QiroApp;
use super::super::settings_window::rows::{
    group, group_with_reset, stepper_row, switch_row, switch_row_with_default,
};
use super::noted;
use gpui_kit::*;
use qiro::extras::{GhostPrefs, ghost_clock, ghost_step};
use qiro::lang::{Key, keys, tr};

/// The schedule's hours move in half-hour steps.
// shortcut: half-hour steps instead of a typed time, upgrade to a time field if asked.
const STEP_MINUTES: i32 = 30;

type Set = fn(&mut GhostPrefs, bool);

/// The switches of Ghost's main card and of its schedule's parts, for
/// their «Сбросить».
const GHOST_MAIN: &[Set] = &[
    |g, on| g.enabled = on,
    |g, on| g.read = on,
    |g, on| g.online = on,
    |g, on| g.typing = on,
    |g, on| g.stories = on,
];
const GHOST_PARTS: &[Set] = &[
    |g, on| g.schedule.read = on,
    |g, on| g.schedule.online = on,
    |g, on| g.schedule.typing = on,
    |g, on| g.schedule.stories = on,
];

impl QiroApp {
    fn ghost_switch(
        &self,
        id: &'static str,
        title: Key,
        about: Option<Key>,
        value: bool,
        set: Set,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // The default is the value whose setting leaves `GhostPrefs::default` as it is.
        let defaults = GhostPrefs::default();
        let mut on = defaults.clone();
        set(&mut on, true);
        switch_row_with_default(
            id,
            tr(title),
            about.map(tr),
            value,
            Some(on == defaults),
            cx.listener(move |this, &on, _, cx| this.set_chat_prefs(cx, |c| set(&mut c.ghost, on))),
            cx,
        )
    }

    /// Ghost's cards, each with its note.
    pub(super) fn ghost_cards(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let ghost = self.chat_prefs.ghost.clone();
        let mut main = vec![self.ghost_switch(
            "extras-ghost",
            keys::Q_EXTRAS_GHOST,
            Some(keys::Q_EXTRAS_GHOST_ABOUT),
            ghost.enabled,
            |g, on| g.enabled = on,
            cx,
        )];
        if ghost.enabled {
            main.extend([
                self.ghost_switch(
                    "extras-ghost-read",
                    keys::Q_EXTRAS_GHOST_READ,
                    Some(keys::Q_EXTRAS_GHOST_READ_ABOUT),
                    ghost.read,
                    |g, on| g.read = on,
                    cx,
                ),
                self.ghost_switch(
                    "extras-ghost-online",
                    keys::Q_EXTRAS_GHOST_ONLINE,
                    Some(keys::Q_EXTRAS_GHOST_ONLINE_ABOUT),
                    ghost.online,
                    |g, on| g.online = on,
                    cx,
                ),
                self.ghost_switch(
                    "extras-ghost-typing",
                    keys::Q_EXTRAS_GHOST_TYPING,
                    Some(keys::Q_EXTRAS_GHOST_TYPING_ABOUT),
                    ghost.typing,
                    |g, on| g.typing = on,
                    cx,
                ),
                self.ghost_switch(
                    "extras-ghost-stories",
                    keys::Q_EXTRAS_GHOST_STORIES,
                    Some(keys::Q_EXTRAS_GHOST_STORIES_ABOUT),
                    ghost.stories,
                    |g, on| g.stories = on,
                    cx,
                ),
            ]);
        }
        let s = ghost.schedule;
        let mut schedule = vec![self.ghost_switch(
            "extras-ghost-schedule",
            keys::Q_EXTRAS_GHOST_SCHEDULE,
            Some(keys::Q_EXTRAS_GHOST_SCHEDULE_ABOUT),
            s.on,
            |g, on| g.schedule.on = on,
            cx,
        )];
        if s.on {
            schedule.extend([
                stepper_row(
                    "extras-ghost-from",
                    tr(keys::Q_EXTRAS_GHOST_SCHEDULE_FROM),
                    ghost_clock(s.from),
                    cx.listener(|this, &delta: &i32, _, cx| {
                        this.set_chat_prefs(cx, |c| {
                            c.ghost.schedule.from =
                                ghost_step(c.ghost.schedule.from, delta * STEP_MINUTES)
                        })
                    }),
                    cx,
                ),
                stepper_row(
                    "extras-ghost-to",
                    tr(keys::Q_EXTRAS_GHOST_SCHEDULE_TO),
                    ghost_clock(s.to),
                    cx.listener(|this, &delta: &i32, _, cx| {
                        this.set_chat_prefs(cx, |c| {
                            c.ghost.schedule.to =
                                ghost_step(c.ghost.schedule.to, delta * STEP_MINUTES)
                        })
                    }),
                    cx,
                ),
            ]);
        }
        let mut cards = vec![
            noted(
                group_with_reset(
                    "extras-reset-ghost",
                    tr(keys::Q_EXTRAS_GHOST),
                    main,
                    super::reset_fields(&ghost, &GhostPrefs::default(), GHOST_MAIN).map(|to| {
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            let to = to.clone();
                            this.set_chat_prefs(cx, |c| c.ghost = to)
                        })
                    }),
                    cx,
                )
                .into_any_element(),
                tr(keys::Q_EXTRAS_GHOST_NOTE),
                cx,
            ),
            noted(
                group(Some(tr(keys::Q_EXTRAS_GHOST_SCHEDULE)), schedule).into_any_element(),
                tr(keys::Q_EXTRAS_GHOST_SCHEDULE_NOTE),
                cx,
            ),
        ];
        if s.on {
            let parts = vec![
                self.ghost_switch(
                    "extras-ghost-sched-read",
                    keys::Q_EXTRAS_GHOST_READ,
                    None,
                    s.read,
                    |g, on| g.schedule.read = on,
                    cx,
                ),
                self.ghost_switch(
                    "extras-ghost-sched-online",
                    keys::Q_EXTRAS_GHOST_ONLINE,
                    None,
                    s.online,
                    |g, on| g.schedule.online = on,
                    cx,
                ),
                self.ghost_switch(
                    "extras-ghost-sched-typing",
                    keys::Q_EXTRAS_GHOST_TYPING,
                    None,
                    s.typing,
                    |g, on| g.schedule.typing = on,
                    cx,
                ),
                self.ghost_switch(
                    "extras-ghost-sched-stories",
                    keys::Q_EXTRAS_GHOST_STORIES,
                    None,
                    s.stories,
                    |g, on| g.schedule.stories = on,
                    cx,
                ),
            ];
            cards.push(
                group_with_reset(
                    "extras-reset-ghost-parts",
                    tr(keys::Q_EXTRAS_GHOST_SCHEDULE_PARTS),
                    parts,
                    super::reset_fields(&ghost, &GhostPrefs::default(), GHOST_PARTS).map(|to| {
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            let to = to.clone();
                            this.set_chat_prefs(cx, |c| c.ghost = to)
                        })
                    }),
                    cx,
                )
                .into_any_element(),
            );
        }
        if ghost.may_hide_read() {
            // Each exception is a switch that is on; turning it off drops it.
            let rows: Vec<AnyElement> = ghost
                .read_chats
                .iter()
                .map(|&chat_id| {
                    let title = self
                        .session()
                        .and_then(|s| s.chats.get(&chat_id).map(|c| c.title.clone()))
                        .unwrap_or_else(|| chat_id.to_string());
                    switch_row(
                        SharedString::from(format!("extras-ghost-chat-{chat_id}")),
                        title,
                        None,
                        true,
                        cx.listener(move |this, _, _, cx| {
                            this.set_chat_prefs(cx, |c| c.ghost.toggle_read_chat(chat_id))
                        }),
                        cx,
                    )
                })
                .collect();
            let card = if rows.is_empty() {
                div().into_any_element()
            } else {
                group(None, rows).into_any_element()
            };
            cards.push(noted(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(super::super::settings_window::rows::section_heading(
                        tr(keys::Q_EXTRAS_GHOST_READ_CHATS),
                        cx,
                    ))
                    .child(card)
                    .into_any_element(),
                tr(keys::Q_EXTRAS_GHOST_READ_CHATS_NOTE),
                cx,
            ));
        }
        cards
    }
}
