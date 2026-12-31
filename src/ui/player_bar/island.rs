//! The music island: Qiro's player for music (`qiro/music/
//! qiro_island.cpp`). A black pill centred in the chat header shows the
//! cover, the title and moving bars; hovered, it opens into a card with the
//! progress, the transport row and the volume / close row. Voice notes keep
//! the strip (`player_bar`).
//!
//! The pill is black in every theme, as Qiro's (`QColor(0, 0, 0)`). The
//! card's ground is the cover's own colours, wandering with the beat
//! (`lyrics_ground`), dark enough for the white controls in either theme.
#![deny(clippy::indexing_slicing)]

use super::*;
use crate::ui::player_bar::owner::Whose;
use gpui_base::A11yDisabledExt as _;
use std::time::Duration;

/// The closed pill (Qiro: 37 high, 150..260 wide, padding 7, cover 24).
const PILL_H: f32 = 37.;
const PILL_MIN_W: f32 = 150.;
const PILL_MAX_W: f32 = 260.;
/// The open card (Qiro: 372 × 202, radius 46, padding 18, cover 58).
const CARD_W: f32 = 372.;
const CARD_H: f32 = 202.;
const CARD_RADIUS: f32 = 46.;
const OPEN_MS: u64 = 320;
/// The pill settling in: on first show, and when the card folds back.
const SETTLE_MS: u64 = 260;
/// The pill's height at the start of the settle (from the card's side).
const SETTLE_FROM_H: f32 = 56.;

/// Which face the island shows: the pill, or the card while hovered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) enum IslandView {
    #[default]
    Pill,
    Card,
}

fn white_a(alpha: f32) -> Hsla {
    hsla(0., 0., 1., alpha)
}

/// Qiro's expand curve (0.387, 0.792): fast out, soft landing.
fn ease_open(t: f32) -> f32 {
    1. - (1. - t).powf(2.6)
}

impl QiroApp {
    /// Music plays and a chat header is there to hold the island.
    pub(in crate::ui) fn island_shows(&self) -> bool {
        self.chat_prefs.player_island
            && self.active_playback_kind() == PlaybackKind::Audio
            && self.active_playback_id().is_some()
            && self.playback.track_duration().is_some()
            && self.active_position_secs().is_some()
            && self.session().and_then(|s| s.open_chat_id()).is_some()
    }

    /// The header with the island centred over it, or the header alone.
    pub(in crate::ui) fn with_island(
        &mut self,
        header: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // The open music player has its own transport, and the island is
        // drawn over everything: it would cover the player's tabs.
        if !self.island_shows() || self.music.is_open() {
            return header;
        }
        let Some(island) = self.island(cx) else {
            return header;
        };
        div()
            .relative()
            .child(header)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        // A pill-high slot: the card grows down out of it,
                        // drawn last so the header card's clip and the
                        // history under it do not cut it.
                        div()
                            .h(px(PILL_H))
                            .w(px(CARD_W))
                            .flex()
                            .justify_center()
                            .items_start()
                            .child(deferred(island).with_priority(2)),
                    ),
            )
            .into_any_element()
    }

    pub(in crate::ui) fn island_cover(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<std::path::PathBuf> {
        if self.playing_cloud_track() {
            return self.cloud_cover(cx);
        }
        let chat = self.playback.active.chat()?;
        let id = self.active_playback_id()?;
        let session = self.session_of(Whose::Player)?;
        let cover = match &self.track_message(chat, id)?.content {
            MessageContent::Audio(audio) => audio.cover_file_id(),
            _ => None,
        }?;
        let roots = self.player_roots();
        session
            .media
            .files
            .get(&cover.0)
            .and_then(|file| file.usable_path())
            .and_then(|path| qiro::local_path::sandboxed_display_path(path, &roots))
    }

    pub(in crate::ui) fn set_island(&mut self, view: IslandView, cx: &mut Context<Self>) {
        if self.playback.player.island != view {
            self.playback.player.island = view;
            cx.notify();
        }
    }

    fn island(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let id = self.active_playback_id()?;
        let duration = self.playback.track_duration()?;
        let position = self.active_position_secs()?;
        let chat = self.playback.active.chat()?;
        let meta = self
            .playback
            .active
            .track()
            .and_then(|track| track.meta.clone())
            .unwrap_or_else(|| self.track_meta_for(chat, id, PlaybackKind::Audio));
        let playing = self.is_playing();
        let cover = self.island_cover(cx);
        let view = self.playback.player.island;

        let island = div()
            .id("player-island")
            .flex_none()
            .relative()
            .occlude()
            .overflow_hidden()
            .clip_rounded()
            .bg(gpui_kit::black())
            .text_color(gpui_kit::white())
            .role(Role::Group)
            .aria_label(tr(keys::Q_AV_NOW_PLAYING))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                // A drag reads as "not hovered" (gpui): the card stays
                // while its slider is held, wherever the pointer goes.
                if !*hovered && cx.has_active_drag() {
                    return;
                }
                let view = if *hovered {
                    IslandView::Card
                } else {
                    IslandView::Pill
                };
                this.set_island(view, cx);
            }))
            // Released off the card: no leave event comes after a drag.
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.set_island(IslandView::Pill, cx)),
            );

        Some(match view {
            IslandView::Pill => island
                .h(px(PILL_H))
                .min_w(px(PILL_MIN_W))
                .max_w(px(PILL_MAX_W))
                .rounded(px(PILL_H / 2.))
                .flex()
                .items_center()
                .gap(px(8.))
                .pl(px(7.))
                .pr(px(11.))
                .child(cover_square(cover, 24., 7.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(13.))
                        .font_weight(FontWeight::BOLD)
                        .child(super::super::bidi_line::name_line(meta.title)),
                )
                .child(equalizer(playing))
                .with_animation(
                    "player-island-settle",
                    Animation::new(Duration::from_millis(SETTLE_MS)),
                    |pill, t| {
                        let t = if crate::ui::motion::interface_animations_off() {
                            1.
                        } else {
                            ease_open(t)
                        };
                        let h = SETTLE_FROM_H + (PILL_H - SETTLE_FROM_H) * t;
                        pill.h(px(h)).rounded(px(h / 2.)).opacity(0.4 + 0.6 * t)
                    },
                )
                .into_any_element(),
            IslandView::Card => {
                let body = self.island_card(meta, cover, duration, position, playing, cx);
                // The card grows out of the pill in width, height and
                // radius together; its contents keep the card's width (no
                // reflow while it grows) and fade in once there is room.
                let body = div().w(px(CARD_W)).flex_none().child(body).with_animation(
                    "player-island-body",
                    Animation::new(Duration::from_millis(OPEN_MS)),
                    |body, t| {
                        let t = if crate::ui::motion::interface_animations_off() {
                            1.
                        } else {
                            ((t - 0.35) / 0.65).clamp(0., 1.)
                        };
                        body.opacity(t)
                    },
                );
                // The pill's black turns into the song's colours.
                let ground = self.island_ground(cx).with_animation(
                    "player-island-ground",
                    Animation::new(Duration::from_millis(OPEN_MS)),
                    |ground, t| {
                        ground.opacity(if crate::ui::motion::interface_animations_off() {
                            1.
                        } else {
                            t
                        })
                    },
                );
                island
                    .flex()
                    .justify_center()
                    .child(ground)
                    .child(body)
                    .with_animation(
                        "player-island-open",
                        Animation::new(Duration::from_millis(OPEN_MS)),
                        |card, t| {
                            let t = if crate::ui::motion::interface_animations_off() {
                                1.
                            } else {
                                ease_open(t)
                            };
                            card.w(px(PILL_MAX_W + (CARD_W - PILL_MAX_W) * t))
                                .h(px(PILL_H + (CARD_H - PILL_H) * t))
                                .rounded(px(PILL_H / 2. + (CARD_RADIUS - PILL_H / 2.) * t))
                        },
                    )
                    .into_any_element()
            }
        })
    }

    /// The cover's colours under the open card, following the song.
    fn island_ground(&mut self, cx: &mut Context<Self>) -> Div {
        let now = crate::ui::surface_reveal::now();
        let animate = crate::ui::surface_reveal::animate(cx);
        let playing = self.music_playing(cx);
        if self.follow_music_colors(playing.as_ref(), animate, now, cx) {
            self.request_animation_tick(60, cx);
        }
        self.live_music(now, cx);
        self.lyrics_ground()
    }

    fn island_card(
        &mut self,
        meta: TrackMeta,
        cover: Option<std::path::PathBuf>,
        duration: f64,
        position: f64,
        playing: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let slider = self.player_bar_slider(cx);
        let elapsed = self.playback.scrub().preview().unwrap_or(position);
        let progress = if duration > 0.0 {
            (elapsed / duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let hover = self
            .playback
            .seek_hover()
            .filter(|hover| hover.site == SeekSite::PlayerBar)
            .map(|hover| hover.at);
        let dragging = self.playback.scrub().is_dragging();
        let (can_previous, can_next) = self.playlist_can_move();
        let (repeat, order) = (self.playback.player.repeat, self.playback.player.order);
        let muted = self.players.volume.is_muted();
        let lyrics_open = matches!(
            self.playback.player.lyrics,
            super::lyrics_panel::LyricsPanel::Open { .. }
        );
        let muted_text = white_a(0.7);
        let like = self.playing_heart("player-island-like", 34., 20., white_a(1.), cx);
        let remaining = (duration - elapsed).max(0.0);

        let head = div()
            .flex()
            .items_center()
            .gap(px(14.))
            .child(cover_square(cover, 58., 12.))
            .child(
                div()
                    .id("player-island-jump")
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .role(Role::Button)
                    .aria_label(tr(keys::Q_AV_GO_TO_MESSAGE))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| this.jump_to_playing(window, cx)))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(15.))
                            .font_weight(FontWeight::BOLD)
                            .child(super::super::bidi_line::name_line(meta.title)),
                    )
                    .when(!meta.subtitle.is_empty(), |this| {
                        this.child(
                            div()
                                .truncate()
                                .text_size(px(13.))
                                .text_color(muted_text)
                                .child(super::super::bidi_line::one_line_plain(meta.subtitle)),
                        )
                    }),
            )
            .children(like);

        let progress_row = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                AudioScrubber::new(
                    "player-island-seek",
                    &slider,
                    ScrubberFace::Line,
                    gpui_kit::white(),
                    QiroApp::seek_hover_handler(SeekSite::PlayerBar, cx),
                )
                .progress(progress)
                .hover(hover)
                .dragging(dragging),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(px(12.))
                    .text_color(muted_text)
                    .child(format_voice_duration(elapsed as i32))
                    .child(format!("-{}", format_voice_duration(remaining as i32))),
            );

        let transport = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(22.))
            .child(
                island_button(
                    "player-island-order",
                    IconName::Shuffle,
                    20.,
                    match order {
                        OrderMode::InOrder => tr(keys::Q_AV_ORDER_IN_ORDER),
                        OrderMode::Reverse => tr(keys::Q_AV_ORDER_NEWEST_FIRST),
                        OrderMode::Shuffle => tr(keys::Q_AV_ORDER_SHUFFLE),
                    },
                    order != OrderMode::InOrder,
                    true,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.cycle_play_order(cx);
                })),
            )
            .child(
                island_button(
                    "player-island-prev",
                    IconName::SkipBack,
                    26.,
                    tr(keys::Q_AV_PREVIOUS_TRACK),
                    false,
                    can_previous,
                )
                .when(can_previous, |this| {
                    this.on_click(
                        cx.listener(|this, _, _, cx| this.player_step(Step::Previous, cx)),
                    )
                })
                .a11y_disabled(!can_previous),
            )
            .child(
                island_button(
                    "player-island-play",
                    if playing {
                        IconName::Pause
                    } else {
                        IconName::Play
                    },
                    30.,
                    if playing {
                        tr(keys::MAC_MENU_PLAYER_PAUSE)
                    } else {
                        tr(keys::Q_AV_PLAY)
                    },
                    false,
                    true,
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_active_playback(cx))),
            )
            .child(
                island_button(
                    "player-island-next",
                    IconName::SkipForward,
                    26.,
                    tr(keys::Q_AV_NEXT_TRACK),
                    false,
                    can_next,
                )
                .when(can_next, |this| {
                    this.on_click(cx.listener(|this, _, _, cx| this.player_step(Step::Next, cx)))
                })
                .a11y_disabled(!can_next),
            )
            .child(
                island_button(
                    "player-island-repeat",
                    if repeat == RepeatMode::One {
                        IconName::Repeat1
                    } else {
                        IconName::Repeat
                    },
                    20.,
                    match repeat {
                        RepeatMode::Off => tr(keys::Q_AV_REPEAT_OFF),
                        RepeatMode::One => tr(keys::Q_AV_REPEAT_THIS_TRACK),
                        RepeatMode::All => tr(keys::Q_AV_REPEAT_ALL_TRACKS),
                    },
                    repeat != RepeatMode::Off,
                    true,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.playback.player.repeat = this.playback.player.repeat.cycled();
                    cx.notify();
                })),
            );

        let bottom = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                island_button(
                    "player-island-volume",
                    if muted {
                        IconName::VolumeX
                    } else {
                        IconName::Volume2
                    },
                    18.,
                    if muted {
                        tr(keys::Q_AV_UNMUTE)
                    } else {
                        tr(keys::GROUP_CALL_CONTEXT_MUTE)
                    },
                    false,
                    true,
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_playback_mute(cx))),
            )
            .child(
                div()
                    .id("player-island-speed")
                    .h(px(30.))
                    .min_w(px(30.))
                    .px(px(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .role(Role::Button)
                    .aria_label(tr(keys::Q_AV_PLAYBACK_SPEED_2))
                    .cursor_pointer()
                    .hover(|s| s.bg(white_a(0.12)))
                    .active(|s| s.bg(white_a(0.15)))
                    .text_size(px(13.))
                    .font_weight(FontWeight::BOLD)
                    .child(QiroApp::speed_label(self.players.speed))
                    .on_click(cx.listener(|this, _, _, cx| this.cycle_playback_speed(cx))),
            )
            .child(
                island_button(
                    "player-island-lyrics",
                    IconName::Quote,
                    18.,
                    tr(keys::Q_AV_LYRICS),
                    lyrics_open,
                    true,
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_lyrics(cx))),
            )
            .child(
                island_button(
                    "player-island-close",
                    IconName::X,
                    18.,
                    tr(keys::Q_AV_CLOSE_PLAYER),
                    false,
                    true,
                )
                .on_click(cx.listener(|this, _, _, cx| this.close_player(cx))),
            );

        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .px(px(18.))
            .pt(px(18.))
            .pb(px(10.))
            .child(head)
            .child(progress_row)
            .child(transport)
            .child(bottom)
            .into_any_element()
    }
}

/// The track's cover, or a note on a dark square while it has none.
fn cover_square(cover: Option<std::path::PathBuf>, size: f32, radius: f32) -> AnyElement {
    match cover {
        Some(path) => img(crate::ui::image_budget::sized_media(
            &path,
            (px(size), px(size)),
            None,
            crate::ui::image_budget::Fit::Cover,
        ))
        .size(px(size))
        .flex_none()
        .rounded(px(radius))
        .object_fit(ObjectFit::Cover)
        .into_any_element(),
        None => div()
            .size(px(size))
            .flex_none()
            .rounded(px(radius))
            .bg(white_a(0.14))
            .flex()
            .items_center()
            .justify_center()
            .child(
                Icon::new(IconName::Music)
                    .size(px(size * 0.5))
                    .text_color(gpui_kit::white()),
            )
            .into_any_element(),
    }
}

/// A white glyph button on the island; an `active` toggle sits on a faint
/// circle (Qiro: radius 15, white at alpha 46), a pressed one on a
/// brighter one.
fn island_button(
    id: &'static str,
    icon: IconName,
    glyph: f32,
    label: &'static str,
    active: bool,
    enabled: bool,
) -> Stateful<Div> {
    let size = glyph + 12.;
    div()
        .id(id)
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .role(Role::Button)
        .aria_label(label)
        .when(active, |this| this.bg(white_a(0.18)))
        .when(enabled, |this| {
            this.cursor_pointer()
                .hover(|s| s.bg(white_a(0.12)))
                .active(|s| s.bg(white_a(0.15)))
        })
        .child(Icon::new(icon).size(px(glyph)).text_color(if enabled {
            white_a(1.)
        } else {
            white_a(0.3)
        }))
}

/// Five bars on the pill's right (Qiro: 3 wide, gap 2, 16 tall), moving
/// while the track plays. Qiro has no level meter, so they sway on a loop.
fn equalizer(playing: bool) -> AnyElement {
    let bars = move |t: f32| {
        div()
            .flex_none()
            .h(px(16.))
            .flex()
            .items_center()
            .gap(px(2.))
            .children((0..5).map(move |i| {
                let phase = i as f32 * 1.3;
                let level = if playing {
                    0.35 + 0.65 * (0.5 + 0.5 * (t * std::f32::consts::TAU * 2. + phase).sin())
                } else {
                    0.25
                };
                div()
                    .w(px(3.))
                    .h(px(16. * level))
                    .rounded(px(1.5))
                    .bg(gpui_kit::white())
            }))
    };
    if playing && !crate::ui::motion::interface_animations_off() {
        div()
            .with_animation(
                "player-island-bars",
                Animation::new(Duration::from_millis(1600)).repeat(),
                move |el, t| el.child(bars(t)),
            )
            .into_any_element()
    } else {
        bars(0.).into_any_element()
    }
}
