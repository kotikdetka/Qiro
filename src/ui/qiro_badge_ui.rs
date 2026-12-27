//! The Qiro badge on screen (`qiro::qiro_badge`): the mark left of a name,
//! the line in the profile, and the timer that keeps the list fresh.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::chat_row::two_tone_badge;
use super::chat_theme::{accent_strong, text_on_fill};
use super::chat_theme::{qiro_badge_blue, qiro_badge_gold, qiro_badge_grey, qiro_badge_violet};
use super::status_emoji::{StatusGlyph, StatusSurface, status_element};
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::qiro_badge::{Badge, Level, Shape, badge};
use std::time::Duration;

const REFRESH_EVERY: Duration = Duration::from_secs(5 * 60);

/// A person's badge and its emoji, once that has loaded.
pub(super) struct BadgeFace {
    badge: Badge,
    emoji: Option<StatusGlyph>,
}

impl QiroApp {
    /// The badge of `user_id` (a private chat's id is the person's), `None`
    /// without one and on Saved Messages, which is a chat and not a person.
    pub(super) fn qiro_badge(
        &self,
        surface: StatusSurface,
        user_id: i64,
        cx: &mut Context<Self>,
    ) -> Option<BadgeFace> {
        let badge = badge(user_id)?;
        if surface != StatusSurface::Profile
            && self
                .session()
                .is_some_and(|s| s.is_saved_messages(ChatId(user_id)))
        {
            return None;
        }
        let emoji = badge
            .emoji()
            .and_then(|id| self.status_glyph(surface, ("qiro-badge", user_id), id, cx));
        Some(BadgeFace { badge, emoji })
    }

    /// The badge left of the name in a row of search results.
    pub(super) fn list_qiro_badge(
        &self,
        chat: ChatId,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.qiro_badge(StatusSurface::ListRow, chat.0, cx)
            .map(|face| qiro_badge_element(face, None))
    }

    /// Asks for the list now and again every few minutes. The app holds the
    /// one task, so each round replaces the last and closing the app ends it.
    pub(super) fn keep_badges_fresh(&mut self, cx: &mut Context<Self>) {
        self.preferences.badge_refresh = Some(cx.spawn(async move |this, cx| {
            let changed = cx
                .background_spawn(async { qiro::qiro_badge::refresh() })
                .await;
            if changed {
                let _ = this.update(cx, |_, cx| cx.notify());
            }
            cx.background_executor().timer(REFRESH_EVERY).await;
            let _ = this.update(cx, |this, cx| this.keep_badges_fresh(cx));
        }));
    }
}

/// The badge left of a name. `on_fill`: the text and the fill of a row
/// filled with the accent.
pub(super) fn qiro_badge_element(face: BadgeFace, on_fill: Option<(Hsla, Hsla)>) -> AnyElement {
    if let Some(emoji) = face.emoji {
        return status_element(emoji);
    }
    let shape = face.badge.shape;
    let own = match (&face.badge.level, shape) {
        (Level::Supporter, _) => qiro_badge_grey(),
        (_, Shape::Mark | Shape::Circle | Shape::Tile | Shape::Bubble) => qiro_badge_blue(),
        (_, Shape::Seal | Shape::Shield) => qiro_badge_violet(),
        (_, Shape::Comb | Shape::Spark) => qiro_badge_gold(),
    };
    let (tint, inner) = on_fill.unwrap_or((own.into(), text_on_fill().into()));
    let (plate, mark) = match shape {
        Shape::Mark => ("icons/qiro-badge-mark.svg", None),
        Shape::Spark => ("icons/qiro-badge-spark.svg", None),
        Shape::Circle => (
            "icons/qiro-badge-circle.svg",
            Some("icons/qiro-badge-circle-q.svg"),
        ),
        Shape::Tile => (
            "icons/qiro-badge-tile.svg",
            Some("icons/qiro-badge-tile-q.svg"),
        ),
        Shape::Seal => (
            "icons/qiro-badge-seal.svg",
            Some("icons/qiro-badge-seal-q.svg"),
        ),
        Shape::Shield => (
            "icons/qiro-badge-shield.svg",
            Some("icons/qiro-badge-shield-q.svg"),
        ),
        Shape::Bubble => (
            "icons/qiro-badge-bubble.svg",
            Some("icons/qiro-badge-bubble-q.svg"),
        ),
        Shape::Comb => (
            "icons/qiro-badge-comb.svg",
            Some("icons/qiro-badge-comb-q.svg"),
        ),
    };
    two_tone_badge((plate, tint), mark.map(|mark| (mark, inner)))
}

/// The badge's line under the name in the profile; `on_cover`: the profile
/// has a coloured cover.
pub(super) fn qiro_badge_line(user_id: i64, on_cover: bool) -> Option<AnyElement> {
    let line = badge(user_id)?.caption().to_owned();
    let ink = if on_cover {
        gpui_kit::white().opacity(0.75)
    } else {
        accent_strong().into()
    };
    Some(
        div()
            .mt(px(2.))
            .max_w_full()
            .truncate()
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(ink)
            .child(super::bidi_line::name_line(line))
            .into_any_element(),
    )
}
