//! The birthday box's three wheels (day / month / year), mokaGram's
//! birthday picker: five rows a column, the chosen one between two accent
//! lines; the mouse wheel or a click on a row moves the choice.

use super::super::app::QiroApp;
use super::super::chat_theme::accent;
use super::super::dialogs::{BirthdayDialog, ProfileDialog};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

const ROW: f32 = 34.;
/// Rows shown above and below the chosen one.
const SIDE: usize = 2;

/// Which wheel a scroll or click moves.
#[derive(Clone, Copy)]
pub(super) enum Wheel {
    Day,
    Month,
    Year,
}

/// The years the year wheel offers: 1900 to this year, then "no year".
pub(super) fn year_choices(year_now: i32) -> Vec<Option<i32>> {
    (1900..=year_now).map(Some).chain([None]).collect()
}

impl QiroApp {
    /// Moves `wheel` to the row at `index` of its list.
    fn pick_birthday(&mut self, wheel: Wheel, index: usize, cx: &mut Context<Self>) {
        let year_now = qiro::local_time::civil_local(qiro::local_time::now_unix()).year as i32;
        let Some(ProfileDialog::Birthday(dialog)) = &mut self.dialogs.profile_dialog else {
            return;
        };
        match wheel {
            Wheel::Day => dialog.day = (index.min(30) + 1) as u8,
            Wheel::Month => dialog.month = (index.min(11) + 1) as u8,
            Wheel::Year => {
                if let Some(year) = year_choices(year_now).get(index) {
                    dialog.year = *year;
                }
            }
        }
        cx.notify();
    }

    /// One wheel: `labels` with `selected` in the middle row.
    pub(super) fn birthday_wheel(
        &self,
        wheel: Wheel,
        labels: Vec<SharedString>,
        selected: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let count = labels.len();
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;
        let line = || div().absolute().left_0().right_0().h(px(1.)).bg(accent());
        let rows = (0..SIDE * 2 + 1).map(|slot| {
            let index = (selected + slot).checked_sub(SIDE).filter(|i| *i < count);
            let label = index
                .and_then(|i| labels.get(i).cloned())
                .unwrap_or_default();
            let chosen = slot == SIDE;
            div()
                .id(("birthday-wheel-row", slot))
                .h(px(ROW))
                .flex()
                .items_center()
                .justify_center()
                .text_color(if chosen { fg } else { muted })
                .when(chosen, |this| this.font_weight(FontWeight::SEMIBOLD))
                .when(!chosen, |this| {
                    this.opacity(if slot.abs_diff(SIDE) == 1 { 0.7 } else { 0.4 })
                })
                .child(label)
                .when_some(index.filter(|_| !chosen), |this, index| {
                    this.cursor_pointer().on_click(
                        cx.listener(move |this, _, _, cx| this.pick_birthday(wheel, index, cx)),
                    )
                })
        });
        div()
            .relative()
            .flex_1()
            .flex()
            .flex_col()
            .children(rows)
            .child(line().top(px(ROW * SIDE as f32)))
            .child(line().top(px(ROW * (SIDE + 1) as f32)))
            .on_scroll(cx.listener(move |this, event: &ScrollEvent, _, cx| {
                let dy = f32::from(event.delta.pixel_delta(px(ROW)).y);
                // shortcut: one row per event, so a fast trackpad flick moves several rows.
                if dy.abs() < 4. {
                    return;
                }
                let next = if dy < 0. {
                    (selected + 1).min(count.saturating_sub(1))
                } else {
                    selected.saturating_sub(1)
                };
                this.pick_birthday(wheel, next, cx);
            }))
    }

    /// The three wheels side by side, as the dialog's date stands.
    pub(super) fn birthday_wheels(
        &self,
        dialog: &BirthdayDialog,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let year_now = qiro::local_time::civil_local(qiro::local_time::now_unix()).year as i32;
        let days = (1..=31)
            .map(|d| SharedString::from(d.to_string()))
            .collect();
        let months = (1..=12)
            .map(|m| SharedString::from(qiro::local_time::month_name_nominative(m)))
            .collect();
        let years = year_choices(year_now);
        let year_at = years
            .iter()
            .position(|y| *y == dialog.year)
            .unwrap_or(years.len() - 1);
        let years = years
            .into_iter()
            .map(|y| y.map_or(SharedString::from("—"), |y| y.to_string().into()))
            .collect();
        div()
            .flex()
            .gap_2()
            .child(self.birthday_wheel(Wheel::Day, days, usize::from(dialog.day.max(1) - 1), cx))
            .child(self.birthday_wheel(
                Wheel::Month,
                months,
                usize::from(dialog.month.max(1) - 1),
                cx,
            ))
            .child(self.birthday_wheel(Wheel::Year, years, year_at, cx))
    }
}
