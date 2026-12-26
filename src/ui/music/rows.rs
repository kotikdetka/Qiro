//! The rows of the player's lists: tracks, catalog finds, playlists.
use super::pages::kind_label;
use super::track_menu::{Spot, track_menu};
use super::*;
use crate::ui::pressable::PressableDiv as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use qiro::soundcloud::library::{Origin, Playlist};
use qiro::soundcloud::sized_artwork;
use qiro::voice::format_voice_duration;

/// `kRowHeight`, `kGroupedTrackHeight`, `kArtSize`.
const ROW_H: f32 = 76.;
pub(super) const SMALL_ROW_H: f32 = 56.;
const ART: f32 = 56.;

/// The name being typed for a playlist.
pub(super) enum Naming {
    Idle,
    /// A new playlist, with the track it is made for.
    New(Option<Box<Track>>),
    Rename(String),
}

/// How a list draws its tracks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Look {
    Covers,
    /// An album's own: the number in place of the one cover they share.
    Numbers,
    /// A playlist of ours: its menu can take the track out.
    Own(String),
}

/// «like» heart, filled when liked (`DrawHeart`, `HeartColor`).
pub(super) fn heart(liked: bool, side: f32, idle: Hsla) -> Svg {
    svg()
        .size(px(side))
        .path(if liked {
            "icons/heart-fill.svg"
        } else {
            "icons/heart-line.svg"
        })
        .text_color(if liked {
            crate::ui::chat_theme::music_heart().into()
        } else {
            idle
        })
}

impl QiroApp {
    pub(super) fn heart_button(
        &mut self,
        id: impl Into<ElementId>,
        track: &Track,
        side: f32,
        icon: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let liked = self.music.library.is_liked(&track.id);
        let track = track.clone();
        let look = self.music_theme(cx);
        let theme = &*look;
        div()
            .id(id)
            .size(px(side))
            .flex_none()
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(if liked {
                tr(keys::FAVED_STICKERS_REMOVE)
            } else {
                tr(keys::FAVED_STICKERS_ADD)
            })
            .pressable(theme)
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.toggle_music_like(&track, cx);
            }))
            .child(heart(liked, icon, theme.muted_foreground))
            .into_any_element()
    }

    /// The artists as links, one page each.
    pub(super) fn artist_links(
        &self,
        id: &str,
        track: &Track,
        size: f32,
        line: f32,
        color: Hsla,
        cx: &mut Context<Self>,
    ) -> Div {
        let names = track.artist_names();
        let last = names.len().saturating_sub(1);
        div()
            .flex()
            .min_w_0()
            .overflow_hidden()
            .text_size(px(size))
            .line_height(px(line))
            .text_color(color)
            .children(names.into_iter().enumerate().map(|(ix, name)| {
                let (track, asked) = (track.clone(), name.clone());
                div()
                    .flex()
                    .min_w_0()
                    .child(
                        div()
                            .id(SharedString::from(format!("{id}-artist-{ix}")))
                            .truncate()
                            .cursor_pointer()
                            .hover(|s| s.underline())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.open_track_artist(track.clone(), asked.clone(), cx);
                            }))
                            .child(crate::ui::bidi_line::one_line_plain(name)),
                    )
                    .when(ix < last, |this| {
                        this.child(div().flex_none().child(",\u{a0}"))
                    })
            }))
    }

    /// The cover of a playing track darkens under a pause or play mark.
    fn playing_cover(
        &mut self,
        track: &Track,
        side: f32,
        radius: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let path = self.music_cover(&sized_artwork(&track.artwork, "t200x200"), cx);
        let now = self.is_cloud_now(&track.id);
        let (loading, playing) = (self.cloud_is_loading(), self.is_playing());
        covers::cover_box(path.as_deref(), side, radius, &self.music_theme(cx))
            .relative()
            .when(now, |this| {
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(px(radius))
                        .bg(gpui_kit::black().opacity(120. / 255.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(if loading {
                            spinner(side * 0.36, gpui_kit::white())
                        } else {
                            Icon::new(if playing {
                                IconName::Pause
                            } else {
                                IconName::Play
                            })
                            .size(px(side * 0.36))
                            .text_color(gpui_kit::white())
                            .into_any_element()
                        }),
                )
            })
    }

    pub(super) fn track_row(
        &mut self,
        list: &Rc<[Track]>,
        ix: usize,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(track) = list.get(ix).cloned() else {
            return div().into_any_element();
        };
        let id = format!("music-track-{ix}-{}", track.id);
        let now = self.is_cloud_now(&track.id);
        let lead = match look {
            Look::Numbers => div()
                .w(px(ART))
                .flex_none()
                .text_center()
                .text_size(px(15.))
                .text_color(if now {
                    self.music_theme(cx).primary
                } else {
                    self.music_theme(cx).muted_foreground
                })
                .child((ix + 1).to_string()),
            _ => self.playing_cover(&track, ART, 8., cx),
        };
        let like = self.heart_button(
            SharedString::from(format!("{id}-like")),
            &track,
            32.,
            22.,
            cx,
        );
        let muted = self.music_theme(cx).muted_foreground;
        let artists = self.artist_links(&id, &track, 14., 20., muted, cx);
        let app = cx.entity().downgrade();
        let spot = match look {
            Look::Own(playlist) => Spot::Playlist(playlist.clone()),
            _ => Spot::List,
        };
        let look = self.music_theme(cx);
        let theme = &*look;
        let more = {
            let (app, track, spot) = (app.clone(), track.clone(), spot.clone());
            Button::new(SharedString::from(format!("{id}-more")))
                .ghost()
                .icon(IconName::Ellipsis)
                .rounded(px(16.))
                .size(px(32.))
                .tooltip(tr(keys::Q_MUSIC_OPTIONS))
                .dropdown_menu(move |menu, window, cx| {
                    track_menu(menu, &app, &track, &spot, window, cx)
                })
        };
        let (open, song, tracks) = (track.clone(), track.clone(), list.clone());
        div()
            .h(px(ROW_H))
            .px(px(8.))
            .py(px(4.))
            .child(
                div()
                    .id(SharedString::from(id))
                    .size_full()
                    .rounded(px(12.))
                    .flex()
                    .items_center()
                    .pl(px(12.))
                    .pr(px(8.))
                    .gap(px(16.))
                    .cursor_pointer()
                    .role(Role::Button)
                    .aria_label(track.title.clone())
                    .pressable(theme)
                    .when(now, |row| row.bg(theme.primary.opacity(0.18)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.play_cloud_list(tracks.clone(), ix, cx);
                    }))
                    .child(lead)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div().flex().child(
                                    div()
                                        .id("title")
                                        .truncate()
                                        .text_size(px(15.))
                                        .line_height(px(22.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .when(now, |title| title.text_color(theme.primary))
                                        .hover(|s| s.underline())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.go_music(Page::Track(open.clone()), cx);
                                        }))
                                        .child(crate::ui::bidi_line::name_line(
                                            track.title.clone(),
                                        )),
                                ),
                            )
                            .child(artists),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(like)
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(muted)
                                    .child(format_voice_duration(track.duration_secs() as i32)),
                            )
                            .child(more),
                    )
                    .context_menu(move |menu, window, cx| {
                        track_menu(menu, &app, &song, &spot, window, cx)
                    }),
            )
            .into_any_element()
    }

    /// A row of the queue beside the page (`_compactQueue`).
    pub(super) fn queue_row(
        &mut self,
        list: &Rc<[Track]>,
        ix: usize,
        spot: Spot,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(track) = list.get(ix).cloned() else {
            return div().into_any_element();
        };
        let id = format!("music-queue-{ix}-{}", track.id);
        let cover = self.playing_cover(&track, 36., 8., cx);
        let like = self.heart_button(
            SharedString::from(format!("{id}-like")),
            &track,
            32.,
            20.,
            cx,
        );
        let app = cx.entity().downgrade();
        let look = self.music_theme(cx);
        let theme = &*look;
        let (song, tracks, in_queue) = (track.clone(), list.clone(), spot == Spot::Queue);
        div()
            .id(SharedString::from(id))
            .w_full()
            .h(px(SMALL_ROW_H))
            .rounded(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .pl(px(8.))
            .pr(px(12.))
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(track.title.clone())
            .pressable(theme)
            .on_click(cx.listener(move |this, _, _, cx| {
                let Some(track) = tracks.get(ix).cloned() else {
                    return;
                };
                if in_queue && !this.is_cloud_now(&track.id) {
                    this.play_cloud(track, cx);
                } else {
                    this.play_cloud_list(tracks.clone(), ix, cx);
                }
            }))
            .child(cover)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(crate::ui::bidi_line::name_line(track.title.clone())),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(theme.muted_foreground)
                            .child(crate::ui::bidi_line::one_line_plain(track.artist.clone())),
                    ),
            )
            .child(like)
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted_foreground)
                    .child(format_voice_duration(track.duration_secs() as i32)),
            )
            .context_menu(move |menu, window, cx| track_menu(menu, &app, &song, &spot, window, cx))
            .into_any_element()
    }

    /// An album or an artist among the finds.
    pub(super) fn entity_row(
        &mut self,
        ix: usize,
        found: &Found,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (title, subtitle, art, radius) = match found {
            Found::Album(album) => (
                album.title.clone(),
                [kind_label(album.kind).to_string(), album.artist.clone()]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · "),
                sized_artwork(&album.artwork, "t200x200"),
                if album.kind == qiro::soundcloud::ReleaseKind::Playlist {
                    8.
                } else {
                    12.
                },
            ),
            Found::Artist(artist) => (
                artist.name.clone(),
                tr(keys::Q_MUSIC_ARTIST).to_string(),
                sized_artwork(&artist.avatar, "t200x200"),
                20.,
            ),
            Found::Track(_) => return div().into_any_element(),
        };
        let path = self.music_cover(&art, cx);
        let open = found.clone();
        let look = self.music_theme(cx);
        let theme = &*look;
        div()
            .h(px(ROW_H))
            .px(px(8.))
            .py(px(4.))
            .child(
                div()
                    .id(("music-find", ix))
                    .size_full()
                    .rounded(px(12.))
                    .flex()
                    .items_center()
                    .px(px(12.))
                    .gap(px(16.))
                    .cursor_pointer()
                    .role(Role::Button)
                    .aria_label(title.clone())
                    .pressable(theme)
                    .on_click(cx.listener(move |this, _, _, cx| this.open_found(&open, cx)))
                    .child(covers::cover_box(
                        path.as_deref(),
                        ART,
                        if radius >= 20. { ART / 2. } else { radius },
                        theme,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(16.))
                                    .line_height(px(22.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(crate::ui::bidi_line::name_line(title)),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(14.))
                                    .line_height(px(18.))
                                    .text_color(theme.muted_foreground)
                                    .child(crate::ui::bidi_line::one_line_plain(subtitle)),
                            ),
                    )
                    .child(
                        Icon::new(IconName::ChevronRight)
                            .size(px(18.))
                            .text_color(theme.muted_foreground),
                    ),
            )
            .into_any_element()
    }

    /// The artist the query names, with a button to play them.
    pub(super) fn featured_artist(
        &mut self,
        artist: &Artist,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let path = self.music_cover(&sized_artwork(&artist.avatar, "t200x200"), cx);
        let (open, play) = (artist.clone(), artist.clone());
        let look = self.music_theme(cx);
        let theme = &*look;
        div()
            .h(px(96.))
            .px(px(8.))
            .py(px(4.))
            .child(
                div()
                    .id("music-featured")
                    .size_full()
                    .rounded(px(22.))
                    .flex()
                    .items_center()
                    .px(px(12.))
                    .gap(px(16.))
                    .bg(theme.popover)
                    .cursor_pointer()
                    .role(Role::Button)
                    .aria_label(artist.name.clone())
                    .pressable(theme)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.go_music(Page::Artist(open.clone()), cx);
                    }))
                    .child(covers::cover_box(path.as_deref(), 64., 32., theme))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(22.))
                                    .line_height(px(26.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(crate::ui::bidi_line::name_line(artist.name.clone())),
                            )
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .line_height(px(20.))
                                    .text_color(theme.muted_foreground)
                                    .child(tr(keys::Q_MUSIC_ARTIST)),
                            ),
                    )
                    .child(
                        pill_button("music-listen", tr(keys::Q_MUSIC_LISTEN), 112., theme)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.play_artist(play.clone(), cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    /// Play what the artist is known for.
    pub(super) fn play_artist(&mut self, artist: Artist, cx: &mut Context<Self>) {
        self.set_note(StatusNote::info(tr(keys::CONTACTS_LOADING)));
        let task = self.ask_cloud(
            cx,
            move |client| client.artist_tracks(&artist.id),
            |this, answer, cx| match answer {
                Ok(tracks) if tracks.is_empty() => {
                    this.set_note(StatusNote::info(tr(keys::Q_MUSIC_NO_TRACKS)));
                }
                Ok(tracks) => this.play_cloud_list(tracks.into(), 0, cx),
                Err(error) => this.set_note(StatusNote::error(error_text(&error))),
            },
        );
        self.music.queue.errand = Some(task);
    }

    pub(super) fn playlist_row(
        &mut self,
        ix: usize,
        list: &Playlist,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Four covers make the mosaic; fewer show the first alone.
        let mut art: Vec<String> = Vec::new();
        for track in &list.tracks {
            if !track.artwork.is_empty() && !art.contains(&track.artwork) {
                art.push(track.artwork.clone());
            }
            if art.len() == 4 {
                break;
            }
        }
        if art.len() < 4 {
            art.truncate(1);
        }
        let paths: Vec<_> = art
            .iter()
            .map(|url| self.music_cover(&sized_artwork(url, "t200x200"), cx))
            .collect();
        let app = cx.entity().downgrade();
        let (id, name, own) = (
            list.id.clone(),
            playlist_name(list),
            list.origin == Origin::Here,
        );
        let look = self.music_theme(cx);
        let theme = &*look;
        let cover = if paths.len() == 4 {
            div()
                .size(px(68.))
                .flex_none()
                .rounded(px(9.))
                .overflow_hidden()
                .flex()
                .flex_wrap()
                .children(
                    paths
                        .iter()
                        .enumerate()
                        .map(|(at, path)| covers::corner_box(path.as_deref(), 34., 9., at, theme)),
                )
        } else {
            covers::cover_box(
                paths.first().and_then(|path| path.as_deref()),
                68.,
                9.,
                theme,
            )
        };
        let menu = own.then(|| {
            let (app, id, name) = (app, id.clone(), list.name.clone());
            Button::new(("music-playlist-more", ix))
                .ghost()
                .icon(IconName::Ellipsis)
                .rounded(px(16.))
                .size(px(32.))
                .tooltip(tr(keys::Q_MUSIC_OPTIONS))
                .dropdown_menu(move |menu, _, _| {
                    let (rename, rename_id) = (app.clone(), id.clone());
                    let (delete, delete_id, name) = (app.clone(), id.clone(), name.clone());
                    menu.item(
                        PopupMenuItem::new(tr(keys::Q_MUSIC_RENAME))
                            .icon(IconName::Pencil)
                            .on_click(move |_, window, cx| {
                                let naming = Naming::Rename(rename_id.clone());
                                let _ = rename.update(cx, |this, cx| {
                                    this.start_playlist_name(naming, window, cx);
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(tr(keys::Q_MUSIC_DELETE_PLAYLIST))
                            .icon(IconName::Trash)
                            .danger()
                            .on_click(move |_, window, cx| {
                                ask_delete(&delete, &delete_id, &name, window, cx);
                            }),
                    )
                })
        });
        let open = id;
        div()
            .h(px(92.))
            .px(px(8.))
            .py(px(4.))
            .child(
                div()
                    .id(("music-playlist", ix))
                    .size_full()
                    .rounded(px(12.))
                    .flex()
                    .items_center()
                    .px(px(8.))
                    .gap(px(16.))
                    .cursor_pointer()
                    .role(Role::Button)
                    .aria_label(name.clone())
                    .pressable(theme)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.go_music(Page::Playlist(open.clone()), cx);
                    }))
                    .child(cover)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(15.))
                                    .line_height(px(22.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(crate::ui::bidi_line::name_line(name)),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(20.))
                                    .text_color(theme.muted_foreground)
                                    .child(tr_with(
                                        keys::Q_MUSIC_TRACK_COUNT,
                                        &[("count", &list.tracks.len().to_string())],
                                    )),
                            ),
                    )
                    .children(menu),
            )
            .into_any_element()
    }

    pub(super) fn start_playlist_name(
        &mut self,
        naming: Naming,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = match &naming {
            Naming::Rename(id) => self
                .music
                .library
                .playlist(id)
                .map(|list| list.name.clone())
                .unwrap_or_default(),
            _ => String::new(),
        };
        self.music.naming = naming;
        self.music.name_input.update(cx, |input, cx| {
            input.set_value(name, window, cx);
        });
        let focus = self.music.name_input.focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    pub(super) fn finish_playlist_name(&mut self, cx: &mut Context<Self>) {
        let name = self.music.name_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            return;
        }
        match std::mem::replace(&mut self.music.naming, Naming::Idle) {
            Naming::Idle => return,
            Naming::New(track) => {
                let made = self.music.library.create_playlist(&name);
                match (made, track) {
                    (Some(id), Some(track)) => {
                        self.music.library.add_to_playlist(&id, &track);
                    }
                    (Some(id), None) => self.go_music(Page::Playlist(id), cx),
                    _ => {}
                }
            }
            Naming::Rename(id) => {
                self.music.library.rename_playlist(&id, &name);
            }
        }
        self.save_music_library(cx);
    }
}

/// A liked list of someone else's says so.
pub(super) fn playlist_name(list: &Playlist) -> String {
    if list.origin == Origin::AccountLiked {
        tr_with(keys::Q_MUSIC_LIKED_PLAYLIST, &[("name", &list.name)])
    } else {
        list.name.clone()
    }
}

fn ask_delete(app: &WeakEntity<QiroApp>, id: &str, name: &str, window: &mut Window, cx: &mut App) {
    let (app, id) = (app.clone(), id.to_string());
    let ask = tr_with(keys::Q_MUSIC_DELETE_ASK, &[("name", name)]);
    window.open_alert_dialog(cx, move |alert, _, _| {
        let (app, id) = (app.clone(), id.clone());
        alert
            .title(tr(keys::Q_MUSIC_DELETE_PLAYLIST))
            .description(ask.clone())
            .ok_text(tr(keys::BOX_DELETE))
            .ok_variant(ButtonVariant::Danger)
            .cancel_text(tr(keys::CANCEL))
            .show_cancel(true)
            .on_ok(move |_, _, cx| {
                let _ = app.update(cx, |this, cx| {
                    this.music.library.delete_playlist(&id);
                    this.save_music_library(cx);
                });
                true
            })
    });
}

/// A filled pill in the accent.
pub(super) fn pill_button(
    id: &'static str,
    label: &'static str,
    width: f32,
    theme: &Theme,
) -> Stateful<Div> {
    pill(
        id,
        label,
        width,
        (theme.primary, theme.primary_hover, theme.primary_foreground),
    )
}

/// The quieter button beside it.
pub(super) fn second_pill(
    id: &'static str,
    label: &'static str,
    width: f32,
    theme: &Theme,
) -> Stateful<Div> {
    pill(
        id,
        label,
        width,
        (theme.secondary, theme.secondary_hover, theme.foreground),
    )
}

fn pill(
    id: &'static str,
    label: &'static str,
    width: f32,
    (fill, over, text): (Hsla, Hsla, Hsla),
) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(width))
        .h(px(40.))
        .flex_none()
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
        .text_color(text)
        .child(label)
}

pub(super) fn spinner(side: f32, color: Hsla) -> AnyElement {
    let icon = Icon::new(IconName::LoaderCircle)
        .size(px(side))
        .text_color(color);
    if crate::ui::motion::interface_animations_off() {
        return icon.into_any_element();
    }
    icon.with_animation(
        "music-spinner",
        Animation::new(std::time::Duration::from_millis(900)).repeat(),
        |icon, t| icon.transform(Transformation::rotate(percentage(t))),
    )
    .into_any_element()
}
