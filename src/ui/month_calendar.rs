//! The calendar of the date boxes (tdesktop `Ui::CalendarBox`): the month's
//! name with its arrows, the weekdays, and six weeks of days that slide when
//! the month changes. The month's name can open two drums, month and year
//! (`FillMonthYearPicker`).
#![deny(clippy::indexing_slicing)]

use super::drum::{Drum, glide};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr, tr_with};
use qiro::local_time::{civil_at, month_name_nominative, now_unix, short_weekday_name};
use qiro::search_filters::{YearMonth, local_day_number};
use std::collections::HashSet;
use std::ops::RangeInclusive;
use std::rc::Rc;
use std::time::Duration;

/// Telegram launched on 2013-08-14; nothing is older.
pub(super) const EARLIEST: YearMonth = YearMonth {
    year: 2013,
    month: 8,
};

/// `defaultCalendarSizes`.
pub(super) const WIDTH: f32 = 364.;
const SIDE: f32 = 14.;
const CELL_WIDTH: f32 = 48.;
const CELL_HEIGHT: f32 = 40.;
const DAY_CIRCLE: f32 = 34.;
const TITLE_HEIGHT: f32 = 48.;
const WEEKS: i64 = 6;
/// How long the days take to slide to another month.
const SLIDE: Duration = Duration::from_millis(200);

pub(super) type OnMonth = Rc<dyn Fn(YearMonth, &mut Window, &mut App)>;
/// A day pressed, or come over with the button held.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum DayTouch {
    Press { shift: bool },
    Drag,
}
pub(super) type OnTouch = Rc<dyn Fn(i64, DayTouch, &mut Window, &mut App)>;

/// Days are being chosen: the box takes presses and drags, not clicks.
pub(super) struct Selecting {
    /// Instead of the month's name.
    pub title: String,
    /// The first and the last chosen day.
    pub days: Option<(i64, i64)>,
    pub on_touch: OnTouch,
}

pub(super) type OnDay = Rc<dyn Fn(i64, &mut Window, &mut App)>;

/// The seven weekday column headers: the pack's abbreviated names, never a
/// byte slice of the full name (Cyrillic short names are two letters, not one).
pub(super) fn weekday_headers() -> [&'static str; 7] {
    [0, 1, 2, 3, 4, 5, 6].map(short_weekday_name)
}

/// The Monday-first week a day falls in, counted from 1970.
fn week_of(day: i64) -> i64 {
    (day + 3).div_euclid(7)
}

/// `month` kept between `first` and `last`.
fn clamped(month: YearMonth, (first, last): (YearMonth, YearMonth)) -> YearMonth {
    month.max(first).min(last)
}

/// The month `day` falls in.
fn month_of(day: i64) -> YearMonth {
    let civil = civil_at(day * 86_400, 0);
    YearMonth {
        year: civil.year,
        month: civil.month,
    }
}

/// Every day of the past there are messages for.
pub(super) fn past_days() -> RangeInclusive<i64> {
    EARLIEST.first_day_number()..=local_day_number(now_unix())
}

/// The months the first drum offers for `year`, first and count.
fn months_of(year: i64, last: YearMonth) -> (u8, usize) {
    let first = if year == EARLIEST.year {
        EARLIEST.month
    } else {
        1
    };
    let end = if year == last.year { last.month } else { 12 };
    (first, usize::from(end.saturating_sub(first)) + 1)
}

#[derive(IntoElement)]
pub(super) struct MonthCalendar {
    pub id: &'static str,
    pub month: YearMonth,
    /// The day in the filled circle.
    pub chosen: Option<i64>,
    /// Days that stand out: they have messages of the kind searched for.
    pub marked: HashSet<i64>,
    /// The days that can be picked; its months are the ones to turn to.
    pub days: RangeInclusive<i64>,
    pub on_month: OnMonth,
    pub on_day: OnDay,
    /// The month's name opens the drums, where the box has a page for them.
    pub on_title: Option<OnMonth>,
    pub selecting: Option<Selecting>,
}

impl MonthCalendar {
    fn header(&self, (first, last): (YearMonth, YearMonth), cx: &App) -> Div {
        let month = self.month;
        let name = match &self.selecting {
            Some(selecting) => selecting.title.clone(),
            None => month.title(),
        };
        let title = div()
            .id((self.id, 0usize))
            .h(px(36.))
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded_full()
            .text_size(px(16.))
            .font_semibold()
            .role(Role::Heading)
            .aria_label(name.clone())
            .when_some(self.on_title.clone(), |this, open| {
                let hover = cx.theme().secondary_hover;
                let mark = cx.theme().muted_foreground;
                this.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, (), window, _| {
                            let mut path = PathBuilder::fill();
                            path.move_to(bounds.origin);
                            path.line_to(point(bounds.right(), bounds.center().y));
                            path.line_to(bounds.bottom_left());
                            path.close();
                            if let Ok(path) = path.build() {
                                window.paint_path(path, mark);
                            }
                        },
                    )
                    .w(px(5.))
                    .h(px(8.)),
                )
                .role(Role::Button)
                .tab_index(0)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(move |_, window, cx| open(month, window, cx))
            })
            .child(name);
        let arrow = |part: usize, icon, name: &'static str, to: YearMonth, open: bool| {
            let go = self.on_month.clone();
            Button::new((self.id, part))
                .icon(icon)
                .ghost()
                .size(px(44.))
                .rounded_full()
                .disabled(!open)
                .tooltip(name)
                .accessibility_label(name)
                .on_click(move |_, window, cx| go(to, window, cx))
        };
        div()
            .h(px(TITLE_HEIGHT))
            .pl(px(SIDE - 2.))
            .pr(px(SIDE + 2.))
            .flex()
            .items_center()
            .child(title)
            .child(div().flex_1())
            .child(arrow(
                1,
                gpui_kit::assets::IconName::ChevronUp,
                tr(keys::Q_MISC_PREVIOUS_MONTH),
                month.prev(),
                month > first,
            ))
            .child(arrow(
                2,
                gpui_kit::assets::IconName::ChevronDown,
                tr(keys::Q_MISC_NEXT_MONTH),
                month.next(),
                month < last,
            ))
    }

    /// The band behind the chosen days of the week starting on `monday`.
    fn band(&self, monday: i64, cx: &App) -> Option<Div> {
        let (first, last) = self.selecting.as_ref()?.days?;
        let (from, to) = (first.max(monday), last.min(monday + 6));
        (from <= to).then(|| {
            div()
                .absolute()
                .left(px((from - monday) as f32 * CELL_WIDTH
                    + (CELL_WIDTH - DAY_CIRCLE) / 2.
                    - 1.))
                .top(px((CELL_HEIGHT - DAY_CIRCLE) / 2. - 1.))
                .w(px((to - from) as f32 * CELL_WIDTH + DAY_CIRCLE + 2.))
                .h(px(DAY_CIRCLE + 2.))
                .rounded_full()
                .bg(cx.theme().primary)
        })
    }

    fn day(
        &self,
        day: i64,
        (first, last): (YearMonth, YearMonth),
        held: &Entity<bool>,
        cx: &App,
    ) -> AnyElement {
        let slot = div()
            .w(px(CELL_WIDTH))
            .h(px(CELL_HEIGHT))
            .flex()
            .items_center()
            .justify_center();
        // Nothing is drawn outside the months there are.
        if day < first.first_day_number() || day >= last.next().first_day_number() {
            return slot.into_any_element();
        }
        let theme = cx.theme();
        let number = civil_at(day * 86_400, 0).day.to_string();
        let marked = self.marked.contains(&day);
        let selected = self
            .selecting
            .as_ref()
            .and_then(|selecting| selecting.days)
            .is_some_and(|(first, last)| (first..=last).contains(&day));
        // Among the days being chosen, today is a day like the others.
        let circled = self.selecting.is_none() && self.chosen == Some(day);
        let chosen = circled || selected;
        let closed = !self.days.contains(&day);
        let shown =
            (self.month.first_day_number()..self.month.next().first_day_number()).contains(&day);
        let color = if chosen {
            theme.primary_foreground
        } else if closed || !shown {
            theme.muted_foreground
        } else if marked {
            theme.primary
        } else {
            theme.foreground
        };
        let label = if marked {
            tr_with(keys::Q_MISC_HAS_MESSAGES, &[("day", &number)])
        } else {
            number.clone()
        };
        let hover = theme.secondary_hover;
        let pick = self.on_day.clone();
        let touch = self
            .selecting
            .as_ref()
            .filter(|_| !closed)
            .map(|selecting| selecting.on_touch.clone());
        let by_key = touch.clone();
        slot.when_some(touch, |this, touch| {
            let (dragged, held, pressed) = (touch.clone(), held.clone(), held.clone());
            this.on_mouse_down(MouseButton::Left, move |event, window, cx| {
                pressed.update(cx, |held, _| *held = true);
                let shift = event.modifiers.shift;
                touch(day, DayTouch::Press { shift }, window, cx);
            })
            .on_mouse_move(move |event, window, cx| {
                if event.dragging() && *held.read(cx) {
                    dragged(day, DayTouch::Drag, window, cx);
                }
            })
        })
        .child(
            div()
                .id(("calendar-day", day.unsigned_abs()))
                .size(px(DAY_CIRCLE))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .text_size(px(14.))
                .text_color(color)
                .role(Role::Button)
                .aria_label(label)
                .aria_selected(chosen)
                .when(marked && !chosen, |this| {
                    this.bg(theme.primary.opacity(0.16)).font_semibold()
                })
                .when(circled, |this| this.bg(theme.primary))
                .when(chosen, |this| this.font_semibold())
                .when(!closed, |this| {
                    this.cursor_pointer()
                        .tab_index(0)
                        .when(!chosen, |this| this.hover(move |s| s.bg(hover)))
                        .on_click(move |event, window, cx| match &by_key {
                            // The mouse chose it when it went down.
                            Some(touch) if event.is_keyboard() => {
                                touch(day, DayTouch::Press { shift: false }, window, cx);
                            }
                            Some(_) => {}
                            None => pick(day, window, cx),
                        })
                })
                .child(number),
        )
        .into_any_element()
    }
}

impl RenderOnce for MonthCalendar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let months = (month_of(*self.days.start()), month_of(*self.days.end()));
        let month = self.month;
        let first_week = week_of(month.first_day_number());
        // Weeks since the first month there is: small enough for `f32`.
        let base = week_of(EARLIEST.first_day_number());
        let held = window.use_keyed_state((self.id, 6usize), cx, |_, _| false);
        let at = glide(self.id, (first_week - base) as f32, SLIDE, window, cx);
        let top = at.floor();
        let mut weeks = div()
            .absolute()
            .left(px(SIDE))
            .top(px((top - at) * CELL_HEIGHT))
            .flex()
            .flex_col();
        for week in 0..=WEEKS {
            let monday = (base + top as i64 + week) * 7 - 3;
            weeks = weeks.child(
                div()
                    .relative()
                    .flex()
                    .children(self.band(monday, cx))
                    .children((monday..monday + 7).map(|day| self.day(day, months, &held, cx))),
            );
        }
        let mut weekdays = div().px(px(SIDE)).h(px(40.)).flex().items_center();
        for label in weekday_headers() {
            weekdays = weekdays.child(
                div()
                    .w(px(CELL_WIDTH))
                    .text_center()
                    .text_size(px(13.))
                    .text_color(cx.theme().muted_foreground)
                    .child(label),
            );
        }
        // The keyboard starts on the calendar, not on one of its buttons.
        let focus = window.use_keyed_state((self.id, 3usize), cx, |window, cx| {
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            focus
        });
        let focus = focus.read(cx).clone();
        let wheel = window.use_keyed_state((self.id, 4usize), cx, |_, _| 0f32);
        let (by_key, by_wheel) = (self.on_month.clone(), self.on_month.clone());
        div()
            .id(self.id)
            .w(px(WIDTH))
            .flex()
            .flex_col()
            .track_focus(&focus)
            // A press that began off the days never drags a range.
            .capture_any_mouse_down(move |_, _, cx| held.update(cx, |held, _| *held = false))
            .on_key_down(move |event, window, cx| {
                let to = match event.keystroke.key.as_str() {
                    "home" => months.0,
                    "end" => months.1,
                    "left" | "up" | "pageup" => month.prev(),
                    "right" | "down" | "pagedown" => month.next(),
                    _ => return,
                };
                cx.stop_propagation();
                by_key(clamped(to, months), window, cx);
            })
            .child(self.header(months, cx))
            .child(weekdays)
            .child(
                div()
                    .id((self.id, 5usize))
                    .relative()
                    .h(px(CELL_HEIGHT * WEEKS as f32))
                    .overflow_hidden()
                    .on_scroll(move |event, window, cx| {
                        let moved = f32::from(event.delta.pixel_delta(px(CELL_HEIGHT)).y);
                        let step = wheel.update(cx, |wheel, _| {
                            let step = super::drum::wheel_steps(wheel, moved, CELL_HEIGHT * 2.);
                            step.signum()
                        });
                        cx.stop_propagation();
                        match step {
                            0 => {}
                            step if step < 0 => by_wheel(clamped(month.prev(), months), window, cx),
                            _ => by_wheel(clamped(month.next(), months), window, cx),
                        }
                    })
                    .child(weeks),
            )
    }
}

/// The two drums, month and year, on `month`; turning either reports the
/// month they show.
pub(super) fn month_drums(month: YearMonth, on_month: OnMonth) -> impl IntoElement {
    let last = YearMonth::of(now_unix());
    let (first, count) = months_of(month.year, last);
    let years = usize::try_from(last.year - EARLIEST.year).unwrap_or(0) + 1;
    let by_month = on_month.clone();
    div()
        .flex()
        .px(px(24.))
        .child(Drum {
            id: "calendar-month-drum",
            chosen: usize::from(month.month.saturating_sub(first)),
            count,
            label: Rc::new(move |row| {
                month_name_nominative(first.saturating_add(row as u8)).to_string()
            }),
            on_pick: Rc::new(move |row, window, cx| {
                let month = YearMonth {
                    month: first.saturating_add(row as u8),
                    ..month
                };
                by_month(month, window, cx);
            }),
        })
        .child(Drum {
            id: "calendar-year-drum",
            chosen: usize::try_from(month.year - EARLIEST.year).unwrap_or(0),
            count: years,
            label: Rc::new(|row| (EARLIEST.year + row as i64).to_string()),
            on_pick: Rc::new(move |row, window, cx| {
                let year = EARLIEST.year + row as i64;
                on_month(
                    clamped(YearMonth { year, ..month }, (EARLIEST, last)),
                    window,
                    cx,
                );
            }),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    // `gpui_kit::*` carries gpui's own `test` macro; keep Rust's.
    use std::prelude::v1::test;

    #[test]
    fn weeks_start_on_monday() {
        // 1970-01-01 was a Thursday; Monday the 5th starts the next week.
        assert_eq!(week_of(0), 0);
        assert_eq!(week_of(-3), 0);
        assert_eq!(week_of(-4), -1);
        assert_eq!(week_of(4), 1);
        assert_eq!(civil_at(4 * 86_400, 0).day, 5);
    }

    #[test]
    fn the_drums_offer_only_months_there_are() {
        let last = YearMonth {
            year: 2026,
            month: 12,
        };
        let march = YearMonth {
            year: 2026,
            month: 3,
        };
        assert_eq!(months_of(2013, last), (8, 5));
        assert_eq!(months_of(2020, last), (1, 12));
        assert_eq!(months_of(2026, march), (1, 3));
        let early = YearMonth {
            year: 2013,
            month: 2,
        };
        assert_eq!(clamped(early, (EARLIEST, last)), EARLIEST);
        assert_eq!(clamped(last, (EARLIEST, march)), march);
    }
}
