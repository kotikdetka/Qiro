//! The emoji pattern behind the card, one frame at a time: the tiles of
//! [`qiro::peer_qr::pattern`] for the time since the box opened, with
//! the swapped tiles shrinking out and popping in, painted from the
//! emoji stills on the frame clock. Reduced motion and power saving
//! freeze it on its first frame.
#![deny(clippy::indexing_slicing)]

use super::super::app::QiroApp;
use super::PatternSwap;
use super::background::frame_at;
use gpui_kit::*;
use qiro::peer_qr::pattern::{
    ENTRY_STAGGER_MS, Falloff, LAYER_BAND, Metrics, POP_DELAY_MS, Rect, SWAP_MS, SWAP_STAGGER_MS,
    behind_card, drift_offset, overlaps, pick_index, pop_scale, shrink_scale, tiles,
};
use qiro::peer_qr::theme::ThemeEmoji;
use std::sync::Arc;
use std::time::Instant;

/// One emoji to paint, centered on `(x, y)` in the box.
pub(super) struct DrawnTile {
    x: f64,
    y: f64,
    size: f64,
    /// Radians, clockwise.
    tilt: f32,
    image: Arc<RenderImage>,
    frame: usize,
}

/// A frame of the pattern and whether the next one differs.
pub(super) struct PatternFrame {
    pub(super) tiles: Vec<DrawnTile>,
    pub(super) moving: bool,
}

/// What a frame is made of.
pub(super) struct PatternArgs<'a> {
    pub(super) picks: &'a [ThemeEmoji],
    pub(super) swap: Option<&'a PatternSwap>,
    pub(super) opened: Instant,
    pub(super) now: Instant,
    pub(super) animate: bool,
    pub(super) width: f64,
    pub(super) height: f64,
    pub(super) card: Rect,
    /// The buttons and an open panel. Their glass has no blur, so no
    /// tiles go under it.
    pub(super) glass: &'a [Rect],
}

fn ms(from: Instant, till: Instant) -> i64 {
    i64::try_from(till.saturating_duration_since(from).as_millis()).unwrap_or(i64::MAX)
}

impl QiroApp {
    /// The tiles of one frame (tdesktop `PeerQrEmojiField::paint`).
    pub(super) fn qr_pattern_frame(&self, args: PatternArgs<'_>) -> PatternFrame {
        let previous: &[ThemeEmoji] = args.swap.map_or(&[], |swap| &swap.previous);
        let count = args.picks.len().max(previous.len());
        if count == 0 {
            return PatternFrame {
                tiles: Vec::new(),
                moving: false,
            };
        }
        let elapsed = if args.animate {
            ms(args.opened, args.now)
        } else {
            0
        };
        let swap_elapsed = args
            .swap
            .filter(|_| args.animate)
            .map(|swap| ms(swap.started, args.now))
            .filter(|elapsed| *elapsed < SWAP_MS);
        let (dx, dy) = drift_offset(elapsed);
        let (cx0, cy0) = args.card.center();
        let falloff = Falloff {
            area: Rect::new(0., 0., args.width, args.height),
            band: LAYER_BAND,
        };
        let layout = tiles(
            &falloff,
            (cx0 + dx, cy0 + dy),
            &Metrics::LIVE,
            count,
            elapsed as f64 / 1000.,
        );
        let mut out = Vec::new();
        for tile in layout {
            let blocked = behind_card(&args.card, tile.x, tile.y, tile.size)
                || args
                    .glass
                    .iter()
                    .any(|rect| overlaps(rect, tile.x, tile.y, tile.size));
            if blocked {
                continue;
            }
            let shown = |list: &[ThemeEmoji]| {
                (!list.is_empty())
                    .then(|| list.get(pick_index(tile.row, tile.column, list.len())))
                    .flatten()
                    .cloned()
            };
            let new = shown(args.picks);
            let old = swap_elapsed.and_then(|_| shown(previous));
            let draw = |pick: &ThemeEmoji, scale: f64, out: &mut Vec<DrawnTile>| {
                if scale <= 0. {
                    return;
                }
                if let Some((image, ready)) = self.qr_pick_image(pick) {
                    // One that came late pops in on its own.
                    let scale = ready
                        .filter(|_| args.animate)
                        .map(|at| ms(at, args.now))
                        .filter(|elapsed| *elapsed < SWAP_MS)
                        .map_or(scale, |elapsed| {
                            let start = (tile.delay * ENTRY_STAGGER_MS as f64) as i64;
                            scale.min(pop_scale(elapsed, start))
                        });
                    out.push(DrawnTile {
                        x: tile.x,
                        y: tile.y,
                        size: tile.size * scale,
                        tilt: tile.tilt.to_radians() as f32,
                        frame: frame_at(&image, elapsed),
                        image,
                    });
                }
            };
            let Some(elapsed) = swap_elapsed.filter(|_| old != new) else {
                if let Some(new) = &new {
                    draw(new, 1., &mut out);
                }
                continue;
            };
            let delay = |stagger: i64| (tile.delay * stagger as f64) as i64;
            if let Some(old) = &old {
                draw(old, shrink_scale(elapsed, delay(SWAP_STAGGER_MS)), &mut out);
            }
            if let Some(new) = &new {
                let start = if old.is_some() {
                    delay(SWAP_STAGGER_MS) + POP_DELAY_MS
                } else {
                    delay(ENTRY_STAGGER_MS)
                };
                draw(new, pop_scale(elapsed, start), &mut out);
            }
        }
        PatternFrame {
            tiles: out,
            moving: args.animate && (!args.picks.is_empty() || swap_elapsed.is_some()),
        }
    }
}

/// The frame as a canvas filling the box, clipped to it.
pub(super) fn pattern_canvas(frame: PatternFrame) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            window.with_content_mask(Some(ContentMask::rect(bounds)), |window| {
                for tile in frame.tiles {
                    let half = tile.size / 2.;
                    let at = bounds.origin
                        + point(px((tile.x - half) as f32), px((tile.y - half) as f32));
                    let side = px(tile.size as f32);
                    let _ = window.paint_turned_image(
                        Bounds::new(at, size(side, side)),
                        tile.tilt,
                        tile.image,
                        tile.frame,
                    );
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}
