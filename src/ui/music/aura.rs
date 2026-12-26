//! The player's background: big soft spots in the cover's colours at the
//! window's sides, drifting while the music plays.
use super::*;

/// Where a spot stands (shares of the window), how far and how fast it
/// drifts, and its size.
struct Spot {
    at: (f32, f32),
    sway: (f32, f32),
    speed: f32,
    size: f32,
}

const SPOTS: [Spot; 4] = [
    Spot {
        at: (0.02, 0.18),
        sway: (0.09, 0.14),
        speed: 0.31,
        size: 0.42,
    },
    Spot {
        at: (0.98, 0.3),
        sway: (0.08, 0.18),
        speed: 0.24,
        size: 0.46,
    },
    Spot {
        at: (0.84, 1.),
        sway: (0.16, 0.08),
        speed: 0.27,
        size: 0.4,
    },
    Spot {
        at: (0.1, 0.96),
        sway: (0.12, 0.12),
        speed: 0.21,
        size: 0.38,
    },
];

/// The spots `drift` seconds into their way.
pub(super) fn aura(colors: [Hsla; 4], drift: f32) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let reach = width.max(height);
            for (turn, (spot, color)) in (0_u8..).zip(SPOTS.iter().zip(colors)) {
                let phase = drift * spot.speed + f32::from(turn) * 1.7;
                let x = spot.at.0 + spot.sway.0 * phase.sin();
                let y = spot.at.1 + spot.sway.1 * (phase * 1.3).cos();
                let side = reach * spot.size * (1. + 0.12 * (phase * 1.9).sin());
                let center = bounds.origin + point(px(width * x), px(height * y));
                // The spot is all blur: a disc's shadow with no disc.
                window.paint_drop_shadows(
                    Bounds::centered_at(center, size(px(side * 0.5), px(side * 0.5))),
                    Corners::all(px(side * 0.25)),
                    &[BoxShadow {
                        color,
                        offset: point(px(0.), px(0.)),
                        blur_radius: px(side * 0.42),
                        spread_radius: px(0.),
                        inset: false,
                    }],
                );
            }
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}
