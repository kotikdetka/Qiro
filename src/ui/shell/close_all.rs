//! A press on empty space closes everything open over the chats: the box,
//! the boxes and pages under it, Settings, the profile. Escape, Back and ✕
//! stay one step.
#![deny(clippy::indexing_slicing)]

use super::{DialogKind, QiroShell, registry};
use crate::ui::app::QiroApp;
use gpui_kit::{App, Context, Entity, Window};
use qiro::ids::ChatId;

impl QiroApp {
    /// Close the pages and layers over the chats (no kit dialogs: the shell
    /// closes those).
    pub(in crate::ui) fn close_layers(&mut self, cx: &mut Context<Self>) {
        self.close_privacy_layers();
        while self.sessions_layer_open() {
            self.privacy.devices.close_top();
        }
        self.close_profile_modal(cx);
        if self.earn_layer_open() {
            self.close_earn_layer(cx);
        }
        if self.settings.open() {
            self.close_settings();
        }
        cx.notify();
    }
}

impl QiroShell {
    fn open_kinds(app: &Entity<QiroApp>, host: Option<ChatId>, cx: &App) -> Vec<DialogKind> {
        let app = app.read(cx);
        registry()
            .iter()
            .filter(|spec| app.windows.dialog_may_show_in(spec.kind, host) && (spec.is_open)(app))
            .map(|spec| spec.kind)
            .collect()
    }

    /// `kind`'s backdrop was pressed and the box is about to close: once it
    /// has, everything under it goes too. A close that asks first ("Discard
    /// changes?") or refuses leaves the rest as it is.
    pub(super) fn close_all_after(
        app: &Entity<QiroApp>,
        kind: DialogKind,
        host: Option<ChatId>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let under = Self::open_kinds(app, host, cx);
        let app = app.clone();
        // screen-scope: runs once this click's own dispatch is over; the boxes it
        // closes are read afresh then.
        // window-scope: `host` names the window, set around each close.
        window.defer(cx, move |window, cx| {
            let stopped = |cx: &App, closed: DialogKind| {
                Self::open_kinds(&app, host, cx)
                    .iter()
                    .any(|open| *open == closed || !under.contains(open))
            };
            if stopped(cx, kind) {
                return;
            }
            for next in under.iter().filter(|next| **next != kind) {
                if let Some(spec) = registry().iter().find(|spec| spec.kind == *next) {
                    let outer = app.update(cx, |app, _| {
                        let outer = app.windows.scope;
                        app.set_window_scope(host);
                        outer
                    });
                    Self::run_close(spec, &app, window, cx);
                    app.update(cx, |app, _| app.set_window_scope(outer));
                }
                if stopped(cx, *next) {
                    return;
                }
            }
            // Only the main window draws these.
            if host.is_none() {
                app.update(cx, |app, cx| app.close_layers(cx));
            }
        });
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "close_all_tests.rs"]
mod close_all_tests;
