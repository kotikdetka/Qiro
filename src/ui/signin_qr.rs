//! The sign-in QR code. Its modules open out of the logo in the middle; a
//! code that replaces another is rewritten the same way, from the middle.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::motion::{ease_out_circ, elapsed_since, interface_animations_off, progress};
use super::peer_qr::qr_path::QrGrid;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// The code and the white around it (tdesktop `introQrMaxSize`,
/// `introQrBackgroundSkip`, `introQrBackgroundRadius`).
const CODE: f32 = 180.;
const MARGIN: f32 = 12.;
const RADIUS: f32 = 20.;
/// The logo in the light square the grid leaves in the middle.
pub(super) const QR_LOGO: f32 = 34.;

/// The last modules start after `SPREAD`, each takes `MODULE`.
const SPREAD: Duration = Duration::from_millis(400);
const MODULE: Duration = Duration::from_millis(180);

/// The code on screen and the one it replaces.
pub(super) struct ShownQr {
    link: String,
    grid: Rc<QrGrid>,
    before: Option<Rc<QrGrid>>,
    since: Instant,
}

impl QiroApp {
    /// The code for `link` with `logo` in its middle.
    pub(super) fn signin_qr(
        &mut self,
        link: &str,
        logo: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let now = cx.background_executor().now();
        let shown = &mut self.auth_ui.signin.qr;
        if shown.as_ref().is_none_or(|qr| qr.link != link) {
            let before = shown.take().map(|qr| qr.grid);
            *shown = Some(link)
                .filter(|link| !link.is_empty())
                .and_then(QrGrid::encode)
                .map(|grid| ShownQr {
                    link: link.to_string(),
                    grid: Rc::new(grid),
                    before,
                    since: now,
                });
        }
        let frame = div()
            .relative()
            .flex_none()
            .size(px(CODE + 2. * MARGIN))
            .rounded(px(RADIUS));
        let middle = div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center();
        let Some(qr) = shown else {
            return frame
                .bg(cx.theme().secondary)
                .child(
                    middle
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(tr(keys::Q_MISC_PREPARING_QR_CODE)),
                )
                .into_any_element();
        };
        let elapsed = if interface_animations_off() || cx.reduce_motion() {
            SPREAD + MODULE
        } else {
            elapsed_since(qr.since, now)
        };
        let (grid, before) = (qr.grid.clone(), qr.before.clone());
        if elapsed < SPREAD + MODULE {
            self.request_app_tick_to_end(60, cx);
        }
        frame
            .bg(white())
            .p(px(MARGIN))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        paint(&grid, before.as_deref(), elapsed, bounds, window)
                    },
                )
                .size_full(),
            )
            .child(middle.child(logo))
            .into_any_element()
    }
}

/// How far a module `away` (`0..=1`) from the middle is in.
fn opened(away: f32, elapsed: Duration) -> f32 {
    ease_out_circ(progress(
        elapsed.saturating_sub(SPREAD.mul_f32(away.clamp(0., 1.))),
        MODULE,
    ))
}

fn paint(
    grid: &QrGrid,
    before: Option<&QrGrid>,
    elapsed: Duration,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    let half = grid.size as f32 / 2.;
    let unit = bounds.size.width / grid.size as f32;
    let away = |x: f32, y: f32| (x - half).hypot(y - half) / half.hypot(half);
    // A square of `side` modules around its middle, `t` of its size.
    let square = |x: f32, y: f32, side: f32, t: f32| {
        let side = side * t;
        let at = |v: f32| unit * (v - side / 2.);
        Bounds::new(
            bounds.origin + point(at(x), at(y)),
            size(unit * side, unit * side),
        )
    };
    for y in 0..grid.size {
        for x in 0..grid.size {
            if grid.in_finder(x, y) {
                continue;
            }
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let t = opened(away(cx, cy), elapsed);
            // The code being replaced stays until the new one gets here.
            let (from, t) = match before {
                Some(before) if t <= 0. && before.size == grid.size => (before, 1.),
                _ => (grid, t),
            };
            if t <= 0. || !from.dark(x, y) {
                continue;
            }
            let dark = |dx: isize, dy: isize| {
                x.checked_add_signed(dx)
                    .zip(y.checked_add_signed(dy))
                    .is_some_and(|(x, y)| from.dark(x, y))
            };
            let (up, down) = (dark(0, -1), dark(0, 1));
            let (left, right) = (dark(-1, 0), dark(1, 0));
            // Round where neither neighbour is dark, as tdesktop's lib_qr.
            let round = |a: bool, b: bool| if a || b { px(0.) } else { unit * 0.5 * t };
            // A hair wider than the grid, so joined modules show no seam.
            let grown = if t >= 1. { 1.04 } else { t };
            window.paint_quad(
                fill(square(cx, cy, 1., grown), black()).corner_radii(Corners {
                    top_left: round(up, left),
                    top_right: round(up, right),
                    bottom_right: round(down, right),
                    bottom_left: round(down, left),
                }),
            );
        }
    }
    let far = grid.size as f32 - 3.5;
    for (x, y) in [(3.5, 3.5), (far, 3.5), (3.5, far)] {
        let t = match before {
            Some(_) => 1.,
            None => opened(away(x, y), elapsed),
        };
        if t <= 0. {
            continue;
        }
        for (side, radius, color) in [(7., 2.2, black()), (5., 1.4, white()), (3., 1., black())] {
            window.paint_quad(
                fill(square(x, y, side, t), color).corner_radii(Corners::all(unit * radius * t)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MODULE, SPREAD, opened};
    use std::time::Duration;

    #[test]
    fn the_code_opens_from_the_middle_and_ends_whole() {
        assert_eq!(opened(0., Duration::ZERO), 0.);
        let early = Duration::from_millis(120);
        assert!(opened(0., early) > opened(0.2, early));
        assert_eq!(opened(1., early), 0.);
        assert_eq!(opened(1., SPREAD + MODULE), 1.);
    }
}
