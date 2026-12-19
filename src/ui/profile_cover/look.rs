//! A profile's chosen cover (Telegram `profile_accent_color_id` and
//! `profile_background_custom_emoji_id`): the color as a top-to-bottom
//! gradient and the emoji repeated over it. The profile panel and the
//! color box's preview draw it the same way.
#![deny(clippy::indexing_slicing)]

use super::super::app::QiroApp;
use gpui_kit::*;
use std::path::PathBuf;

/// The cover's colors (`0xRRGGBB`, top and bottom) and its emoji (0: none).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct CoverLook {
    pub(in crate::ui) top: u32,
    pub(in crate::ui) bottom: u32,
    pub(in crate::ui) emoji_id: i64,
}

/// The pattern's grid (measured on mokaGram's cover): one emoji every
/// `STEP_X` px, rows `STEP_Y` apart, every other row shifted half a step.
const STEP_X: f32 = 44.;
const STEP_Y: f32 = 30.;
const ICON: f32 = 16.;
const COLUMNS: usize = 14;
const ROWS: usize = 14;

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
        let (top, bottom) = color.cover_rgb(super::super::chat_theme::is_dark_palette())?;
        Some(CoverLook {
            top,
            bottom,
            emoji_id,
        })
    }

    /// The cover a person chose; a worn gift's backdrop wins over it.
    pub(in crate::ui) fn user_cover_look(&self, user_id: i64) -> Option<CoverLook> {
        let user = self.session()?.user(user_id)?;
        if user.gift_backdrop.is_some() {
            return None;
        }
        self.cover_look(
            user.profile_accent_color_id,
            user.profile_background_custom_emoji_id,
        )
    }

    /// The person's cover is colored: by a gift or by their profile color.
    pub(in crate::ui) fn user_cover_tinted(&self, user_id: i64) -> bool {
        self.session()
            .and_then(|s| s.user(user_id))
            .is_some_and(|u| u.gift_backdrop.is_some())
            || self.user_cover_look(user_id).is_some()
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
        self.panel_still(&item)
    }

    /// The emoji repeated over the whole cover: a layer to put first in a
    /// `relative` box that clips its overflow.
    pub(in crate::ui) fn cover_pattern(&self, emoji_id: i64) -> Option<AnyElement> {
        if emoji_id <= 0 {
            return None;
        }
        let path = self.cover_emoji_path(emoji_id)?;
        let mut layer = div().absolute().inset_0().opacity(0.3);
        for row in 0..ROWS {
            let shift = if row % 2 == 1 { STEP_X / 2. } else { 0. };
            for column in 0..COLUMNS {
                layer = layer.child(
                    img(path.clone())
                        .absolute()
                        .left(px(column as f32 * STEP_X + shift - ICON))
                        .top(px(row as f32 * STEP_Y))
                        .size(px(ICON))
                        .object_fit(ObjectFit::Contain),
                );
            }
        }
        Some(layer.into_any_element())
    }
}

/// `card` painted with the cover: its gradient, white text, and the
/// pattern under everything else it holds.
pub(in crate::ui) fn paint_cover(card: Div, look: CoverLook, pattern: Option<AnyElement>) -> Div {
    card.relative()
        .overflow_hidden()
        .text_color(gpui_kit::white())
        .bg(linear_gradient(
            180.,
            linear_color_stop(rgb(look.top), 0.),
            linear_color_stop(rgb(look.bottom), 1.),
        ))
        .children(pattern)
}
