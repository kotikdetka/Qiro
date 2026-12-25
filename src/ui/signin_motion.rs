//! The sign-in screen's entrance and its change of steps. The logo's Q is
//! written in one stroke and its tile fades in under it, then the title,
//! the form and the notice rise in one after another. From one step to the
//! next (start, QR, phone, code…) the last frame dissolves (`layer_fade`)
//! while the logo, one and the same on every step, glides to its next
//! place and size. A click on it writes the Q again.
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
use std::cell::Cell;
use std::mem::{Discriminant, discriminant};
use std::rc::Rc;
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
/// The outline that leaves the logo once the Q is written.
const RING_AT: Duration = Duration::from_millis(900);
const RING: Duration = Duration::from_millis(600);
/// The whole entrance: the last of the runs above to end.
const ENTRANCE: Duration = Duration::from_millis(1500);
/// How far a part rises into place (DESIGN.md «Движение»).
const RISE: f32 = 8.;

/// The logo on its way from one step's place to the next's.
const GLIDE: Duration = Duration::from_millis(350);

/// The logo's side on the steps, and on the start page.
pub(super) const LOGO: f32 = 72.;
pub(super) const START_LOGO: f32 = 120.;
/// The tile's side before it has faded in, of its own.
const POP: f32 = 0.92;
/// How far the ring gets from the tile, of the logo's side.
const RING_REACH: f32 = 0.3;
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
    /// The logo was clicked: it alone is written again.
    Replay(Instant),
}

/// Where the logo is: painted last at `at`, and on its way from there
/// since the step on screen changed.
#[derive(Default)]
pub(super) struct LogoSpot {
    pub(super) page: Option<SignInPage>,
    at: Rc<Cell<Option<Bounds<Pixels>>>>,
    from: Option<(Bounds<Pixels>, Instant)>,
}

/// What the page on screen is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SignInForm {
    Welcome,
    Phone,
    Recovery,
    /// The state's own page.
    Own,
}

/// The step on screen: the state it shows, and whether another form
/// stands in for that state's own page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SignInPage {
    state: Discriminant<AuthorizationState>,
    pub(super) form: SignInForm,
}

/// How far each part of the screen is in, `0..=1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    stroke: f32,
    tile: f32,
    ring: f32,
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
            ring: ease_out_circ(run(RING_AT, RING)),
            title: appear(TITLE_AT),
            form: appear(FORM_AT),
            notice: appear(NOTICE_AT),
        }
    }

    /// The Q written again on its tile, the page in place.
    fn replay(elapsed: Duration) -> Self {
        Self {
            tile: 1.,
            title: 1.,
            form: 1.,
            notice: 1.,
            ..Self::at(elapsed, true)
        }
    }

    /// The logo with `side`, standing in its place.
    pub(super) fn logo(self, side: f32, cx: &App) -> impl IntoElement + use<> {
        let ring = cx.theme().primary;
        canvas(
            |_, _, _| {},
            move |place, _, window, _| paint_logo(place, self, ring, window),
        )
        .flex_none()
        .size(px(side))
    }
}

impl QiroApp {
    /// The step the sign-in screen shows, while nothing covers it.
    pub(super) fn signin_page(&self) -> Option<SignInPage> {
        if self.pane_mode() != PaneMode::Connecting || !matches!(self.first_run, FirstRun::Done) {
            return None;
        }
        let mut state = self.signin_shown_auth();
        let form = if self.welcome_visible(&state) {
            SignInForm::Welcome
        } else if self.signin_phone_visible(&state) {
            // One page, whichever state it is over: the restart from the
            // QR step does not dissolve it into itself.
            state = AuthorizationState::WaitPhoneNumber;
            SignInForm::Phone
        } else if self.recovery_code_step() {
            SignInForm::Recovery
        } else {
            SignInForm::Own
        };
        Some(SignInPage {
            state: discriminant(&state),
            form,
        })
    }

    /// Where the entrance is; starts it on the screen's first frame and
    /// asks for frames while it runs. `dark`: what is behind the logo.
    pub(super) fn signin_look(&mut self, dark: bool, cx: &mut Context<Self>) -> Look {
        let now = cx.background_executor().now();
        let (since, replay) = match self.auth_ui.signin.entrance {
            Entrance::Since(since) => (since, false),
            Entrance::Replay(since) => (since, true),
            Entrance::Unseen => {
                self.auth_ui.signin.entrance = Entrance::Since(now);
                (now, false)
            }
        };
        let elapsed = self.entrance_elapsed(Some(since), cx);
        if replay {
            Look::replay(elapsed)
        } else {
            Look::at(elapsed, dark)
        }
    }

    /// The entrance played since `since`, over when there is none (the
    /// first-run welcome's first page).
    pub(super) fn entrance_look(
        &mut self,
        since: Option<Instant>,
        dark: bool,
        cx: &mut Context<Self>,
    ) -> Look {
        Look::at(self.entrance_elapsed(since, cx), dark)
    }

    /// How long the entrance has run; asks for frames while it does.
    fn entrance_elapsed(&mut self, since: Option<Instant>, cx: &mut Context<Self>) -> Duration {
        let elapsed = match since {
            Some(since) if !interface_animations_off() && !cx.reduce_motion() => {
                elapsed_since(since, cx.background_executor().now())
            }
            _ => ENTRANCE,
        };
        if elapsed < ENTRANCE {
            self.request_app_tick_to_end(60, cx);
        }
        elapsed
    }

    /// The logo with `side` at its place on this step, as far as `look`
    /// has it; on its way there while the step has just changed.
    pub(super) fn signin_logo(
        &mut self,
        look: Look,
        side: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let now = cx.background_executor().now();
        let page = self.signin_page();
        let still = interface_animations_off() || cx.reduce_motion();
        let spot = &mut self.auth_ui.signin.logo;
        if spot.page != page {
            spot.page = page;
            spot.from = spot.at.get().map(|from| (from, now));
        }
        let elapsed = |since| {
            if still {
                GLIDE
            } else {
                elapsed_since(since, now)
            }
        };
        if spot.from.is_some_and(|(_, since)| elapsed(since) >= GLIDE) {
            spot.from = None;
        }
        let way = spot.from.map(|(from, since)| {
            let t = cubic_bezier(0.6, 0., 0.2, 1.)(progress(elapsed(since), GLIDE));
            (from, t)
        });
        let at = spot.at.clone();
        if way.is_some() {
            self.request_app_tick_to_end(60, cx);
        }
        let ring = cx.theme().primary;
        div()
            .id("signin-logo")
            .debug_selector(|| "signin-logo".into())
            .flex_none()
            .size(px(side))
            .on_click(cx.listener(|this, _, _, cx| {
                let now = cx.background_executor().now();
                this.auth_ui.signin.entrance = Entrance::Replay(now);
                cx.notify();
            }))
            .child(
                canvas(
                    |_, _, _| {},
                    move |place, _, window, _| {
                        let bounds = way.map_or(place, |(from, t)| between(from, place, t));
                        at.set(Some(bounds));
                        paint_logo(bounds, look, ring, window);
                    },
                )
                .size_full(),
            )
            .into_any_element()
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

/// `t` of the way from one place and size to another.
fn between(from: Bounds<Pixels>, to: Bounds<Pixels>, t: f32) -> Bounds<Pixels> {
    let mix = |a: Pixels, b: Pixels| a + (b - a) * t;
    Bounds::new(
        point(
            mix(from.origin.x, to.origin.x),
            mix(from.origin.y, to.origin.y),
        ),
        size(
            mix(from.size.width, to.size.width),
            mix(from.size.height, to.size.height),
        ),
    )
}

/// The logo in `bounds` as far as `look` has it.
fn paint_logo(bounds: Bounds<Pixels>, look: Look, ring: Hsla, window: &mut Window) {
    let scale = bounds.size.width / 512.;
    let at = |(x, y): (f32, f32)| bounds.origin + point(scale * x, scale * y);
    let tile = Bounds::new(at((16., 16.)), size(scale * 480., scale * 480.));
    let radius = scale * 110.;
    if look.ring > 0. && look.ring < 1. {
        let reach = bounds.size.width * RING_REACH * look.ring;
        window.paint_quad(quad(
            tile.dilate(reach),
            radius + reach,
            transparent_black(),
            px(2.),
            ring.opacity(0.6 * (1. - look.ring)),
            BorderStyle::Solid,
        ));
    }
    let pop = POP + (1. - POP) * look.tile;
    window.paint_quad(
        fill(
            tile.dilate(tile.size.width * (pop - 1.) / 2.),
            Hsla::from(rgb(TILE_COLOR)).opacity(look.tile),
        )
        .corner_radii(radius * pop),
    );
    for outline in q_outlines(look.stroke) {
        let mut path = PathBuilder::fill();
        let points: Vec<_> = outline.into_iter().map(at).collect();
        path.add_polygon(&points, true);
        if let Ok(path) = path.build() {
            window.paint_path(path, rgb(Q_COLOR));
        }
    }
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
    use super::{ENTRANCE, Look, TAIL, between, q_outlines};
    use gpui_kit::{Bounds, point, px, size};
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
            [
                end.stroke, end.tile, end.ring, end.title, end.form, end.notice
            ],
            [1.; 6]
        );
        assert_eq!(Look::replay(ENTRANCE), end);
        let again = Look::replay(Duration::ZERO);
        assert_eq!((again.stroke, again.tile, again.form), (0., 1., 1.));
    }

    #[test]
    fn the_logo_glides_from_its_old_place_to_the_new() {
        let at = |x, y, side| Bounds::new(point(px(x), px(y)), size(px(side), px(side)));
        let (from, to) = (at(10., 20., 120.), at(50., 0., 72.));
        assert_eq!(between(from, to, 0.), from);
        assert_eq!(between(from, to, 0.5), at(30., 10., 96.));
        assert_eq!(between(from, to, 1.), to);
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
