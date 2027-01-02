//! The profile screenshot's emoji panel: the shared emoji panel's contents
//! inside the box, with the picks in a strip at the bottom (Telegram
//! Desktop `PeerQrEmojiPicker`, `PicksStrip`): a click on one takes it off.
#![deny(clippy::indexing_slicing)]

use super::super::app::QiroApp;
use super::super::media_panel::{PanelMode, PanelTab};
use super::card::hsla;
use super::view_model::QrView;
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::peer_qr::appearance::{PeerQrColors, swatches};
use qiro::peer_qr::motion::ease_out_cubic;
use qiro::peer_qr::state::{QrAction, QrPanel};
use qiro::peer_qr::theme::ThemeEmoji;
use std::time::Instant;

/// tdesktop `peerQrEmojiStrip*`.
const STRIP_HEIGHT: f32 = 44.;
const STRIP_SKIP: f32 = 34.;
const STRIP_SIZE: f32 = 26.;
const STRIP_PADDING: f32 = 9.;
const STRIP_BOTTOM: f32 = 18.;
/// The cross that says a click takes the pick off.
const CROSS: f32 = 13.;
const CROSS_MARK: f32 = 9.;
/// tdesktop `kPickDuration`.
const PICK_MS: f64 = 110.;

/// An emoji the background has: its number in the order picked, and how
/// far its badge has grown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::ui) struct ProfilePick {
    pub(in crate::ui) number: usize,
    pub(in crate::ui) shown: f32,
}

/// How wide the strip of `count` picks is; a fraction while it grows.
fn strip_width(count: f32) -> f32 {
    2. * STRIP_PADDING + count * STRIP_SKIP
}

impl QiroApp {
    /// What is written on the open box's backdrop.
    pub(in crate::ui) fn qr_backdrop_ink(&self) -> Option<Hsla> {
        let open = self.peer_qr.open.as_ref()?;
        let swatches = swatches(
            self.session()
                .map(|session| session.users_state.peer_qr.backdrops.list.as_slice())
                .unwrap_or_default(),
        );
        let appearance = open.state.appearance(&swatches);
        let colors = PeerQrColors::compute(appearance.center, appearance.edge);
        Some(hsla(colors.foreground))
    }

    /// How far the last pick has come in, 1 once it is done.
    fn qr_pick_progress(&self, animate: bool) -> f32 {
        self.peer_qr
            .open
            .as_ref()
            .and_then(|open| open.swap.as_ref())
            .filter(|_| animate)
            .map_or(1., |swap| {
                let elapsed = Instant::now().saturating_duration_since(swap.started);
                ease_out_cubic((elapsed.as_secs_f64() * 1000. / PICK_MS).min(1.)) as f32
            })
    }

    pub(in crate::ui) fn qr_pick(&self, emoji: &ThemeEmoji, animate: bool) -> Option<ProfilePick> {
        let open = self.peer_qr.open.as_ref()?;
        let index = open.state.emoji().iter().position(|pick| pick == emoji)?;
        let fresh = open
            .swap
            .as_ref()
            .is_some_and(|swap| !swap.previous.contains(emoji));
        Some(ProfilePick {
            number: index + 1,
            shown: if fresh {
                self.qr_pick_progress(animate)
            } else {
                1.
            },
        })
    }

    /// Open the shared emoji panel's list with the box's emoji panel, and
    /// close it with it.
    pub(super) fn qr_sync_emoji_picker(&mut self, cx: &mut Context<Self>) {
        let wanted = self.qr_is_profile()
            && self
                .peer_qr
                .open
                .as_ref()
                .is_some_and(|open| open.state.panel == Some(QrPanel::Emoji));
        let open = self.pickers.media_panel.for_profile_background();
        if wanted && !open {
            self.open_media_panel(PanelTab::Emoji, cx);
            self.set_media_panel_mode(PanelMode::ProfileBackground);
        } else if open && !wanted {
            self.close_media_panel(cx);
        }
    }

    pub(super) fn qr_emoji_picker(&mut self, view: &QrView, cx: &mut Context<Self>) -> AnyElement {
        self.sync_media_panel_rows(cx);
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .child(self.media_panel_body(PanelTab::Emoji, cx))
            .children(self.qr_picks_strip(view, cx))
            .into_any_element()
    }

    /// The picks in their order, on a capsule over the list.
    fn qr_picks_strip(&self, view: &QrView, cx: &mut Context<Self>) -> Option<AnyElement> {
        let animate = !cx.reduce_motion();
        let open = self.peer_qr.open.as_ref()?;
        let picks = open.state.emoji();
        if picks.is_empty() {
            return None;
        }
        let progress = self.qr_pick_progress(animate);
        let count = picks.len() as f32;
        let before = open
            .swap
            .as_ref()
            .map_or(count, |swap| swap.previous.len() as f32);
        let width = strip_width(before + (count - before) * progress);
        let ink = hsla(view.colors.foreground);
        let center = hsla(view.appearance.center);
        let cells = picks.iter().enumerate().map(|(index, pick)| {
            let side = px(STRIP_SIZE * self.qr_pick(pick, animate).map_or(1., |pick| pick.shown));
            let glyph = match pick {
                ThemeEmoji::Plain(emoji) => crate::ui::emoji_sprites::glyph(emoji, side)
                    .map(|glyph| glyph.into_any_element()),
                ThemeEmoji::Custom(_) => self.qr_pick_image(pick).map(|(image, _)| {
                    img(ImageSource::Render(image))
                        .size(side)
                        .into_any_element()
                }),
            };
            let cross = div()
                .absolute()
                .top(px(5.))
                .right_0()
                .size(px(CROSS))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(ink)
                .text_color(center)
                .child(Icon::new(IconName::X).size(px(CROSS_MARK)));
            let emoji = pick.clone();
            div()
                .debug_selector(move || format!("peer-qr-pick-{index}"))
                .w(px(STRIP_SKIP))
                .h_full()
                .flex_none()
                .child(
                    Button::new(("peer-qr-pick", index))
                        .ghost()
                        .p_0()
                        .size_full()
                        .rounded_full()
                        .tooltip(tr(keys::BOX_REMOVE))
                        .accessibility_label(tr(keys::BOX_REMOVE))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.qr_act(QrAction::ToggleEmoji(emoji.clone()), cx);
                        }))
                        .child(
                            div()
                                .relative()
                                .size_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .children(glyph)
                                .child(cross),
                        ),
                )
        });
        let capsule = div()
            .debug_selector(|| "peer-qr-picks".into())
            // The emoji under the strip do not take its clicks; the wheel
            // still scrolls them.
            .block_mouse_except_scroll()
            .w(px(width))
            .h(px(STRIP_HEIGHT))
            .rounded_full()
            .overflow_hidden()
            .bg(center)
            .child(
                div()
                    .size_full()
                    .rounded_full()
                    .bg(ink.opacity(0.2))
                    .px(px(STRIP_PADDING))
                    .flex()
                    .children(cells),
            );
        Some(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(STRIP_BOTTOM))
                .flex()
                .justify_center()
                .child(capsule)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::strip_width;

    #[test]
    fn the_strip_grows_by_one_cell_a_pick() {
        assert_eq!(strip_width(1.), 52.);
        assert_eq!(strip_width(4.) - strip_width(3.), 34.);
    }
}
