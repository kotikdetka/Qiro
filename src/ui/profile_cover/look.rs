//! A profile's chosen cover (Telegram `profile_accent_color_id` and
//! `profile_background_custom_emoji_id`): the color as a glow around the
//! avatar and the emoji repeated over it. The profile panel and the
//! color box's preview draw it the same way.
#![deny(clippy::indexing_slicing)]

use super::super::app::QiroApp;
use super::super::chat_theme::is_dark_palette;
use super::super::profile_panels::action_row::ProfilePeer;
use gpui_kit::*;
use qiro::telegram::envelope::WornGift;
use qiro::theme_colorize::contrast;
use std::path::PathBuf;
use std::sync::Arc;

/// The cover's colors (`0xRRGGBB`, around the avatar and at the edges) and the emoji over it
/// (0: none).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct CoverLook {
    center: u32,
    pub(in crate::ui) edge: u32,
    emoji_id: i64,
    ink: PatternInk,
}

/// The one color the pattern's emoji is repainted in (mokaGram
/// `CalculatePatternColors`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct PatternInk {
    rgb: u32,
    alpha: f32,
}

impl PatternInk {
    /// Over a profile color: mokaGram fills the emoji black at 0.8.
    const COLORED: Self = Self { rgb: 0, alpha: 0.8 };

    /// Over the plain card: grey.
    fn bare(dark: bool) -> Self {
        Self {
            rgb: if dark { 0x808080 } else { 0x4d4d4d },
            alpha: 0.6,
        }
    }

    /// Over a worn gift: its symbol color, darkened where that stands out
    /// more from the backdrop.
    fn gift(gift: &WornGift, dark: bool) -> Self {
        let keep = if dark { 115 } else { 95 };
        let shade = |shift: u32| ((gift.symbol >> shift & 0xff) * keep / 255) << shift;
        let darker = shade(16) | shade(8) | shade(0);
        let rgb = if contrast(darker, gift.edge) > contrast(gift.symbol, gift.edge) {
            darker
        } else {
            gift.symbol
        };
        Self { rgb, alpha: 1. }
    }
}

/// mokaGram `GenerateAnimatedPattern`: 18 emoji in four rings around an
/// 80 px avatar, as (dx, dy) from its centre and size. Its paddings
/// (24, 16, 8, 12, 48, 96) are taken at 0.8, as there.
const RINGS: [(f32, f32, f32); 18] = [
    (0., -59.2, 20.),
    (0., 59.2, 20.),
    (-52.8, -26.4, 23.),
    (52.8, -26.4, 18.),
    (-52.8, 26.4, 24.),
    (48.8, 26.4, 24.),
    (-78.4, 0., 19.),
    (78.4, 0., 19.),
    (-39.2, -68.8, 17.),
    (39.2, -68.8, 17.),
    (-39.2, 68.8, 20.),
    (39.2, 68.8, 20.),
    (-84.8, -49.6, 20.),
    (84.8, -49.6, 19.),
    (-84.8, 49.6, 21.),
    (84.8, 49.6, 18.),
    (-116.8, 0., 19.),
    (116.8, 0., 19.),
];
/// The profile panel's avatar centre: 24 px top padding plus half of 80.
pub(in crate::ui) const PANEL_AVATAR_CENTRE_Y: f32 = 64.;
/// How far from the avatar's centre the rings fade to the field's strength.
const FADE: f32 = 160.;
/// The strength of the emoji that fill the rest of the header.
const FIELD_STRENGTH: f32 = 0.14;
/// The field's step across and down; every other row is shifted by half.
const FIELD_STEP: (f32, f32) = (52., 40.);

/// Every emoji of the header as (dx, dy) from the avatar's centre, size and
/// opacity: the rings, then a faint field out to the edges of a header up
/// to 520 px wide, clipped by the card.
fn pattern_points() -> Vec<(f32, f32, f32, f32)> {
    let strength = |dx: f32, dy: f32| ((1. - dx.hypot(dy) / FADE) * 0.5).max(FIELD_STRENGTH);
    let mut points: Vec<_> = RINGS
        .iter()
        .map(|&(dx, dy, size)| (dx, dy, size, strength(dx, dy)))
        .collect();
    for row in -1_i8..=6 {
        let dy = f32::from(row) * FIELD_STEP.1;
        let shift = if row % 2 == 0 { 0. } else { FIELD_STEP.0 / 2. };
        for column in -5_i8..=5 {
            let dx = f32::from(column) * FIELD_STEP.0 + shift;
            // The rings own the middle.
            if dx.abs() > 136. || dy.abs() > 84. {
                points.push((dx, dy, 18., FIELD_STRENGTH));
            }
        }
    }
    points
}

impl QiroApp {
    /// The cover for profile color `color_id` (-1: none) and emoji.
    pub(in crate::ui) fn cover_look(&self, color_id: i32, emoji_id: i64) -> Option<CoverLook> {
        if color_id < 0 {
            return None;
        }
        let color = self
            .session()?
            .chats_state
            .profile_accent_colors
            .iter()
            .find(|color| color.id == color_id)?;
        // The first color lies at the edges, the second behind the avatar.
        let (edge, center) = color.cover_rgb(is_dark_palette())?;
        Some(CoverLook {
            center,
            edge,
            emoji_id,
            ink: PatternInk::COLORED,
        })
    }

    /// The cover `peer` chose; a worn gift's backdrop wins over it.
    pub(in crate::ui) fn peer_cover_look(&self, peer: ProfilePeer) -> Option<CoverLook> {
        let (gift, color_id, emoji_id) = self.peer_cover_choice(peer)?;
        match gift {
            Some(gift) => Some(CoverLook {
                center: gift.center,
                edge: gift.edge,
                emoji_id: gift.pattern_id,
                ink: PatternInk::gift(gift, is_dark_palette()),
            }),
            None => self.cover_look(color_id, emoji_id),
        }
    }

    /// The worn gift, the profile color and the profile emoji of `peer`.
    fn peer_cover_choice(&self, peer: ProfilePeer) -> Option<(Option<&WornGift>, i32, i64)> {
        let session = self.session()?;
        match peer {
            ProfilePeer::User(id) => session.user(id).map(|user| {
                (
                    user.worn_gift.as_ref(),
                    user.profile_accent_color_id,
                    user.profile_background_custom_emoji_id,
                )
            }),
            ProfilePeer::Chat(id) => session.chats_state.chat_looks.get(&id.0).map(|look| {
                (
                    look.worn_gift.as_ref(),
                    look.profile_accent_color_id,
                    look.profile_background_custom_emoji_id,
                )
            }),
        }
    }

    /// The collectible `peer` wears as their emoji status.
    pub(in crate::ui) fn worn_gift(&self, peer: ProfilePeer) -> Option<&WornGift> {
        self.peer_cover_choice(peer)?.0
    }

    /// The peer's cover is colored: by a gift or by their profile color.
    pub(in crate::ui) fn cover_tinted(&self, peer: ProfilePeer) -> bool {
        self.peer_cover_look(peer).is_some()
    }

    /// `card` painted with the cover of `peer`; without a color only the
    /// emoji shows, grey on the plain card.
    pub(in crate::ui) fn paint_peer_cover(&self, card: Div, peer: ProfilePeer) -> Div {
        if let Some(look) = self.peer_cover_look(peer) {
            return paint_cover(
                card,
                look,
                PANEL_AVATAR_CENTRE_Y,
                self.cover_pattern(look, PANEL_AVATAR_CENTRE_Y),
            );
        }
        let emoji_id = self.peer_cover_choice(peer).map_or(0, |(_, _, id)| id);
        let ink = PatternInk::bare(is_dark_palette());
        card.relative()
            .overflow_hidden()
            .children(self.pattern_layer(emoji_id, ink, PANEL_AVATAR_CENTRE_Y))
    }

    /// The still picture of custom emoji `id`, once it has downloaded.
    fn cover_emoji_path(&self, id: i64) -> Option<PathBuf> {
        let session = self.session()?;
        let item = session
            .stickers
            .emoji
            .custom_emoji_stickers
            .lookup(id)
            .or_else(|| {
                session
                    .users_state
                    .background_emoji_icons
                    .items()
                    .iter()
                    .find(|item| item.custom_emoji_id == Some(id))
            })?
            .clone();
        self.panel_still_path(&item)
    }

    /// The emoji over the whole header, around the avatar whose centre is
    /// `centre_y` px from the top: a layer to put first in a `relative`
    /// box that clips its overflow.
    pub(in crate::ui) fn cover_pattern(
        &self,
        look: CoverLook,
        centre_y: f32,
    ) -> Option<AnyElement> {
        self.pattern_layer(look.emoji_id, look.ink, centre_y)
    }

    fn pattern_layer(&self, emoji_id: i64, ink: PatternInk, centre_y: f32) -> Option<AnyElement> {
        if emoji_id <= 0 {
            return None;
        }
        let path = self.cover_emoji_path(emoji_id)?;
        let [_, r, g, b] = ink.rgb.to_be_bytes();
        // shortcut: every emoji is repainted; one that keeps its own colors
        // shows as a silhouette until `needs_repainting` is parsed.
        let glyph = super::super::reply_pattern::tinted_glyph(path, [r, g, b]);
        // A zero-size anchor at the avatar's centre, half way across.
        let anchor = div()
            .absolute()
            .left(relative(0.5))
            .top(px(centre_y))
            .children(
                pattern_points()
                    .into_iter()
                    .map(|(dx, dy, size, strength)| {
                        img(glyph.clone())
                            .absolute()
                            .left(px(dx - size / 2.))
                            .top(px(dy - size / 2.))
                            .size(px(size))
                            .opacity(strength * ink.alpha)
                            .object_fit(ObjectFit::Contain)
                    }),
            );
        Some(div().absolute().inset_0().child(anchor).into_any_element())
    }
}

/// The glow behind the avatar reaches this far from its centre.
/// shortcut: a fixed size, Telegram Desktop takes half the header's height.
const GLOW_RADIUS: u32 = 140;

/// `center` fading into `edge` (`Ui::CreateTopBgGradient`), cached per pair:
/// GPUI has no radial gradient of its own.
fn cover_glow(center: u32, edge: u32) -> Option<Arc<RenderImage>> {
    use super::super::lru::Lru;
    use std::cell::RefCell;
    thread_local! {
        static CACHE: RefCell<Lru<(u32, u32), Arc<RenderImage>>> = RefCell::new(Lru::new(8));
    }
    let key = (center, edge);
    if let Some(hit) = CACHE.with(|cache| cache.try_borrow_mut().ok()?.get(&key)) {
        return Some(hit);
    }
    let glow = glow_image(center, edge, 2 * GLOW_RADIUS, 0.);
    // Retired once the borrow is over: that calls into another module.
    let evicted = CACHE.with(|cache| cache.try_borrow_mut().ok()?.insert(key, glow.clone()));
    if let Some(old) = evicted {
        super::super::image_budget::retire_all([old]);
    }
    Some(glow)
}

/// A `side` px square with `center` in its middle fading into `edge` at
/// `margin` px from its sides.
pub(in crate::ui) fn glow_image(
    center: u32,
    edge: u32,
    side: u32,
    margin: f32,
) -> Arc<RenderImage> {
    let middle = side as f32 / 2.;
    let radius = middle - margin;
    let mut image = image::RgbaImage::new(side, side);
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let away = (x as f32 + 0.5 - middle).hypot(y as f32 + 0.5 - middle);
        let t = (away / radius).min(1.);
        let mix = |shift: u32| {
            let (a, b) = (center >> shift & 0xff, edge >> shift & 0xff);
            (a as f32 + (b as f32 - a as f32) * t).round() as u8
        };
        // BGRA for GPUI.
        *pixel = image::Rgba([mix(0), mix(8), mix(16), 255]);
    }
    Arc::new(RenderImage::new(smallvec::SmallVec::from_buf([
        image::Frame::new(image),
    ])))
}

/// `card` painted with the cover: the glow around the avatar whose centre
/// is `centre_y` px from the top, white text, and the pattern under
/// everything else it holds.
pub(in crate::ui) fn paint_cover(
    card: Div,
    look: CoverLook,
    centre_y: f32,
    pattern: Option<AnyElement>,
) -> Div {
    let radius = GLOW_RADIUS as f32;
    card.relative()
        .overflow_hidden()
        .text_color(gpui_kit::white())
        .bg(rgb(look.edge))
        .children(cover_glow(look.center, look.edge).map(|glow| {
            img(glow)
                .absolute()
                .left(relative(0.5))
                .ml(px(-radius))
                .top(px(centre_y - radius))
                .size(px(2. * radius))
        }))
        .children(pattern)
}

#[cfg(test)]
mod tests {
    use super::{FIELD_STRENGTH, PatternInk, pattern_points};
    use qiro::telegram::envelope::WornGift;

    #[test]
    fn the_pattern_reaches_the_edges_and_fades_away_from_the_avatar() {
        let points = pattern_points();
        assert!(points.iter().any(|p| p.0 < -200.) && points.iter().any(|p| p.0 > 200.));
        assert!(points.iter().any(|p| p.1 > 200.));
        assert!(points[0].3 > 0.3, "next to the avatar");
        assert!(points.iter().all(|p| (FIELD_STRENGTH..0.5).contains(&p.3)));
    }

    #[test]
    fn a_gift_symbol_is_darkened_only_when_it_shows_better() {
        let gift = |edge| WornGift {
            center: edge,
            edge,
            symbol: 0x808080,
            pattern_id: 1,
            id: 0,
            title: String::new(),
            name: String::new(),
            text: 0,
        };
        assert_eq!(PatternInk::gift(&gift(0xffffff), true).rgb, 0x393939);
        assert_eq!(PatternInk::gift(&gift(0x000000), true).rgb, 0x808080);
    }
}
