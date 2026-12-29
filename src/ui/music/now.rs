//! «Сейчас играет»: the big cover with the lyrics beside it, and the queue's
//! column.
use super::Side;
use super::rows::{SMALL_ROW_H, spinner};
use super::shell::round_button;
use super::track_menu::Spot;
use super::*;
use crate::ui::playback::PlaybackKind;
use crate::ui::player_bar::Words;
use crate::ui::surface_reveal;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use qiro::soundcloud::library::Recent;
use std::path::PathBuf;
use std::time::Duration;

/// What plays, a SoundCloud track or a chat's song.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Playing {
    pub(super) title: String,
    pub(super) artist: String,
    pub(super) cover: Option<PathBuf>,
    /// Set for a SoundCloud track, and for a song SoundCloud knows.
    pub(super) track: Option<Track>,
    /// Its sound is still on the way.
    pub(super) loading: bool,
}

/// The cover's height to its width.
const COVER_RATIO: f32 = 1.25;
/// The line under a cover that stands alone.
const STATUS_H: f32 = 28.;
/// From this width the words stand beside the cover.
const WIDE: f32 = 800.;
const WORDS_COME: Duration = Duration::from_millis(250);

/// Where the cover stands on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CoverPlace {
    pub(super) left: f32,
    pub(super) top: f32,
    pub(super) side: f32,
}

/// The cover alone in the middle, and with the words there.
pub(super) fn cover_places(width: f32, height: f32) -> (CoverPlace, CoverPlace) {
    let free = height - STATUS_H - 12.;
    let side = (width - 32.).min(free / COVER_RATIO).clamp(0., 460.);
    let alone = CoverPlace {
        left: (width - side) / 2.,
        top: (free - side * COVER_RATIO) / 2.,
        side,
    };
    let beside = if width >= WIDE {
        let column = (width * 0.29).clamp(190., 460.);
        let side = (column - 32.)
            .min((height - 16.) / COVER_RATIO)
            .clamp(0., 420.);
        CoverPlace {
            left: (column - side) / 2.,
            top: (height - side * COVER_RATIO) / 2.,
            side,
        }
    } else {
        let side = (width - 32.).min((height * 0.4).min(360.) / COVER_RATIO);
        // Too small to see: the words have the page.
        let side = if side >= 128. { side } else { 0. };
        CoverPlace {
            left: (width - side) / 2.,
            top: 0.,
            side,
        }
    };
    (alone, beside)
}

impl QiroApp {
    pub(in crate::ui) fn music_playing(&mut self, cx: &mut Context<Self>) -> Option<Playing> {
        if let Some(track) = self.cloud_now().cloned() {
            let art = qiro::soundcloud::sized_artwork(&track.artwork, "t500x500");
            return Some(Playing {
                title: track.title.clone(),
                artist: track.artist.clone(),
                cover: self.music_cover(&art, cx),
                loading: self.cloud_is_loading(),
                track: Some(track),
            });
        }
        if self.active_playback_kind() != PlaybackKind::Audio {
            return None;
        }
        let id = self.active_playback_id()?;
        let chat = self.playback.active.chat()?;
        let meta = self
            .playback
            .active
            .track()
            .and_then(|track| track.meta.clone())
            .unwrap_or_else(|| self.track_meta_for(chat, id, PlaybackKind::Audio));
        let track = self.matched_track(&meta.title, &meta.subtitle, cx);
        let cover = match (self.island_cover(cx), &track) {
            (None, Some(track)) => {
                let art = qiro::soundcloud::sized_artwork(&track.artwork, "t500x500");
                self.music_cover(&art, cx)
            }
            (cover, _) => cover,
        };
        Some(Playing {
            title: meta.title,
            artist: meta.subtitle,
            cover,
            track,
            loading: false,
        })
    }

    pub(super) fn now_page(
        &mut self,
        playing: Option<Playing>,
        width: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(playing) = playing else {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(12.))
                .text_size(px(15.))
                .text_color(self.music_theme(cx).muted_foreground)
                .child(
                    Icon::new(IconName::Music)
                        .size(px(48.))
                        .text_color(self.music_theme(cx).muted_foreground),
                )
                .child(tr(keys::Q_MUSIC_NOTHING_PLAYS))
                .into_any_element();
        };
        // The words stand beside the cover, or under it in a narrow page;
        // with none the cover has the page to itself and says how they do.
        let mut sung_at = None;
        let (words, status) = match self.lyrics_column(cx) {
            Some((text, Words::There(at))) => {
                sung_at = at;
                (Some(text), None)
            }
            // No words to come: what plays next has their place.
            Some((text, Words::Missing))
                if self.music.side == Side::Closed && self.cloud_plays_on() =>
            {
                (Some(self.queue_panel(Side::Queue, Some(text), cx)), None)
            }
            Some((text, Words::Missing | Words::Coming)) => (None, Some(text)),
            None => (None, None),
        };
        let now = surface_reveal::now();
        let animate = surface_reveal::animate(cx);
        let goal = if words.is_some() { 1. } else { 0. };
        self.music.words.go(goal, WORDS_COME, animate, now);
        if self.music.words.animating(now) {
            self.request_app_tick(60, cx);
        }
        let t = self.music.words.value(now);
        let (alone, beside) = cover_places(width, height);
        let mix = |from: f32, to: f32| from + (to - from) * t;
        let place = CoverPlace {
            left: mix(alone.left, beside.left),
            top: mix(alone.top, beside.top),
            side: mix(alone.side, beside.side),
        };
        let bottom = beside.top + beside.side * COVER_RATIO;
        let (left, top) = if width >= WIDE {
            (beside.left * 2. + beside.side + 32., 0.)
        } else if beside.side > 0. {
            (0., bottom + 12.)
        } else {
            (0., 0.)
        };
        // At the line being sung; in the corner while there is none.
        let half = comments::ROW_H / 2.;
        let middle = match sung_at {
            Some(at) => (top + at).clamp(top + half, (height - half).max(top + half)),
            None => 8. + half,
        };
        let right = 8. + if width >= WIDE { 24. } else { 0. };
        // The words end before the comments' place, whether or not somebody
        // is there now, so a line neither runs under them nor wraps anew.
        let words_right = match playing.track {
            Some(_) => right + comments::ROW_W + 8.,
            None => right - 8.,
        };
        let comments = playing
            .track
            .as_ref()
            .and_then(|track| self.track_comments(track, width - right - 8., middle - half, cx));
        let glow = self.music_glow(if cx.theme().is_dark() { 0.45 } else { 0.16 });
        div()
            .size_full()
            .relative()
            .when(place.side >= 96., |page| {
                page.child(
                    self.big_cover(&playing, place.side, cx)
                        .when_some(glow, |cover, color| {
                            cover.shadow(vec![BoxShadow {
                                color,
                                offset: point(px(0.), px(0.)),
                                blur_radius: px(place.side * 0.3),
                                spread_radius: px(place.side * 0.06),
                                inset: false,
                            }])
                        })
                        .absolute()
                        .left(px(place.left))
                        .top(px(place.top)),
                )
            })
            .children(status.map(|status| {
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(alone.top + alone.side * COVER_RATIO + 12.))
                    .h(px(STATUS_H))
                    .opacity(1. - t)
                    .flex()
                    .child(status)
            }))
            .children(words.map(|words| {
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .right(px(words_right))
                    .bottom_0()
                    .opacity(t)
                    .flex()
                    .flex_col()
                    .child(words)
            }))
            .children(comments.map(|row| {
                div()
                    .absolute()
                    .right(px(right))
                    .top(px(middle - half))
                    .child(row)
            }))
            .into_any_element()
    }

    fn big_cover(&mut self, playing: &Playing, side: f32, cx: &mut Context<Self>) -> Div {
        let height = side * COVER_RATIO;
        let links = playing.track.as_ref().map(|track| {
            self.artist_links(
                "music-now-artist",
                track,
                15.,
                22.,
                gpui_kit::white().opacity(0.82),
                cx,
            )
        });
        // The picture keeps its colours in both themes, and so does what is
        // written on it.
        let shade = |from: f32, from_at: f32, to: f32, to_at: f32| {
            linear_gradient(
                180.,
                linear_color_stop(gpui_kit::black().opacity(from), from_at),
                linear_color_stop(gpui_kit::black().opacity(to), to_at),
            )
        };
        let picture = match &playing.cover {
            Some(path) => img(crate::ui::image_budget::sized_media(
                path,
                (px(side), px(height)),
                None,
                crate::ui::image_budget::Fit::Cover,
            ))
            .size_full()
            .rounded(px(22.))
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
            None => div()
                .size_full()
                .rounded(px(22.))
                .bg(self.music_theme(cx).secondary)
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Icon::new(IconName::Music)
                        .size(px(side * 0.3))
                        .text_color(self.music_theme(cx).muted_foreground),
                )
                .into_any_element(),
        };
        div()
            .relative()
            .w(px(side))
            .h(px(height))
            .flex_none()
            .rounded(px(22.))
            .overflow_hidden()
            .child(picture)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(22.))
                    .bg(shade(0., 0.5, 0.9, 1.)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(24.))
                    .right(px(24.))
                    .bottom(px(24.))
                    .text_color(gpui_kit::white())
                    .child(
                        div()
                            .truncate()
                            .text_size(px(22.))
                            .line_height(px(30.))
                            .font_weight(FontWeight::BOLD)
                            .child(crate::ui::bidi_line::name_line(playing.title.clone())),
                    )
                    .child(match links {
                        Some(links) => links,
                        None => div()
                            .truncate()
                            .text_size(px(15.))
                            .line_height(px(22.))
                            .text_color(gpui_kit::white().opacity(0.82))
                            .child(crate::ui::bidi_line::one_line_plain(playing.artist.clone())),
                    }),
            )
            .when(playing.loading, |cover| {
                cover.child(
                    div()
                        .absolute()
                        .top(px(16.))
                        .right(px(16.))
                        .child(spinner(24., gpui_kit::white())),
                )
            })
    }

    /// Something follows the playing track in SoundCloud's queue.
    fn cloud_plays_on(&self) -> bool {
        self.cloud_now().is_some_and(|now| {
            self.music
                .queue
                .tracks
                .last()
                .is_some_and(|last| last.id != now.id)
        })
    }

    /// The queue's column: what plays next, or what played. In the words'
    /// place it says why it is there in `instead` of its tabs.
    pub(super) fn queue_panel(
        &mut self,
        side: Side,
        instead: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let query = self
            .music
            .queue_input
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        let fits = |track: &&Track| {
            query.is_empty()
                || track.title.to_lowercase().contains(&query)
                || track.artist.to_lowercase().contains(&query)
        };
        // What stands over the long list, and the list itself.
        let mut drawn: Vec<AnyElement> = Vec::new();
        let spot = if side == Side::Recent {
            Spot::List
        } else {
            Spot::Queue
        };
        let muted = self.music_theme(cx).muted_foreground;
        let label = |text: &'static str| {
            div()
                .px(px(8.))
                .pt(px(12.))
                .pb(px(4.))
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(muted)
                .child(text)
                .into_any_element()
        };
        let rows: Rc<[Track]> = if side == Side::Recent {
            self.music
                .library
                .recent
                .iter()
                .filter_map(|recent| match recent {
                    Recent::Track(track) => Some(track),
                    Recent::Album(_) => None,
                })
                .filter(fits)
                .cloned()
                .collect()
        } else {
            let now = self.cloud_now().map(|track| track.id.clone());
            let at = now
                .as_ref()
                .and_then(|id| self.music.queue.tracks.iter().position(|t| &t.id == id));
            let split = at.map_or(0, |at| at + 1);
            let playing: Rc<[Track]> = self.cloud_now().filter(fits).cloned().into_iter().collect();
            let next: Rc<[Track]> = self
                .music
                .queue
                .tracks
                .iter()
                .skip(split)
                .filter(fits)
                .cloned()
                .collect();
            if !playing.is_empty() {
                drawn.push(label(tr(keys::Q_AV_NOW_PLAYING)));
                drawn.push(self.queue_row(&playing, 0, Spot::Queue, cx));
            }
            if !next.is_empty() {
                drawn.push(label(tr(keys::Q_MUSIC_QUEUE_NEXT)));
            }
            next
        };
        if drawn.is_empty() && rows.is_empty() {
            drawn.push(
                div()
                    .p(px(24.))
                    .text_center()
                    .text_size(px(14.))
                    .text_color(self.music_theme(cx).muted_foreground)
                    .child(tr(keys::Q_MUSIC_QUEUE_EMPTY))
                    .into_any_element(),
            );
        }
        let look = self.music_theme(cx);
        let theme = &*look;
        let tab = |of: Side, text: &'static str| {
            let on = side == of;
            let over = theme.secondary_hover;
            div()
                .id(text)
                .flex_1()
                .h(px(32.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(14.))
                .cursor_pointer()
                .role(Role::Tab)
                .when(on, |s| {
                    s.bg(theme.primary).text_color(theme.primary_foreground)
                })
                .when(!on, |s| s.hover(move |s| s.bg(over)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.music.side = of;
                    cx.notify();
                }))
                .child(text)
        };
        div()
            .size_full()
            .rounded(px(22.))
            .overflow_hidden()
            .bg(theme.popover)
            .flex()
            .flex_col()
            .child(match instead {
                Some(text) => div().flex_none().h(px(48.)).flex().child(text),
                None => div()
                    .flex_none()
                    .pt(px(12.))
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex_1()
                            .h(px(40.))
                            .p(px(4.))
                            .rounded_full()
                            .bg(theme.secondary)
                            .flex()
                            .child(tab(Side::Queue, tr(keys::Q_MUSIC_QUEUE)))
                            .child(tab(Side::Recent, tr(keys::Q_MUSIC_RECENT))),
                    )
                    .child(
                        round_button(
                            "music-queue-close",
                            IconName::X,
                            36.,
                            16.,
                            tr(keys::CLOSE),
                            false,
                            theme,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.music.side = Side::Closed;
                            cx.notify();
                        })),
                    ),
            })
            .child(
                div()
                    .flex_none()
                    .mx(px(16.))
                    .mt(px(8.))
                    .h(px(44.))
                    .px(px(8.))
                    .rounded(px(14.))
                    .bg(theme.secondary)
                    .flex()
                    .items_center()
                    .child(
                        Input::new(&self.music.queue_input)
                            .appearance(false)
                            .cleanable(true),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .px(px(8.))
                    .pt(px(8.))
                    .flex()
                    .flex_col()
                    .children(drawn)
                    .child(
                        v_virtual_list(
                            cx.entity(),
                            "music-queue-rows",
                            Rc::new(vec![size(px(0.), px(SMALL_ROW_H)); rows.len()]),
                            move |this: &mut Self, range, _, cx| {
                                range
                                    .map(|ix| this.queue_row(&rows, ix, spot.clone(), cx))
                                    .collect::<Vec<_>>()
                            },
                        )
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .pb(px(8.)),
                    ),
            )
            .into_any_element()
    }
}
