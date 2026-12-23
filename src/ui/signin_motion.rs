//! The sign-in screen's entrance and its change of steps. The logo's Q is
//! written in one stroke and its tile fades in under it, then the title,
//! the form and the notice rise in one after another. From one step to the
//! next (phone, QR, code…) the last frame dissolves (`layer_fade`) while
//! the logo keeps its place.
//!
//! The fields work from the first frame: nothing waits for the motion.
#![deny(clippy::indexing_slicing)]

use super::app::{PaneMode, QiroApp};
use super::first_run_state::FirstRun;
use super::layer_fade::Layer;
use super::motion::{ease_out_circ, elapsed_since, interface_animations_off, progress};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::animation::cubic_bezier;
use gpui_kit::*;
use qiro::telegram::envelope::AuthorizationState;
use std::mem::{Discriminant, discriminant};
use std::time::{Duration, Instant};

/// Writing the Q.
const STROKE: Duration = Duration::from_millis(1100);
/// The tile fading in under the Q.
const TILE: Duration = Duration::from_millis(500);
/// When the tile starts on a dark background; on a light one the Q would
/// not be seen without it, so there it starts at once.
const TILE_AT: Duration = Duration::from_millis(750);
/// When the title, the form and the notice start, and how long each takes.
const TITLE_AT: Duration = Duration::from_millis(850);
const FORM_AT: Duration = Duration::from_millis(950);
const NOTICE_AT: Duration = Duration::from_millis(1050);
const APPEAR: Duration = Duration::from_millis(250);
/// The whole entrance: the last of the runs above to end.
const ENTRANCE: Duration = Duration::from_millis(1300);
/// How far a part rises into place (DESIGN.md «Движение»).
const RISE: f32 = 8.;

/// The logo's side on the sign-in screen.
const LOGO: f32 = 72.;
/// The logo's own colours, the same in every theme (`qiro.png`).
const TILE_COLOR: u32 = 0x2b2d31;
const Q_COLOR: u32 = 0xf2f2f2;

/// The sign-in screen's entrance, played once per sign-in.
#[derive(Clone, Copy, Debug, Default)]
pub(super) enum Entrance {
    /// The screen was not drawn yet.
    #[default]
    Unseen,
    Since(Instant),
}

/// The step on screen: the state it shows, and whether the phone form
/// stands in for that state's own page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SignInPage {
    state: Discriminant<AuthorizationState>,
    phone: bool,
}

/// How far each part of the screen is in, `0..=1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    stroke: f32,
    tile: f32,
    pub(super) title: f32,
    pub(super) form: f32,
    pub(super) notice: f32,
}

impl Look {
    fn at(elapsed: Duration, dark: bool) -> Self {
        let run = |start: Duration, length| progress(elapsed.saturating_sub(start), length);
        let appear = |start| ease_out_circ(run(start, APPEAR));
        Self {
            stroke: cubic_bezier(0.6, 0., 0.2, 1.)(run(Duration::ZERO, STROKE)),
            tile: ease_out_circ(run(if dark { TILE_AT } else { Duration::ZERO }, TILE)),
            title: appear(TITLE_AT),
            form: appear(FORM_AT),
            notice: appear(NOTICE_AT),
        }
    }
}

impl QiroApp {
    /// The step the sign-in screen shows, while nothing covers it.
    pub(super) fn signin_page(&self) -> Option<SignInPage> {
        if self.pane_mode() != PaneMode::Connecting || !matches!(self.first_run, FirstRun::Done) {
            return None;
        }
        let state = self.current_auth();
        Some(SignInPage {
            state: discriminant(&state),
            phone: self.signin_phone_visible(&state),
        })
    }

    /// Where the entrance is; starts it on the screen's first frame and
    /// asks for frames while it runs.
    pub(super) fn signin_look(&mut self, cx: &mut Context<Self>) -> Look {
        let now = cx.background_executor().now();
        let since = match self.auth_ui.signin.entrance {
            Entrance::Since(since) => since,
            Entrance::Unseen => {
                self.auth_ui.signin.entrance = Entrance::Since(now);
                now
            }
        };
        let elapsed = if interface_animations_off() || cx.reduce_motion() {
            ENTRANCE
        } else {
            elapsed_since(since, now)
        };
        if elapsed < ENTRANCE {
            self.request_app_tick_to_end(60, cx);
        }
        Look::at(elapsed, cx.theme().is_dark())
    }

    /// How far below its place a step that is opening is drawn.
    pub(super) fn signin_page_rise(&self, cx: &App) -> Pixels {
        self.signin_page()
            .map_or(px(0.), |page| self.layer_rise(Layer::SignIn(page), cx))
    }
}

/// A part of the screen that is `shown` of the way in.
pub(super) fn appearing<E: Styled>(part: E, shown: f32, page_rise: Pixels) -> E {
    part.relative()
        .top(px(RISE * (1. - shown)) + page_rise)
        .opacity(shown)
}

/// The logo as far as `look` has it.
pub(super) fn logo(look: Look) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let scale = bounds.size.width / 512.;
            let at = |(x, y): (f32, f32)| bounds.origin + point(scale * x, scale * y);
            let tile = Bounds::new(at((16., 16.)), size(scale * 480., scale * 480.));
            window.paint_quad(
                fill(tile, Hsla::from(rgb(TILE_COLOR)).opacity(look.tile))
                    .corner_radii(scale * 110.),
            );
            for outline in q_outlines(look.stroke) {
                let mut path = PathBuilder::fill();
                let points: Vec<_> = outline.into_iter().map(at).collect();
                path.add_polygon(&points, true);
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(Q_COLOR));
                }
            }
        },
    )
    .size(px(LOGO))
    .flex_none()
}

/// The tail's share of the stroke's length.
const TAIL: f32 = 0.215;
/// Points along the ring and the tail's round end: smooth at the logo's size.
const RING_STEPS: u16 = 96;
const TAIL_STEPS: u16 = 16;

/// The Q written `t` of the way, on the logo's 512 grid: the tail from its
/// tip leftwards, then the ring clockwise from the bottom.
fn q_outlines(t: f32) -> Vec<Vec<(f32, f32)>> {
    let mut outlines = Vec::new();
    let tail = (t / TAIL).clamp(0., 1.);
    if tail > 0. {
        // Ends a little inside the ring, so no seam shows between them.
        let left = 383. - tail * (383. - 250.);
        let mut outline = vec![(383., 384.5)];
        // The round end, from its tip up to where the straight edge starts.
        for step in 1..=TAIL_STEPS {
            let u = f32::from(step) / f32::from(TAIL_STEPS);
            let v = 1. - u;
            let bend = |a: f32, b: f32, c: f32, d: f32| {
                v * v * v * a + 3. * v * v * u * b + 3. * v * u * u * c + u * u * u * d
            };
            let x = bend(383., 383., 353., 316.);
            if x > left {
                outline.push((x, bend(384.5, 347., 317., 317.)));
            }
        }
        let top = outline.last().map_or(317., |&(_, y)| y);
        outline.push((left, top));
        outline.push((left, 384.5));
        outlines.push(outline);
    }
    let ring = ((t - TAIL) / (1. - TAIL)).clamp(0., 1.);
    if ring > 0. {
        // Both arcs start at the bottom; the hole's centre is a little
        // higher, so its arc has further to turn.
        let arc = |center: (f32, f32), radius: f32, turn: f32, step: u16| {
            let angle = 90. + turn * ring * f32::from(step) / f32::from(RING_STEPS);
            let (sin, cos) = angle.to_radians().sin_cos();
            (center.0 + radius * cos, center.1 + radius * sin)
        };
        let outer = (0..=RING_STEPS).map(|step| arc((255., 256.), 128.5, 296.6, step));
        let inner = (0..=RING_STEPS)
            .rev()
            .map(|step| arc((256., 252.5), 64.5, 342.8, step));
        outlines.push(outer.chain(inner).collect());
    }
    outlines
}

#[cfg(test)]
mod tests {
    use super::{ENTRANCE, Look, TAIL, q_outlines};
    use std::time::Duration;

    #[test]
    fn the_logo_comes_first_and_everything_ends_in_place() {
        let start = Look::at(Duration::ZERO, true);
        assert_eq!((start.stroke, start.tile, start.title), (0., 0., 0.));
        let writing = Look::at(Duration::from_millis(500), true);
        assert!(writing.stroke > 0. && writing.tile == 0. && writing.title == 0.);
        assert!(Look::at(Duration::from_millis(100), false).tile > 0.);
        let staggered = Look::at(Duration::from_millis(1100), true);
        assert!(staggered.title > staggered.form && staggered.form > staggered.notice);
        let end = Look::at(ENTRANCE, true);
        assert_eq!(
            [end.stroke, end.tile, end.title, end.form, end.notice],
            [1.; 5]
        );
    }

    #[test]
    fn the_q_is_written_tail_first_and_closes() {
        assert!(q_outlines(0.).is_empty());
        assert_eq!(q_outlines(TAIL / 2.).len(), 1);
        let whole = q_outlines(1.);
        let near = |to: (f32, f32)| {
            whole
                .iter()
                .flatten()
                .any(|p| (p.0 - to.0).abs() < 2. && (p.1 - to.1).abs() < 2.)
        };
        // The tail's tip, the ring's end and the hole's.
        assert!(near((383., 384.5)) && near((371., 314.)) && near((275., 314.)));
    }
}
