//! The SoundCloud account card over «Библиотека» and «Плейлисты».
use super::login::{Account, Sync};
use super::*;
use crate::ui::pressable::PressableDiv as _;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;

impl QiroApp {
    pub(super) fn soundcloud_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let playlists = self.music.place.page == Page::Tab(Tab::Playlists);
        let (title, note, avatar) = match &self.music.account {
            Account::Out => (
                tr(keys::Q_MUSIC_CONNECT),
                SharedString::from(if playlists {
                    tr(keys::Q_MUSIC_CONNECT_ABOUT_PLAYLISTS)
                } else {
                    tr(keys::Q_MUSIC_CONNECT_ABOUT)
                }),
                None,
            ),
            Account::SigningIn { .. } => (
                tr(keys::Q_MUSIC_CONNECT),
                tr(keys::Q_MUSIC_SIGNING_IN).into(),
                None,
            ),
            Account::In { info, sync } => {
                let note = match sync {
                    Sync::Loading { .. } => tr(keys::Q_MUSIC_REFRESHING).into(),
                    Sync::Failed(text) => text.clone(),
                    Sync::Done {
                        likes,
                        playlists: sets,
                    } if !info.username.is_empty() => {
                        let (key, count) = if playlists {
                            (keys::Q_MUSIC_PLAYLISTS_NOTE, sets)
                        } else {
                            (keys::Q_MUSIC_LIKES_NOTE, likes)
                        };
                        tr_with(
                            key,
                            &[("name", &info.username), ("count", &count.to_string())],
                        )
                        .into()
                    }
                    Sync::Done { .. } | Sync::Stale => tr(keys::Q_MUSIC_CONNECTED).into(),
                };
                ("SoundCloud", note, Some(info.avatar.clone()))
            }
        };
        let signed_in = self.music.account.is_signed_in();
        let picture = avatar.and_then(|url| self.music_cover(&url, cx));
        let look = self.music_theme(cx);
        let theme = &*look;
        let orange: Hsla = crate::ui::chat_theme::soundcloud_mark().into();
        let badge = div()
            .size(px(44.))
            .flex_none()
            .rounded_full()
            .overflow_hidden()
            .bg(orange)
            .flex()
            .items_center()
            .justify_center()
            .child(match &picture {
                Some(path) => covers::cover_box(Some(path), 44., 22., theme).into_any_element(),
                None => Icon::empty()
                    .path("icons/soundcloud.svg")
                    .size(px(22.))
                    .text_color(gpui_kit::white())
                    .into_any_element(),
            });
        let head = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(14.))
            .h(px(72.))
            .child(badge)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(15.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(theme.muted_foreground)
                            .child(note),
                    ),
            );
        let (fill, over) = (theme.secondary, theme.secondary_hover);
        let button = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .flex_1()
                .h(px(40.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(fill)
                .hover(move |s| s.bg(over))
                .cursor_pointer()
                .role(Role::Button)
                .aria_label(label)
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(label)
        };
        let card = div()
            .id("soundcloud-card")
            .rounded(px(22.))
            .bg(theme.popover)
            .overflow_hidden()
            .child(head)
            .when(signed_in, |card| {
                card.child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .px(px(14.))
                        .pb(px(14.))
                        .child(
                            button("soundcloud-refresh", tr(keys::Q_MUSIC_REFRESH))
                                .on_click(cx.listener(|this, _, _, cx| this.sync_soundcloud(cx))),
                        )
                        .child(
                            button("soundcloud-leave", tr(keys::SETTINGS_DISCONNECT))
                                .on_click(cx.listener(|this, _, _, cx| this.leave_soundcloud(cx))),
                        ),
                )
            });
        let card = if signed_in {
            card
        } else {
            card.cursor_pointer()
                .role(Role::Button)
                .aria_label(tr(keys::Q_MUSIC_CONNECT))
                .pressable(theme)
                .on_click(cx.listener(|this, _, _, cx| this.start_soundcloud_login(cx)))
        };
        div()
            .pt(px(4.))
            .pb(px(8.))
            .px(px(12.))
            .child(card)
            .into_any_element()
    }
}
