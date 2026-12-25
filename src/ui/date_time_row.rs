//! The date and time of a box (Telegram Desktop `ChooseDateTimeBox`): the
//! day, "at" and the time in one row. The wheel over the day turns it, a
//! click opens the month over the box.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::confirm_boxes::box_button;
use super::drum::wheel_steps;
use super::month_calendar::{EARLIEST, MonthCalendar, WIDTH};
use super::wall_clock::WallClock;
use gpui_kit::component::date_picker::{DatePickerState, DateTime};
use gpui_kit::component::time_field::{HourCycle, TimeField, TimePrecision};
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::local_time::{CivilTime, civil_at, day_label};
use qiro::schedule::parse_picker_stamp;
use qiro::search_filters::YearMonth;
use std::ops::RangeInclusive;
use std::rc::Rc;

const DAY: i64 = 86_400;
/// `scheduleDateWidth`, `scheduleTimeWidth`, `scheduleAtSkip`, and the
/// fields' height.
const DATE_WIDTH: f32 = 136.;
const TIME_WIDTH: f32 = 92.;
const AT_SKIP: f32 = 24.;
const FIELD_HEIGHT: f32 = 28.;
const FIELD_RADIUS: f32 = 10.;
/// Wheel pixels that turn one day.
const DAY_STEP: f32 = 40.;

/// A date and time being chosen, the days it may fall on, and the instant
/// it opened showing, so a time left as it was keeps its own pass of a
/// repeated hour.
#[derive(Clone)]
pub(crate) struct TimePicker {
    pub(crate) state: Entity<DatePickerState>,
    initial: i64,
    first_day: i64,
    last_day: i64,
}

impl TimePicker {
    /// Shows `initial`; any day from Telegram's first month on is allowed.
    pub(crate) fn any_day(initial: i64, window: &mut Window, cx: &mut Context<QiroApp>) -> Self {
        let last = i64::from(i32::MAX).div_euclid(DAY) - 1;
        Self::within(EARLIEST.first_day_number()..=last, initial, window, cx)
    }

    fn within(
        days: RangeInclusive<i64>,
        initial: i64,
        window: &mut Window,
        cx: &mut Context<QiroApp>,
    ) -> Self {
        let value = picker_value(initial, cx);
        let state = cx.new(|cx| {
            let mut state = DatePickerState::new(window, cx)
                .time_precision(TimePrecision::Minute)
                .hour_cycle(HourCycle::H23);
            if let Some(value) = value {
                state.set_date_time(value, window, cx);
            }
            state
        });
        Self {
            state,
            initial,
            first_day: *days.start(),
            last_day: *days.end(),
        }
    }

    /// The local date and time shown.
    fn shown(&self, cx: &App) -> Option<CivilTime> {
        let value = self.state.read(cx).date_time().start()?;
        parse_picker_stamp(&value.strftime(tr(keys::Q_OPS_Y_M_D_H_M)).to_string())
    }

    /// Moves to `day`, kept within the days allowed; the time stays.
    fn set_day(&self, day: i64, window: &mut Window, cx: &mut App) {
        let day = day.max(self.first_day).min(self.last_day);
        let c = civil_at(day * DAY, 0);
        let Ok(date) = format!("{:04}-{:02}-{:02}", c.year, c.month, c.day).parse() else {
            return;
        };
        self.state.update(cx, |state, cx| {
            state.pick_date(calendar::Date::Single(Some(date)), window, cx)
        });
    }

    /// The month over the box; a day closes it.
    pub(super) fn open_calendar(&self, window: &mut Window, cx: &mut App) {
        let Some(shown) = self.shown(cx) else {
            return;
        };
        let month = cx.new(|_| YearMonth {
            year: shown.year,
            month: shown.month,
        });
        let picker = self.clone();
        window.open_dialog(cx, move |dialog, _, cx| {
            let (turned, picked) = (month.clone(), picker.clone());
            let calendar = MonthCalendar {
                id: "date-time-calendar",
                month: *month.read(cx),
                chosen: picker.shown(cx).map(|shown| shown.day_number()),
                marked: Default::default(),
                days: picker.first_day..=picker.last_day,
                on_month: Rc::new(move |to, _, cx| {
                    turned.update(cx, |month, cx| {
                        *month = to;
                        cx.notify();
                    });
                }),
                on_day: Rc::new(move |day, window, cx| {
                    picked.set_day(day, window, cx);
                    window.close_dialog(cx);
                }),
                on_title: None,
                selecting: None,
            };
            dialog
                .overlay(true)
                .w(px(WIDTH))
                .p_0()
                .pb(px(14.))
                .centered()
                .close_button(false)
                .child(calendar)
                .footer(
                    div().px(px(14.)).flex().justify_end().child(
                        box_button("date-time-calendar-close", tr(keys::CANCEL), false)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    ),
                )
        });
    }
}

/// A date and time that opens at `initial` and allows days from today to
/// `max_ahead_secs` ahead.
pub(super) fn new_date_time_picker(
    window: &mut Window,
    cx: &mut Context<QiroApp>,
    initial: i64,
    max_ahead_secs: i64,
) -> TimePicker {
    let clock = WallClock::of(cx);
    let now = clock.now();
    let first = clock.civil(now).day_number();
    let last = clock.civil(now + max_ahead_secs).day_number();
    TimePicker::within(first..=last, initial, window, cx)
}

/// A unix time as the local date and time the kit's state holds, through
/// text: the kit does not re-export jiff.
pub(super) fn picker_value(unix: i64, cx: &App) -> Option<DateTime> {
    let c = WallClock::of(cx).civil(unix);
    let stamp = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:00",
        c.year, c.month, c.day, c.hour, c.minute
    );
    Some(DateTime::Single(Some(stamp.parse().ok()?)))
}

/// The unix time `picker` shows (local zone). `lead` is how far ahead of now
/// its earliest allowed time is, zero when past times are fine: a repeated
/// hour's first showing sooner than that gives way to its second.
pub(super) fn picked_unix(picker: &TimePicker, lead: i64, cx: &App) -> Option<i64> {
    picker
        .shown(cx)
        .map(|civil| WallClock::of(cx).resolve(&civil, picker.initial, lead))
}

#[derive(IntoElement)]
pub(super) struct DateTimeRow {
    picker: TimePicker,
    invalid: bool,
    focused: bool,
}

impl DateTimeRow {
    pub(super) fn new(picker: &TimePicker) -> Self {
        Self {
            picker: picker.clone(),
            invalid: false,
            focused: false,
        }
    }

    /// The time cannot be used: its field says so.
    pub(super) fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// The box opens with the time ready to type.
    pub(super) fn focused(mut self) -> Self {
        self.focused = true;
        self
    }
}

impl RenderOnce for DateTimeRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            picker,
            invalid,
            focused,
        } = self;
        let key = picker.state.entity_id();
        let time = picker.state.read(cx).time_field();
        if focused {
            window.use_keyed_state(("date-time-focus", key), cx, |window, cx| {
                let time = time.clone();
                window.defer(cx, move |window, cx| {
                    let focus = time.read(cx).focus_handle(cx);
                    window.focus(&focus, cx);
                });
            });
        }
        let wheel = window.use_keyed_state(("date-time-wheel", key), cx, |_, _| 0f32);
        let shown = picker.shown(cx);
        let clock = WallClock::of(cx);
        let label = shown
            .as_ref()
            .map(|shown| day_label(shown, &clock.civil(clock.now())))
            .unwrap_or_default();
        let field = cx.theme().secondary;
        let hover = cx.theme().secondary_hover;
        let (turning, opening) = (picker.clone(), picker);
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(AT_SKIP))
            .text_size(px(14.))
            .child(
                div()
                    .id(("date-time-day", key))
                    .debug_selector(|| "date-time-day".into())
                    .flex_none()
                    .w(px(DATE_WIDTH))
                    .h(px(FIELD_HEIGHT))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(FIELD_RADIUS))
                    .bg(field)
                    .hover(move |s| s.bg(hover))
                    .cursor_pointer()
                    .role(Role::Button)
                    .aria_label(label.clone())
                    .tab_index(0)
                    .on_click(move |_, window, cx| opening.open_calendar(window, cx))
                    .on_scroll(move |event, window, cx| {
                        let moved = f32::from(event.delta.pixel_delta(px(DAY_STEP)).y);
                        let steps = wheel.update(cx, |held, _| wheel_steps(held, moved, DAY_STEP));
                        cx.stop_propagation();
                        if let (true, Some(shown)) = (steps != 0, turning.shown(cx)) {
                            // Up is a later day, as in Telegram Desktop.
                            turning.set_day(shown.day_number() - steps.signum() as i64, window, cx);
                        }
                    })
                    .child(label),
            )
            .child(tr(keys::SCHEDULE_AT))
            .child(
                div()
                    .debug_selector(|| "date-time-time".into())
                    .flex_none()
                    .child(
                        TimeField::new(&time)
                            .invalid(invalid)
                            .w(px(TIME_WIDTH))
                            .h(px(FIELD_HEIGHT))
                            .justify_center()
                            .rounded(px(FIELD_RADIUS))
                            .bg(field)
                            .border_color(if invalid {
                                cx.theme().danger
                            } else {
                                gpui_kit::transparent_black()
                            }),
                    ),
            )
    }
}

#[cfg(test)]
#[path = "date_time_row_tests.rs"]
mod tests;
