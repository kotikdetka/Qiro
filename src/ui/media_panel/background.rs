//! The emoji panel inside a profile screenshot's box: it picks the emoji of
//! the screenshot's background (Telegram Desktop `PeerQrEmojiPicker`), so
//! it wears the box's colors, numbers the picks and stays open.

use super::*;
use crate::ui::peer_qr::ProfilePick;
use qiro::peer_qr::state::{QrAction, QrToast};
use qiro::peer_qr::theme::ThemeEmoji;

/// tdesktop `peerQrEmojiBadge`: the circle with a pick's number.
const BADGE: f32 = 14.;
const BADGE_INSET: f32 = 6.;

/// The colors the panel's contents are drawn in.
#[derive(Clone, Copy)]
pub(in crate::ui) struct PanelInks {
    pub(super) text: Hsla,
    pub(super) weak: Hsla,
    /// A custom emoji that takes the text's color.
    pub(super) emoji: Hsla,
    pub(super) hover: Hsla,
    pub(super) chosen: Hsla,
    /// The search field's plate.
    pub(super) plate: Hsla,
    /// The space at a row's sides.
    pub(super) row_inset: Pixels,
}

impl PanelInks {
    pub(super) fn theme(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            text: theme.foreground,
            weak: theme.muted_foreground,
            emoji: crate::ui::chat_theme::text_primary().into(),
            hover: theme.accent,
            chosen: theme.accent,
            plate: theme.secondary,
            row_inset: px(8.),
        }
    }

    /// On a colored backdrop everything is a share of its ink.
    fn on_backdrop(ink: Hsla) -> Self {
        Self {
            text: ink,
            weak: ink.opacity(0.88),
            emoji: ink,
            hover: ink.opacity(0.08),
            chosen: ink.opacity(0.16),
            plate: ink.opacity(0.2),
            row_inset: px(5.),
        }
    }
}

impl QiroApp {
    /// The panel shows in a profile screenshot's box (or just closed there
    /// and still fades out).
    pub(super) fn panel_on_backdrop(&self) -> bool {
        let panel = &self.pickers.media_panel;
        panel.for_profile_background() || (!panel.is_open() && self.qr_is_profile())
    }

    pub(super) fn panel_inks(&self, cx: &App) -> PanelInks {
        if self.pickers.media_panel.for_editor() {
            return PanelInks {
                row_inset: px(8.),
                ..PanelInks::on_backdrop(gpui_kit::white())
            };
        }
        self.panel_on_backdrop()
            .then(|| self.qr_backdrop_ink())
            .flatten()
            .map_or_else(|| PanelInks::theme(cx), PanelInks::on_backdrop)
    }

    /// The number on `emoji` when the background has it.
    pub(super) fn profile_background_pick(
        &self,
        emoji: &ThemeEmoji,
        cx: &App,
    ) -> Option<AnyElement> {
        if !self.panel_on_backdrop() {
            return None;
        }
        let ProfilePick { number, shown } = self.qr_pick(emoji, !cx.reduce_motion())?;
        let side = BADGE * shown;
        let edge = px(BADGE_INSET - side / 2.);
        Some(
            div()
                .absolute()
                .top(edge)
                .right(edge)
                .size(px(side))
                .rounded_full()
                .bg(gpui_kit::black().opacity(0.6))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11. * shown))
                .line_height(px(side))
                .font_semibold()
                .text_color(gpui_kit::white())
                .child(number.to_string())
                .into_any_element(),
        )
    }

    /// An emoji chosen for the screenshot's background. `true` when the
    /// panel is open for it, so the pick goes nowhere else.
    pub(super) fn route_profile_background_emoji(
        &mut self,
        emoji: ThemeEmoji,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.pickers.media_panel.for_profile_background() {
            return false;
        }
        let locked = matches!(emoji, ThemeEmoji::Custom(_))
            && self.qr_pick(&emoji, false).is_none()
            && !self.session().is_some_and(|session| session.is_premium());
        if locked {
            self.show_qr_toast(QrToast::PremiumEmoji, cx);
        } else {
            self.qr_act(QrAction::ToggleEmoji(emoji), cx);
        }
        true
    }
}
