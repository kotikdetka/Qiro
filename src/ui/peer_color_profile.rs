//! The Profile tab of the color box, laid out like mokaGram's "Color
//! preview": the cover exactly as the profile will show it, the color
//! circles, the background emoji row, Reset, and the collectibles that
//! can dress the cover.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::pressable::PressableDiv;
use gpui_kit::assets::IconName;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::peer_color::PeerColorDraft;

/// mokaGram's color circles: 34 px, 2 px ring with a 2 px gap when chosen.
const SWATCH: f32 = 34.;
/// The preview's photo.
const PREVIEW_PHOTO: f32 = 72.;
/// The preview's avatar centre: its 76 px ringed photo, name and status
/// (about 125 px) centred in the 150 px card.
const PREVIEW_AVATAR_CENTRE_Y: f32 = 50.;

impl QiroApp {
    /// The cover as your profile will show it with `draft`.
    pub(super) fn peer_color_profile_preview(
        &self,
        draft: PeerColorDraft,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let session = self.session();
        let me = session.and_then(|s| s.my_user_id.and_then(|id| s.user(id)));
        let name = me.map(|u| u.display_name()).unwrap_or_default();
        let photo = session
            .zip(me)
            .and_then(|(s, u)| s.user_photo_path(u.id))
            .map(std::path::Path::new);
        let status = me.map(|user| {
            let now = qiro::local_time::now_unix();
            qiro::profile_cover::status_line_full(user, now, qiro::local_time::utc_offset_at(now))
        });
        let badge = me.filter(|u| u.is_premium).map(|user| {
            match (user.emoji_status_id != 0)
                .then(|| self.status_still(user.emoji_status_id))
                .flatten()
            {
                Some(glyph) => super::status_emoji::status_element(glyph),
                None => super::status_emoji::status_star(gpui_kit::white()),
            }
        });
        let look = self.cover_look(draft.profile_color_id, draft.profile_emoji_id);
        let pattern = look.and_then(|look| self.cover_pattern(look, PREVIEW_AVATAR_CENTRE_Y));
        let card = div()
            .w_full()
            .h(px(150.))
            .rounded(px(16.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .bg(cx.theme().muted);
        let card = match look {
            Some(look) => {
                super::profile_cover::paint_cover(card, look, PREVIEW_AVATAR_CENTRE_Y, pattern)
            }
            None => card,
        };
        card.child(
            div()
                .rounded_full()
                .border_2()
                .border_color(gpui_kit::white().opacity(0.6))
                .child(super::chat_row::chat_avatar(&name, photo, PREVIEW_PHOTO)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(div().font_semibold().child(name))
                .children(badge),
        )
        .children(status.map(|status| div().text_size(px(13.)).opacity(0.8).child(status)))
        .id("peer-color-preview-profile")
        .role(Role::Group)
        .aria_label(tr(keys::Q_MISC_PROFILE_PREVIEW))
        .into_any_element()
    }

    /// The color circles: a palette of two colors shows both halves.
    pub(super) fn peer_color_profile_swatches(
        &self,
        selected: i32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let dark = super::chat_theme::is_dark_palette();
        let colors: Vec<(i32, u32, u32)> = self
            .session()
            .map(|s| {
                s.chats_state
                    .available_accent_color_ids
                    .iter()
                    .filter_map(|id| {
                        let color = s
                            .chats_state
                            .profile_accent_colors
                            .iter()
                            .find(|c| c.id == *id)?;
                        let list = if dark && !color.dark_colors.is_empty() {
                            &color.dark_colors
                        } else {
                            &color.light_colors
                        };
                        let first = *list.first()?;
                        Some((*id, first, list.get(1).copied().unwrap_or(first)))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let ring = cx.theme().foreground;
        let mut row = div()
            .id("peer-color-profile-row")
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(px(10.))
            .role(Role::List);
        for (id, first, second) in colors {
            let on = id == selected;
            row = row.child(
                div()
                    .id(("peer-color-profile", id as u64))
                    .size(px(SWATCH))
                    .rounded_full()
                    .p(px(2.))
                    .border_2()
                    .border_color(if on {
                        ring
                    } else {
                        Hsla::from(rgba(0x0000_0000))
                    })
                    .cursor_pointer()
                    .role(Role::Button)
                    .tab_index(0)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit_peer_color(cx, |d, _| d.profile_color_id = id)
                    }))
                    .child(div().size_full().rounded_full().bg(linear_gradient(
                        135.,
                        linear_color_stop(rgb(first), 0.5),
                        linear_color_stop(rgb(second), 0.5),
                    ))),
            );
        }
        row.into_any_element()
    }

    /// "Background emoji": its current icon on the right; a click shows or
    /// hides the icons under it.
    pub(super) fn peer_color_emoji_row(&self, selected: i64, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("peer-color-emoji-row")
            .flex()
            .items_center()
            .gap_3()
            .w_full()
            .px_3()
            .py_2()
            .rounded(px(14.))
            .pressable(cx.theme())
            .role(Role::Button)
            .tab_index(0)
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(dialog) = this.dialogs.peer_color_dialog.as_mut() {
                    dialog.emoji_grid = !dialog.emoji_grid;
                }
                cx.notify();
            }))
            .child(crate::ui::pressable::row_icon(IconName::Sticker).text_color(cx.theme().primary))
            .child(
                div()
                    .flex_1()
                    .text_color(cx.theme().primary)
                    .child(tr(keys::SETTINGS_COLOR_PROFILE_EMOJI)),
            )
            .when(selected != 0, |this| {
                this.child(self.peer_color_icon_visual(selected, 22.))
            })
            .into_any_element()
    }

    /// The accent-colored "Reset profile color" link.
    pub(super) fn peer_color_reset_link(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("peer-color-profile-reset")
            .px_3()
            .py_1()
            .rounded(px(10.))
            .text_color(cx.theme().primary)
            .pressable(cx.theme())
            .role(Role::Button)
            .tab_index(0)
            .on_click(cx.listener(|this, _, _, cx| {
                this.edit_peer_color(cx, |d, _| {
                    d.profile_color_id = -1;
                    d.profile_emoji_id = 0;
                });
            }))
            .child(tr(keys::Q_MISC_RESET_PROFILE_COLOR))
            .into_any_element()
    }

    /// The collectibles block: the gifts, or mokaGram's empty note.
    pub(super) fn peer_color_cover_gifts(&self, worn: i64, cx: &mut Context<Self>) -> AnyElement {
        let has = self.session().is_some_and(|s| {
            s.users_state
                .wearable_gifts
                .items()
                .iter()
                .any(|gift| gift.gift.colors.is_some())
        });
        if has {
            return self.peer_color_gift_row(worn, cx);
        }
        super::pressable::panel_card(cx)
            .items_center()
            .p_4()
            .child(
                div()
                    .text_sm()
                    .text_center()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(keys::Q_MISC_NO_COVER_GIFTS)),
            )
            .into_any_element()
    }

    /// The whole Profile tab under the tabs; `icons` is (loading, failed).
    pub(super) fn peer_color_profile_panel(
        &self,
        draft: PeerColorDraft,
        emoji_grid: bool,
        tabs: Div,
        icons: (bool, bool),
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let muted = cx.theme().muted_foreground;
        let note = |text: &'static str| {
            div()
                .px_3()
                .text_size(px(13.))
                .text_color(muted)
                .child(text)
        };
        let mut card = super::pressable::panel_card(cx)
            .p_3()
            .gap_3()
            .child(self.peer_color_profile_swatches(draft.profile_color_id, cx))
            .child(self.peer_color_emoji_row(draft.profile_emoji_id, cx));
        if emoji_grid {
            card = card
                .child(self.peer_color_icon_grid(draft.profile_emoji_id, cx))
                .when(icons.0, |this| {
                    this.child(crate::ui::scroll_load::waiting_block(
                        "peer-color-icons-loading",
                    ))
                })
                .when(icons.1, |this| {
                    this.child(note(tr(keys::Q_MISC_COULD_NOT_LOAD_ICONS_REOPEN)))
                })
                .child(note(tr(keys::Q_MISC_CHOOSE_AN_ICON_TO_REPEAT_2)));
        }
        if draft.profile_color_id != -1 || draft.profile_emoji_id != 0 {
            card = card.child(div().flex().child(self.peer_color_reset_link(cx)));
        }
        card = card.child(note(tr(keys::Q_MISC_THIS_COLOR_WILL_BE_USED)));
        div()
            .id("peer-color-panel")
            .flex()
            .flex_col()
            .gap_3()
            .child(tabs)
            .child(self.peer_color_profile_preview(draft, cx))
            .child(card)
            .child(self.peer_color_cover_gifts(draft.gift_colors_id, cx))
    }
}
