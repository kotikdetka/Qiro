//! The drum of values (tdesktop `Ui::VerticalDrumPicker`): the chosen one
//! between two lines, its neighbours fading away. The wheel and a click turn
//! it; the kit has no such picker.
#![deny(clippy::indexing_slicing)]

use super::motion::{self, Glide};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// `st::historyMessagesTTLPickerHeight` and `...ItemHeight`.
const HEIGHT: f32 = 200.;
pub(super) const ITEM_HEIGHT: f32 = 40.;
/// Rows each side of the chosen one.
const SIDE_ROWS: isize = 2;
const TURN: Duration = Duration::from_millis(150);

/// Adds `moved` pixels of wheel to `held` and takes out the whole steps of
/// `step` pixels: positive toward later values.
pub(super) fn wheel_steps(held: &mut f32, moved: f32, step: f32) -> isize {
    *held -= moved;
    let steps = (*held / step).trunc();
    *held -= steps * step;
    steps as isize
}

/// A position that slides to `to` whenever it changes, kept under `id`.
pub(super) fn glide(
    id: impl Into<ElementId>,
    to: f32,
    full: Duration,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let now = Instant::now();
    let animate = !motion::held() && !motion::interface_animations_off();
    let place = window.use_keyed_state(id, cx, |_, _| {
        Glide::settled(to, now, motion::ease_out_circ)
    });
    let (at, moving) = place.update(cx, |place, _| {
        if place.target() != to {
            place.go(to, full, animate, now);
        }
        (place.value(now), place.animating(now))
    });
    if moving {
        window.request_animation_frame();
    }
    at
}

#[derive(IntoElement)]
pub(super) struct Drum {
    pub id: &'static str,
    pub chosen: usize,
    pub count: usize,
    pub label: Rc<dyn Fn(usize) -> String>,
    pub on_pick: Rc<dyn Fn(usize, &mut Window, &mut App)>,
}

impl RenderOnce for Drum {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (chosen, last) = (self.chosen, self.count.saturating_sub(1));
        let at = glide((self.id, 0usize), chosen as f32, TURN, window, cx);
        let middle = (HEIGHT - ITEM_HEIGHT) / 2.;
        let center = at.round() as usize;
        let rows = (-SIDE_ROWS - 1..=SIDE_ROWS + 1)
            .filter_map(|offset| center.checked_add_signed(offset))
            .filter(|row| *row <= last)
            .map(|row| {
                let away = row as f32 - at;
                let pick = self.on_pick.clone();
                div()
                    .id((self.id, row + 1))
                    .absolute()
                    .left_0()
                    .top(px(middle + away * ITEM_HEIGHT))
                    .h(px(ITEM_HEIGHT))
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .text_size(px(14.))
                    .opacity((1. - away.abs() * 0.28).max(0.2))
                    .when(row == chosen, |this| this.font_semibold())
                    .role(Role::Button)
                    .aria_selected(row == chosen)
                    .on_click(move |_, window, cx| pick(row, window, cx))
                    .child((self.label)(row))
            })
            .collect::<Vec<_>>();
        let color = cx.theme().primary;
        let line = |top: f32| {
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(top))
                .h(px(1.))
                .bg(color)
        };
        let wheel = window.use_keyed_state((self.id, usize::MAX), cx, |_, _| 0f32);
        let turn = self.on_pick.clone();
        div()
            .id(self.id)
            .relative()
            .w_full()
            .h(px(HEIGHT))
            .overflow_hidden()
            .on_scroll(move |event, window, cx| {
                let moved = f32::from(event.delta.pixel_delta(px(ITEM_HEIGHT)).y);
                let steps = wheel.update(cx, |wheel, _| wheel_steps(wheel, moved, ITEM_HEIGHT));
                cx.stop_propagation();
                if steps != 0 {
                    turn(chosen.saturating_add_signed(steps).min(last), window, cx);
                }
            })
            .children(rows)
            .child(line(middle))
            .child(line(middle + ITEM_HEIGHT))
    }
}

#[cfg(test)]
mod tests {
    use super::wheel_steps;

    #[test]
    fn the_wheel_gives_whole_steps_and_keeps_the_rest() {
        let mut held = 0.;
        assert_eq!(wheel_steps(&mut held, -30., 40.), 0);
        assert_eq!(wheel_steps(&mut held, -30., 40.), 1);
        assert_eq!(held, 20.);
        assert_eq!(wheel_steps(&mut held, 100., 40.), -2);
        assert_eq!(held, 0.);
    }
}
