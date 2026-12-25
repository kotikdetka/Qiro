//! "Jump to date": the calendar box opened from the history's date pill and
//! the in-chat search bar (tdesktop `Ui::CalendarBox`). A media tab in the
//! search highlights the days that have such messages
//! (`getChatMessageCalendar`); any day can be picked — the jump lands on
//! that day's first message (`getChatMessageByDate`).
#![deny(clippy::indexing_slicing)]

use super::QiroApp;
use super::month_calendar::{self, MonthCalendar};
use super::{DialogKind, QiroShell};
use crate::ui::status_note::StatusNote;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr, tr_with};
use qiro::local_time::now_unix;
use qiro::search_filters::{SearchMediaKind, YearMonth, local_day_number};
use qiro::state::{CalendarPage, HistoryCalendar};
use std::cell::Cell;
use std::rc::Rc;

impl QiroApp {
    pub(super) fn open_jump_date_ui(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            if live.driver.open_history_calendar().is_err() {
                self.set_note(StatusNote::silent(tr(keys::Q_MISC_OPEN_A_CHAT_TO_JUMP)));
            }
        } else if let Some(session) = self.demo_session.as_mut() {
            session.open_history_calendar(now_unix());
        }
        cx.notify();
    }

    pub(super) fn close_jump_date_ui(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            live.driver.close_history_calendar();
        } else if let Some(session) = self.demo_session.as_mut() {
            session.close_history_calendar();
        }
        cx.notify();
    }

    fn jump_date_month(&mut self, month: YearMonth, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            let _ = live.driver.show_calendar_month(month);
        } else if let Some(calendar) = self
            .demo_session
            .as_mut()
            .and_then(|s| s.search.history_calendar.as_mut())
        {
            calendar.show_month(month);
        }
        cx.notify();
    }

    fn jump_date_page(&mut self, page: CalendarPage, cx: &mut Context<Self>) {
        if let Some(calendar) = self
            .session_mut()
            .and_then(|s| s.search.history_calendar.as_mut())
        {
            calendar.page = page;
        }
        cx.notify();
    }

    fn jump_date_pick(&mut self, day: i64, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            // `Ok(None)`: the jump was refused locally (nothing sent), so
            // there is nothing to say "Jumping" about.
            let note = match live.driver.jump_to_date(day) {
                Ok(Some(_)) => Some(StatusNote::silent(tr(keys::Q_MISC_JUMPING_TO_DATE))),
                Ok(None) => None,
                Err(_) => Some(StatusNote::error(tr(keys::Q_MISC_COULD_NOT_JUMP_TO_THAT))),
            };
            if let Some(note) = note {
                self.screen
                    .connection
                    .set_note_for(&self.screen.windows, note);
            }
        } else if let Some(session) = self.demo_session.as_mut() {
            session.close_history_calendar();
        }
        cx.notify();
    }

    pub(crate) fn build_jump_date_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::JumpToDate, |this, _, cx| {
                this.close_jump_date_ui(cx);
            });
        app.update(cx, |this, cx| {
            let body = Rc::new(Cell::new(Some(this.jump_date_body(cx))));
            dialog
                .overlay(true)
                .close_button(false)
                .w(px(month_calendar::WIDTH))
                .p_0()
                .content(move |content, _, _| {
                    let body = body.take().unwrap_or_else(|| div().into_any_element());
                    content.child(body)
                })
                .on_close(on_close)
        })
    }

    pub(super) fn jump_date_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(calendar) = self
            .session()
            .and_then(|s| s.search.history_calendar.clone())
        else {
            return div().into_any_element();
        };
        match calendar.page {
            CalendarPage::Days => self.jump_date_days(&calendar, cx),
            CalendarPage::Choose(month) => self.jump_date_drums(month, cx),
        }
    }

    fn jump_date_days(&self, calendar: &HistoryCalendar, cx: &mut Context<Self>) -> AnyElement {
        let hint = if calendar.is_loading() {
            Some(tr(keys::Q_MISC_LOADING_DAYS).to_string())
        } else if calendar.media == SearchMediaKind::All {
            None
        } else {
            Some(tr_with(
                keys::Q_MISC_DAYS_WITH_ARE_HIGHLIGHTED,
                &[("to_lowercase", &calendar.media.label().to_lowercase())],
            ))
        };
        let note = self
            .session()
            .and_then(|s| s.search.date_jump_note(s.view_in_place()))
            .or(hint);
        let app = cx.entity().downgrade();
        let (by_day, by_title) = (app.clone(), app.clone());
        let days = MonthCalendar {
            id: "jump-date",
            month: calendar.month,
            chosen: Some(local_day_number(now_unix())),
            marked: calendar.days.keys().copied().collect(),
            days: super::month_calendar::past_days(),
            on_month: Rc::new(move |month, _, cx| {
                let _ = app.update(cx, |this, cx| this.jump_date_month(month, cx));
            }),
            on_day: Rc::new(move |day, _, cx| {
                let _ = by_day.update(cx, |this, cx| this.jump_date_pick(day, cx));
            }),
            on_title: Some(Rc::new(move |month, _, cx| {
                let page = CalendarPage::Choose(month);
                let _ = by_title.update(cx, |this, cx| this.jump_date_page(page, cx));
            })),
        };
        div()
            .id("jump-date-days")
            .role(Role::Group)
            .aria_label(tr(keys::Q_MISC_JUMP_TO_DATE))
            .pt(px(4.))
            .flex()
            .flex_col()
            .child(days)
            .children(note.map(|note| {
                div()
                    .px(px(28.))
                    .pt(px(8.))
                    .text_size(px(13.))
                    .text_color(cx.theme().muted_foreground)
                    .child(note)
            }))
            .child(
                buttons().child(
                    Button::new("jump-date-close")
                        .label(tr(keys::CLOSE))
                        .ghost()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.close_jump_date_ui(cx);
                            this.close_kit_dialog_if_done(DialogKind::JumpToDate, window, cx);
                        })),
                ),
            )
            .into_any_element()
    }

    fn jump_date_drums(&self, month: YearMonth, cx: &mut Context<Self>) -> AnyElement {
        let app = cx.entity().downgrade();
        let turn = Rc::new(move |month, _: &mut Window, cx: &mut App| {
            let page = CalendarPage::Choose(month);
            let _ = app.update(cx, |this, cx| this.jump_date_page(page, cx));
        });
        div()
            .pt(px(20.))
            .flex()
            .flex_col()
            .child(month_calendar::month_drums(month, turn))
            .child(
                buttons()
                    .child(
                        Button::new("jump-date-cancel")
                            .label(tr(keys::CANCEL))
                            .ghost()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.jump_date_page(CalendarPage::Days, cx);
                            })),
                    )
                    .child(
                        Button::new("jump-date-show")
                            .label(tr(keys::Q_MISC_SHOW))
                            .ghost()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.jump_date_month(month, cx);
                            })),
                    ),
            )
            .into_any_element()
    }
}

/// The row of buttons under the box.
fn buttons() -> Div {
    div()
        .px(px(14.))
        .py(px(12.))
        .flex()
        .justify_end()
        .gap(px(8.))
}

crate::ui::shell::register_dialogs! {
    /// Find in history: the "Jump to date" calendar box.
    JumpToDate => DialogSpec::new(
        // Slice parity:platform-shortcuts-reference: informational, lowest
        // priority.
        7100,
        |app| app.session().is_some_and(|s| s.search.history_calendar.is_some()),
        QiroApp::build_jump_date_dialog,
    )
    .close(|app, _, cx| app.close_jump_date_ui(cx)),
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "jump_date_tests.rs"]
mod tests;
