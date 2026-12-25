//! What a collectible gift stands on, everywhere it is drawn: the
//! backdrop's radial gradient, its symbol repeated around the sticker and
//! the number on a corner ribbon (Telegram Desktop `Ui::PaintBgPoints` in
//! `boxes/star_gift_cover_box.cpp`, `Ui::CreateTopBgGradient`,
//! `GiftButton` and `ValidateRotatedBadge` in
//! `info/peer_gifts/info_peer_gifts_common.cpp`).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::sticker_player::{ViewAsk, panel_sticker_head};
use gpui_kit::*;
use qiro::premium_hub::GiftInfo;
use qiro::premium_hub::upgraded::{GiftAttribute, GiftBackdrop};
use qiro::sticker_playback::Tint;
use qiro::sticker_playback::player::PlayMode;
use qiro::telegram::envelope::StickerContent;
use std::sync::Arc;

/// Where the pattern puts its symbols: x and y as shares of its area, and
/// whether the symbol is one of the large and one of the strong ones.
const POINTS: [(f32, f32, bool, bool); 18] = [
    (0.5, 0.066, false, false),
    (0.177, 0.168, false, false),
    (0.822, 0.168, false, false),
    (0.37, 0.168, true, true),
    (0.63, 0.168, true, true),
    (0.277, 0.308, false, true),
    (0.723, 0.308, false, true),
    (0.13, 0.42, false, false),
    (0.87, 0.42, false, false),
    (0.27, 0.533, true, true),
    (0.73, 0.533, true, true),
    (0.2, 0.73, false, false),
    (0.8, 0.73, false, false),
    (0.302, 0.825, true, true),
    (0.698, 0.825, true, true),
    (0.5, 0.876, true, false),
    (0.144, 0.936, false, false),
    (0.856, 0.936, false, false),
];
/// A symbol at full scale; none is drawn larger than `COVER_SCALE.1` of it.
const SYMBOL: f32 = 32.;
/// The small and the large symbols' scale on a cover and on a tile.
const COVER_SCALE: (f32, f32) = (0.7, 0.85);
const TILE_SCALE: (f32, f32) = (0.45, 0.55);
/// A cover's pattern is this high from its top.
const COVER_PATTERN: f32 = 170.;
/// The most a cover's foot fades into the window under it.
const COVER_FADE: f32 = 40.;
/// The glow's picture: its side, and the edge-coloured margin that keeps
/// a scaled copy from sampling its neighbour in the atlas.
const GLOW_SIDE: u32 = 96;
const GLOW_MARGIN: f32 = 2.;
const RIBBON_TEXT: f32 = 10.;
const RIBBON_HEIGHT: f32 = 14.;

/// Which surface the backdrop fills.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Place {
    /// The top of a box, its foot fading into the box's own colour.
    Cover(Hsla),
    /// A tile of a grid.
    Tile,
    /// The card in a chat, which lays its own pattern.
    Card,
}

/// A backdrop's colours (0xRRGGBB) and the still of its symbol, once made.
#[derive(Clone)]
pub(super) struct GiftLook {
    pub(super) center: u32,
    pub(super) edge: u32,
    /// `symbol_color`: the pattern, the ribbon's end and the corner plates.
    pub(super) ink: u32,
    pub(super) symbol: Option<Arc<RenderImage>>,
}

/// Where one symbol goes: its square and opacity.
fn symbols(place: Place, bounds: Bounds<Pixels>) -> impl Iterator<Item = (Bounds<Pixels>, f32)> {
    let (area, (small, large)) = match place {
        Place::Cover(_) => (
            Bounds::new(bounds.origin, size(bounds.size.width, px(COVER_PATTERN))),
            COVER_SCALE,
        ),
        // Wider than the tile: the outer symbols are cut by its sides.
        Place::Tile | Place::Card => {
            let wider = bounds.size.width / 3.;
            (
                Bounds::new(
                    bounds.origin - point(wider, px(0.)),
                    size(bounds.size.width + wider * 2., bounds.size.height),
                ),
                TILE_SCALE,
            )
        }
    };
    POINTS.into_iter().map(move |(x, y, is_large, is_strong)| {
        let side = px(SYMBOL * if is_large { large } else { small });
        let centre = area.origin + point(area.size.width * x, area.size.height * y);
        (
            Bounds::new(centre - point(side / 2., side / 2.), size(side, side)),
            if is_strong { 0.3 } else { 0.2 },
        )
    })
}

/// `center` fading into `edge` over a square's inscribed circle less
/// `margin`, cached per pair: GPUI has no radial gradient of its own.
fn glow(center: u32, edge: u32) -> Arc<RenderImage> {
    use super::lru::Lru;
    use std::cell::RefCell;
    thread_local! {
        static CACHE: RefCell<Lru<(u32, u32), Arc<RenderImage>>> = RefCell::new(Lru::new(48));
    }
    let key = (center, edge);
    if let Some(hit) = CACHE.with(|cache| cache.try_borrow_mut().ok()?.get(&key)) {
        return hit;
    }
    let made = super::profile_cover::look::glow_image(center, edge, GLOW_SIDE, GLOW_MARGIN);
    let evicted = CACHE.with(|cache| cache.try_borrow_mut().ok()?.insert(key, made.clone()));
    if let Some(old) = evicted {
        super::image_budget::retire_all([old]);
    }
    made
}

/// The cover's foot running into `color`, along a smoothstep.
fn paint_fade(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    const STEPS: u8 = 8;
    let height = (bounds.size.height / 4.).min(px(COVER_FADE));
    let strength = |step: u8| {
        let t = f32::from(step) / f32::from(STEPS);
        t * t * (3. - 2. * t)
    };
    let strip = height / f32::from(STEPS);
    for step in 0..STEPS {
        let top = bounds.bottom() - height + strip * f32::from(step);
        window.paint_quad(fill(
            Bounds::new(point(bounds.left(), top), size(bounds.size.width, strip)),
            linear_gradient(
                180.,
                linear_color_stop(color.opacity(strength(step)), 0.),
                linear_color_stop(color.opacity(strength(step + 1)), 1.),
            ),
        ));
    }
}

impl GiftLook {
    fn paint(&self, place: Place, bounds: Bounds<Pixels>, window: &mut Window) {
        window.paint_quad(fill(bounds, rgb(self.edge)));
        let radius = match place {
            Place::Tile => bounds.size.width / 2.,
            Place::Cover(_) | Place::Card => bounds.size.height / 2.,
        };
        let half = GLOW_SIDE as f32 / 2.;
        let reach = radius * (half / (half - GLOW_MARGIN));
        let around = Bounds::new(
            bounds.center() - point(reach, reach),
            size(reach * 2., reach * 2.),
        );
        let image = glow(self.center, self.edge);
        // Its margin mixes with the picture's neighbour in the atlas.
        let inside = ContentMask {
            bounds: around.inset(reach - radius),
            rounded: Default::default(),
        };
        let painted = window.with_content_mask(Some(inside), |window| {
            window.paint_image(around, around, Corners::default(), image, 0, false)
        });
        if let Err(error) = painted {
            log::debug!("gift backdrop: {error}");
        }
        if let Some(symbol) = self.symbol.as_ref() {
            for (square, opacity) in symbols(place, bounds) {
                let painted = window.with_element_opacity(Some(opacity), |window| {
                    let corners = Corners::default();
                    window.paint_image(square, square, corners, symbol.clone(), 0, false)
                });
                if let Err(error) = painted {
                    log::debug!("gift symbol: {error}");
                }
            }
        }
        if let Place::Cover(color) = place {
            paint_fade(bounds, color, window);
        }
    }

    /// The backdrop as the first child of a `relative` surface with these
    /// corners: it cuts itself to them.
    pub(super) fn layer(self, place: Place, corners: Corners<Pixels>) -> impl IntoElement + use<> {
        clipped(corners).child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| self.paint(place, bounds, window),
            )
            .size_full(),
        )
    }

    /// "#10,003" on the ribbon across the tile's top right corner.
    pub(super) fn ribbon(&self, number: i32, corners: Corners<Pixels>) -> impl IntoElement + use<> {
        let (from, to) = (rgb(self.edge), rgb(self.ink));
        let text = format!("#{}", qiro::premium_hub::group_digits(i64::from(number)));
        clipped(corners).child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, cx| {
                    paint_ribbon(bounds, from, to, text.into(), window, cx);
                },
            )
            .size_full(),
        )
    }
}

fn clipped(corners: Corners<Pixels>) -> Div {
    div()
        .absolute()
        .inset_0()
        .rounded_tl(corners.top_left)
        .rounded_tr(corners.top_right)
        .rounded_bl(corners.bottom_left)
        .rounded_br(corners.bottom_right)
        .clip_rounded()
}

fn paint_ribbon(
    bounds: Bounds<Pixels>,
    from: Rgba,
    to: Rgba,
    text: SharedString,
    window: &mut Window,
    cx: &mut App,
) {
    let mut font = window.text_style().font();
    font.weight = FontWeight::SEMIBOLD;
    let run = TextRun {
        len: text.len(),
        font,
        color: gpui_kit::white(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window
        .text_system()
        .shape_line(text, px(RIBBON_TEXT), &[run], None);
    // The band's upper edge is as long as the text; it lies below that.
    let near = line.width * std::f32::consts::FRAC_1_SQRT_2;
    let far = near + px(RIBBON_HEIGHT * std::f32::consts::SQRT_2);
    let (right, top) = (bounds.right(), bounds.top());
    let mut band = PathBuilder::fill();
    band.move_to(point(right - far, top));
    band.line_to(point(right - near, top));
    band.line_to(point(right, top + near));
    band.line_to(point(right, top + far));
    band.close();
    if let Ok(band) = band.build() {
        window.paint_path(
            band,
            linear_gradient(135., linear_color_stop(from, 0.), linear_color_stop(to, 1.)),
        );
    }
    let middle = (near + far) / 4.;
    let centre = point(right - middle, top + middle);
    let painted = window.with_sprite_transformation(eighth_turn(centre, window), |window| {
        let height = px(RIBBON_HEIGHT);
        let origin = centre - point(line.width / 2., height / 2.);
        line.paint(origin, height, TextAlign::Left, None, window, cx)
    });
    if let Err(error) = painted {
        log::debug!("gift number: {error}");
    }
}

/// 45° clockwise about `centre`, for text laid out flat there.
pub(super) fn eighth_turn(centre: Point<Pixels>, window: &Window) -> TransformationMatrix {
    let pivot = centre.scale(window.scale_factor());
    let zero = ScaledPixels::from(0.);
    TransformationMatrix::unit()
        .translate(pivot)
        .rotate(radians(std::f32::consts::FRAC_PI_4))
        .translate(point(zero - pivot.x, zero - pivot.y))
}

impl QiroApp {
    /// A gift's symbol standing still, every pixel in `ink`.
    pub(super) fn gift_symbol_still(
        &self,
        sticker: &StickerContent,
        ink: u32,
        cx: &mut Context<Self>,
    ) -> Option<Arc<RenderImage>> {
        self.sticker_still(sticker, SYMBOL * COVER_SCALE.1, Some(ink), cx)
    }

    /// The first frame of a sticker, in its own colours or all in `ink`.
    pub(super) fn sticker_still(
        &self,
        sticker: &StickerContent,
        side: f32,
        ink: Option<u32>,
        cx: &mut Context<Self>,
    ) -> Option<Arc<RenderImage>> {
        let tint = ink.map(|ink| {
            let [_, r, g, b] = ink.to_be_bytes();
            Tint::Fill([b, g, r])
        });
        let ask = ViewAsk::sticker(
            sticker.file_id,
            sticker.format,
            panel_sticker_head(sticker.file_id),
            PlayMode::At(std::time::Duration::ZERO),
            side,
        )
        .tinted(tint);
        self.sticker_view(ask, cx)?.frame_now()
    }

    /// The look of a backdrop with its symbol; `None` without colours.
    pub(super) fn gift_look(
        &self,
        symbol: &GiftAttribute,
        backdrop: &GiftBackdrop,
        cx: &mut Context<Self>,
    ) -> Option<GiftLook> {
        (backdrop.center != 0 || backdrop.edge != 0).then(|| GiftLook {
            center: backdrop.center,
            edge: backdrop.edge,
            ink: backdrop.symbol,
            symbol: symbol
                .sticker
                .as_ref()
                .and_then(|sticker| self.gift_symbol_still(sticker, backdrop.symbol, cx)),
        })
    }

    /// The look of a received gift; `None` for a plain one.
    pub(super) fn gift_info_look(
        &self,
        gift: &GiftInfo,
        cx: &mut Context<Self>,
    ) -> Option<GiftLook> {
        let collectible = gift.collectible.as_deref()?;
        self.gift_look(&collectible.symbol, &collectible.backdrop, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::{COVER_PATTERN, Place, symbols};
    use gpui_kit::{Bounds, black, point, px, size};
    use std::prelude::v1::test;

    #[test]
    fn the_pattern_stays_on_a_cover_and_runs_over_a_tiles_sides() {
        let cover = Bounds::new(point(px(10.), px(20.)), size(px(364.), px(204.)));
        let placed: Vec<_> = symbols(Place::Cover(black()), cover).collect();
        assert_eq!(placed.len(), 18);
        for (square, _) in &placed {
            assert!(square.left() > cover.left() && square.right() < cover.right());
            assert!(square.bottom() < cover.top() + px(COVER_PATTERN + 16.));
        }
        let tile = Bounds::new(point(px(0.), px(0.)), size(px(108.), px(108.)));
        let cut = symbols(Place::Tile, tile)
            .filter(|(square, _)| square.right() < px(0.) || square.left() > px(108.))
            .count();
        // The outermost pairs fall outside a tile, the rest around its sticker.
        assert!(cut > 0 && cut < 18, "{cut} outside");
    }
}
