//! The living ground of the music: big soft spots in the cover's colours,
//! all over it, that wander, breathe and swell with the beat.
use super::*;

/// Where a spot stands (shares of the ground), how far and how fast it
/// wanders, its size, and which of the colours it has.
struct Spot {
    at: (f32, f32),
    sway: (f32, f32),
    speed: f32,
    size: f32,
    color: usize,
}

const fn spot(at: (f32, f32), sway: (f32, f32), speed: f32, size: f32, color: usize) -> Spot {
    Spot {
        at,
        sway,
        speed,
        size,
        color,
    }
}

/// The later ones lie over the earlier.
const SPOTS: [Spot; 7] = [
    spot((0.5, 0.45), (0.28, 0.24), 0.23, 1.05, 1),
    spot((0.08, 0.12), (0.18, 0.22), 0.37, 0.85, 0),
    spot((0.94, 0.2), (0.2, 0.26), 0.31, 0.8, 2),
    spot((0.82, 0.95), (0.26, 0.18), 0.34, 0.85, 0),
    spot((0.14, 0.92), (0.22, 0.2), 0.28, 0.75, 3),
    spot((0.62, 0.1), (0.3, 0.16), 0.41, 0.55, 3),
    spot((0.36, 0.7), (0.3, 0.26), 0.45, 0.5, 2),
];

/// How far the ground has wandered, in seconds, and how strong the beat is
/// now, 0 to 1.
#[derive(Clone, Copy, Default)]
pub(in crate::ui) struct Life {
    pub(super) drift: f32,
    pub(super) beat: f32,
}

/// The spots over the whole of the parent, which clips them.
pub(in crate::ui) fn aura(colors: [Hsla; 4], life: Life) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            // Between the sides, so a tall panel is not one spot.
            let reach = (width * height).sqrt() * 0.6 + width.max(height) * 0.4;
            for (turn, spot) in (0_u8..).zip(&SPOTS) {
                let Some(color) = colors.get(spot.color).copied() else {
                    continue;
                };
                let phase = life.drift * spot.speed + f32::from(turn) * 1.7;
                let x = spot.at.0 + spot.sway.0 * phase.sin();
                let y = spot.at.1 + spot.sway.1 * (phase * 1.3).cos();
                // Neighbours answer the beat in turn, not as one.
                let swell = life.beat * if turn % 2 == 0 { 0.2 } else { 0.1 };
                let side = reach * spot.size * (1. + 0.14 * (phase * 1.9).sin() + swell);
                let center = bounds.origin + point(px(width * x), px(height * y));
                // The spot is all blur: a disc's shadow with no disc.
                window.paint_drop_shadows(
                    Bounds::centered_at(center, size(px(side * 0.62), px(side * 0.62))),
                    Corners::all(px(side * 0.31)),
                    &[BoxShadow {
                        color,
                        offset: point(px(0.), px(0.)),
                        blur_radius: px(side * 0.3),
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
