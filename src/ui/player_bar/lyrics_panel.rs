//! The lyrics panel: Qiro's column of timed lyrics beside the chat
//! (`qiro/music/qiro_lyrics_ui.cpp`, `LyricsPanel`): 340 wide, a
//! 56-high head with the title, the artist and a close button, then the
//! lines in bold 24/32 (`karaoke.rs`). The surface is the cover,
//! blurred (`music::palette`), the words on it are white. The text
//! comes from `qiro::lyrics`; when the services have none, or have it
//! without times, the song itself is listened to on this device
//! (`qiro::speech`).
#![deny(clippy::indexing_slicing)]

use super::karaoke::{Karaoke, Playing, Stage, karaoke};
use super::*;
use crate::ui::audio::{CancelOnDrop, speech_sound};
use crate::ui::chrome::frame::ConversationFrame;
use crate::ui::conversation::header_view::HEADER_HEIGHT;
use crate::ui::motion::Glide;
use crate::ui::surface_reveal;
use qiro::ids::ChatMessage;
use qiro::lyrics::Lyrics;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

const PANEL_W: f32 = 340.;
const HEAD_H: f32 = 56.;
/// The bar under "recognizing" crosses its whole width in this long.
const BAR_RUN: Duration = Duration::from_secs(3);

/// Whether the panel is open, and for which track its text was asked.
#[derive(Default)]
pub(in crate::ui) enum LyricsPanel {
    #[default]
    Closed,
    Open {
        track: ChatMessage,
        fetch: LyricsFetch,
    },
}

/// Where the open panel's text stands.
pub(in crate::ui) enum LyricsFetch {
    /// The services are being asked; the task ends with the last answer,
    /// `early` is the best one so far.
    Loading {
        early: Option<Rc<Karaoke>>,
        _task: Task<()>,
    },
    /// They answered; the song's own sound may still add to it, once it
    /// is there.
    Answered(Found),
    /// The song is being listened to; `found` is shown meanwhile.
    Hearing {
        found: Found,
        /// 0 while the sound is read, then up to 1000.
        progress: Arc<AtomicU32>,
        bar: Glide,
        _cancel: CancelOnDrop,
        _task: Task<()>,
    },
    Done(Found),
}

/// What there is to read.
#[derive(Clone, PartialEq)]
pub(in crate::ui) enum Found {
    Text(Rc<Karaoke>),
    Nothing,
    /// The services could not be asked.
    Unreachable,
}

/// What the panel draws, kept while it slides away.
#[derive(Clone, PartialEq)]
pub(in crate::ui) struct LyricsShown {
    track: ChatMessage,
    title: String,
    subtitle: String,
    text: LyricsText,
}

/// How the words of what plays do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) enum Words {
    /// With the middle of the line being sung, from their top.
    There(Option<f32>),
    Coming,
    Missing,
}

#[derive(Clone, PartialEq)]
enum LyricsText {
    Loading,
    /// With how far the listening is, 0 to 1.
    Hearing(Found, f32),
    Done(Found),
}

impl QiroApp {
    /// A screenshot demo's made-up lines for the track that is playing:
    /// timed by the word around `at_ms`, or without times while the song is
    /// listened to.
    #[cfg(feature = "demo-capture")]
    pub(in crate::ui) fn demo_lyrics(&mut self, at_ms: Option<u64>) {
        use qiro::lyrics::{LyricLine, LyricWord};
        const LINES: [&str; 13] = [
            "Город уснул, и гаснут окна",
            "Только фонари не спят",
            "Я иду вдоль тихой набережной",
            "И считаю всё подряд",
            "",
            "Огни на той стороне реки",
            "Горят, как будто ждут меня",
            "И ветер носит обрывки песен",
            "Которых не помню я",
            "",
            "Останься до первого света",
            "Останься, пока не рассвело",
            "Пусть будет одно только лето",
        ];
        const LINE_MS: u64 = 4_000;
        const WORD_MS: u64 = 520;
        let Some(track) = self.active_playback_key() else {
            return;
        };
        let synced = at_ms.is_some();
        let start = at_ms
            .unwrap_or(0)
            .saturating_sub(LINE_MS * 5 + WORD_MS * 5 / 2);
        let lines = (0_u64..).zip(LINES).map(|(line, text)| {
            if text.is_empty() {
                return LyricLine::default();
            }
            let at_ms = start + line * LINE_MS;
            let (mut from, mut words) = (0, Vec::new());
            for (word, part) in (0_u64..).zip(text.split(' ')) {
                let start_ms = at_ms + word * WORD_MS;
                words.push(LyricWord {
                    from,
                    to: from + part.len(),
                    start_ms,
                    end_ms: start_ms + WORD_MS,
                });
                from += part.len() + 1;
            }
            LyricLine {
                at_ms: synced.then_some(at_ms),
                until_ms: None,
                text: text.into(),
                words: if synced { words } else { Vec::new() },
            }
        });
        let found = Found::Text(Rc::new(Karaoke::new(Lyrics {
            synced,
            lines: lines.collect(),
        })));
        let fetch = if synced {
            LyricsFetch::Done(found)
        } else {
            demo_hearing(found)
        };
        self.playback.player.lyrics = LyricsPanel::Open { track, fetch };
    }

    /// A screenshot demo's song nobody has the text of, being listened to.
    #[cfg(feature = "demo-capture")]
    pub(in crate::ui) fn demo_hearing(&mut self) {
        if let Some(track) = self.active_playback_key() {
            self.playback.player.lyrics = LyricsPanel::Open {
                track,
                fetch: demo_hearing(Found::Nothing),
            };
        }
    }

    /// The island's lyrics button: open the panel for the playing track,
    /// or close it.
    pub(in crate::ui) fn toggle_lyrics(&mut self, cx: &mut Context<Self>) {
        if matches!(self.playback.player.lyrics, LyricsPanel::Open { .. }) {
            self.playback.player.lyrics = LyricsPanel::Closed;
        } else if let Some(track) = self.active_playback_key() {
            self.ask_lyrics(track, cx);
        }
        cx.notify();
    }

    /// Ask for `track`'s text; the panel shows the answer if it is
    /// still open on that track when it comes.
    fn ask_lyrics(&mut self, track: ChatMessage, cx: &mut Context<Self>) {
        let meta = self.lyrics_meta(track);
        let duration = self.playback.track_duration().unwrap_or(0.);
        // screen-scope: the player and its lyrics are the app's, not an account's.
        let task = cx.spawn(async move |this, cx| {
            let (tell, mut told) = futures_channel::mpsc::unbounded();
            let asked = cx.background_spawn(async move {
                let root = qiro::settings::safe_app_root();
                let early = |lyrics: &Lyrics| {
                    let _ = tell.unbounded_send(lyrics.clone());
                };
                qiro::lyrics::fetch(
                    root.as_deref(),
                    &meta.title,
                    &meta.subtitle,
                    duration,
                    &early,
                )
            });
            // Ends with `tell`, which goes with the last answer.
            while let Ok(lyrics) = told.recv().await {
                let _ = this.update(cx, |this, cx| {
                    if let LyricsPanel::Open {
                        track: asked,
                        fetch: LyricsFetch::Loading { early, .. },
                    } = &mut this.playback.player.lyrics
                        && *asked == track
                    {
                        *early = Some(better(early.as_ref(), lyrics));
                        cx.notify();
                    }
                });
            }
            let answer = asked.await;
            let _ = this.update(cx, |this, cx| {
                let LyricsPanel::Open {
                    track: asked,
                    fetch: fetch @ LyricsFetch::Loading { .. },
                } = &mut this.playback.player.lyrics
                else {
                    return;
                };
                if *asked != track {
                    return;
                }
                let LyricsFetch::Loading { early, .. } = &*fetch else {
                    return;
                };
                *fetch = match answer {
                    Ok(Some(lyrics)) => {
                        LyricsFetch::Answered(Found::Text(better(early.as_ref(), lyrics)))
                    }
                    Ok(None) => LyricsFetch::Answered(Found::Nothing),
                    Err(_) => LyricsFetch::Answered(Found::Unreachable),
                };
                cx.notify();
            });
        });
        self.playback.player.lyrics = LyricsPanel::Open {
            track,
            fetch: LyricsFetch::Loading {
                early: None,
                _task: task,
            },
        };
    }

    /// While the words of what plays are open, the next song's are fetched
    /// too, onto the disk: they are there when it starts.
    pub(super) fn lyrics_ahead(
        &mut self,
        now: ChatMessage,
        next: Option<ChatMessage>,
        cx: &mut Context<Self>,
    ) {
        let LyricsPanel::Open { track, fetch } = &self.playback.player.lyrics else {
            return;
        };
        let Some(next) = next.filter(|next| *next != now) else {
            return;
        };
        let asked = self.playback.player.lyrics_ahead.as_ref();
        if *track != now
            || matches!(fetch, LyricsFetch::Loading { .. })
            || asked.is_some_and(|(asked, _)| *asked == next)
            || self.demo_session.is_some()
        {
            return;
        }
        let seconds = match self.cloud_seconds(next.message) {
            Some(seconds) => seconds,
            None => match self.track_source(next.chat, next.message) {
                Some(source) if source.kind == PlaybackKind::Audio => source.duration,
                _ => return,
            },
        };
        let meta = self.track_meta_for(next.chat, next.message, PlaybackKind::Audio);
        let task = cx.background_spawn(async move {
            let root = qiro::settings::safe_app_root();
            let _ = qiro::lyrics::fetch(
                root.as_deref(),
                &meta.title,
                &meta.subtitle,
                seconds,
                &|_| {},
            );
        });
        self.playback.player.lyrics_ahead = Some((next, task));
    }

    fn lyrics_meta(&self, track: ChatMessage) -> TrackMeta {
        self.playback
            .active
            .track()
            .and_then(|t| t.meta.clone())
            .unwrap_or_else(|| self.track_meta_for(track.chat, track.message, PlaybackKind::Audio))
    }

    /// After the services' answer: done, or listening to the song. A song
    /// without its sound yet stays as it is and is asked about again.
    fn listen_for_lyrics(&mut self, track: ChatMessage, cx: &mut Context<Self>) {
        let LyricsPanel::Open {
            fetch: LyricsFetch::Answered(found),
            ..
        } = &self.playback.player.lyrics
        else {
            return;
        };
        let found = found.clone();
        let timed = matches!(&found, Found::Text(song) if song.lyrics.synced);
        let seconds = self.playback.track_duration().unwrap_or(0.);
        let next = if timed || self.demo_session.is_some() || seconds > qiro::speech::MAX_SONG_SECS
        {
            LyricsFetch::Done(found)
        } else if !self.has_sound() || self.cloud_is_loading() {
            return;
        } else if let Some(file) = self.players.audio.file().map(PathBuf::from) {
            self.hear_lyrics(track, found, file, seconds, cx)
        } else {
            return;
        };
        self.playback.player.lyrics = LyricsPanel::Open { track, fetch: next };
    }

    /// Listen to `file` for the words of `track`, or for the times of the
    /// words already `found`.
    fn hear_lyrics(
        &self,
        track: ChatMessage,
        found: Found,
        file: PathBuf,
        seconds: f64,
        cx: &mut Context<Self>,
    ) -> LyricsFetch {
        let meta = self.lyrics_meta(track);
        let cancelled = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicU32::new(0));
        let text = match &found {
            Found::Text(song) => Some(song.lyrics.clone()),
            Found::Nothing | Found::Unreachable => None,
        };
        let (stop, heard) = (cancelled.clone(), progress.clone());
        // screen-scope: the player and its lyrics are the app's, not an account's.
        let task = cx.spawn(async move |this, cx| {
            let (tell, mut told) = futures_channel::mpsc::unbounded();
            let without_text = text.is_none();
            let listening = cx.background_spawn(async move {
                // A song without a text shows its lines as they are heard.
                let so_far = |words: Vec<qiro::lyrics::Heard>| {
                    if without_text && let Some(lyrics) = qiro::lyrics::from_words(&words) {
                        let _ = tell.unbounded_send(lyrics);
                    }
                };
                let kept = qiro::settings::safe_app_root().and_then(|root| {
                    qiro::speech::kept_at(&root, &meta.title, &meta.subtitle, seconds)
                });
                let words = match kept.as_deref().and_then(qiro::speech::read_kept) {
                    Some(words) => words,
                    None => {
                        let sound = speech_sound(&file, qiro::speech::MAX_SONG_SECS, &stop)?;
                        qiro::speech::song(
                            &sound,
                            &meta.title,
                            kept.as_deref(),
                            &stop,
                            &heard,
                            &so_far,
                        )?
                    }
                };
                match text {
                    Some(text) => qiro::lyrics::align(&text, &words),
                    None => qiro::lyrics::from_words(&words),
                }
            });
            while let Ok(lyrics) = told.recv().await {
                let _ = this.update(cx, |this, cx| {
                    if let LyricsPanel::Open {
                        track: asked,
                        fetch: LyricsFetch::Hearing { found, .. },
                    } = &mut this.playback.player.lyrics
                        && *asked == track
                    {
                        let old = match &*found {
                            Found::Text(old) => Some(old),
                            Found::Nothing | Found::Unreachable => None,
                        };
                        *found = Found::Text(better(old, lyrics));
                        cx.notify();
                    }
                });
            }
            let lyrics = listening.await;
            let _ = this.update(cx, |this, cx| {
                let LyricsPanel::Open {
                    track: asked,
                    fetch,
                } = &mut this.playback.player.lyrics
                else {
                    return;
                };
                let LyricsFetch::Hearing { found, .. } = &*fetch else {
                    return;
                };
                if *asked != track {
                    return;
                }
                let found = match (lyrics, found) {
                    (Some(lyrics), Found::Text(old)) => {
                        Found::Text(Rc::new(Karaoke::in_place_of(old, lyrics)))
                    }
                    (Some(lyrics), _) => Found::Text(Rc::new(Karaoke::new(lyrics))),
                    (None, found) => found.clone(),
                };
                *fetch = LyricsFetch::Done(found);
                cx.notify();
            });
        });
        LyricsFetch::Hearing {
            found,
            progress,
            bar: Glide::settled(0., surface_reveal::now(), crate::ui::motion::linear),
            _cancel: CancelOnDrop(cancelled),
            _task: task,
        }
    }

    /// What the open panel shows; a new track asks for its own text, no
    /// track closes it.
    fn lyrics_shown(&mut self, cx: &mut Context<Self>) -> Option<LyricsShown> {
        let LyricsPanel::Open { track, .. } = &self.playback.player.lyrics else {
            return None;
        };
        let open_on = *track;
        match self.active_playback_key() {
            Some(now) if self.active_playback_kind() == PlaybackKind::Audio => {
                if now != open_on {
                    self.ask_lyrics(now, cx);
                }
            }
            _ => {
                self.playback.player.lyrics = LyricsPanel::Closed;
                return None;
            }
        }
        let track = self.active_playback_key()?;
        self.listen_for_lyrics(track, cx);
        let meta = self.lyrics_meta(track);
        let waits = self.waits_for_sound();
        let animate = surface_reveal::animate(cx);
        let LyricsPanel::Open { fetch, .. } = &mut self.playback.player.lyrics else {
            return None;
        };
        Some(LyricsShown {
            track,
            title: meta.title,
            subtitle: meta.subtitle,
            text: match fetch {
                LyricsFetch::Loading { early: None, .. } => LyricsText::Loading,
                LyricsFetch::Loading {
                    early: Some(song), ..
                } => LyricsText::Done(Found::Text(song.clone())),
                // Its sound is on the way and may have the words.
                LyricsFetch::Answered(Found::Nothing | Found::Unreachable) if waits => {
                    LyricsText::Loading
                }
                LyricsFetch::Answered(found) | LyricsFetch::Done(found) => {
                    LyricsText::Done(found.clone())
                }
                LyricsFetch::Hearing {
                    found,
                    progress,
                    bar,
                    ..
                } => {
                    let now = surface_reveal::now();
                    let part = progress.load(Ordering::Relaxed) as f32 / 1000.;
                    bar.go(part, BAR_RUN, animate, now);
                    LyricsText::Hearing(found.clone(), bar.value(now))
                }
            },
        })
    }

    /// The words, in the page's ink or white beside a chat, or how they are
    /// doing.
    fn lyrics_body(
        &mut self,
        text: &LyricsText,
        track: ChatMessage,
        stage: Stage,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (ink, muted, ground) = if stage.big {
            let theme = self.music_theme(cx);
            (theme.foreground, theme.muted_foreground, theme.background)
        } else {
            let ink = gpui_kit::white();
            (ink, ink.opacity(0.7), gpui_kit::black().opacity(0.7))
        };
        let (found, heard) = match text {
            LyricsText::Loading => {
                return status_line(tr(keys::Q_AV_LYRICS_LOADING), muted).into_any_element();
            }
            LyricsText::Hearing(found, part) => (found, Some(*part)),
            LyricsText::Done(found) => (found, None),
        };
        if heard.is_some() {
            self.request_animation_tick(20, cx);
        }
        let Found::Text(song) = found else {
            return match (heard, found) {
                (Some(part), _) => {
                    let text = if part > 0. {
                        keys::Q_AV_LYRICS_RECOGNIZING
                    } else {
                        keys::Q_AV_LYRICS_PREPARING
                    };
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(hearing_status(tr(text), part, muted))
                        .into_any_element()
                }
                (None, Found::Unreachable) => status_line(tr(keys::Q_AV_LYRICS_FAILED), muted)
                    .id("lyrics-retry")
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.ask_lyrics(track, cx);
                        cx.notify();
                    }))
                    .into_any_element(),
                (None, _) => status_line(tr(keys::Q_AV_LYRICS_MISSING), muted).into_any_element(),
            };
        };
        let moving = song.lyrics.synced && self.is_playing();
        let still = crate::ui::motion::interface_animations_off();
        if !still && (moving || song.settling()) {
            self.request_animation_tick(60, cx);
        }
        let playing = Playing {
            at_ms: (self.active_position_secs().unwrap_or(0.).max(0.) * 1000.) as u64,
            speed: self.players.speed,
            moving,
        };
        // Lines that have their times are still being heard.
        let doing = tr(if song.lyrics.synced {
            keys::Q_AV_LYRICS_RECOGNIZING
        } else {
            keys::Q_AV_LYRICS_TIMING
        });
        let words = karaoke(song.clone(), stage, playing, ink, cx);
        // The words are there already; their times are on the way.
        let now = surface_reveal::now();
        let animate = surface_reveal::animate(cx);
        let times = &mut self.frame.surfaces.lyrics_times;
        let drawn = times.follow(heard, 0, animate, now);
        if times.moving(now) {
            self.request_animation_tick(60, cx);
        }
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .child(words)
            .children(drawn.map(|times| {
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom(px(16.))
                    .opacity(times.shown)
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .px(px(18.))
                            .py(px(9.))
                            .rounded_full()
                            .bg(ground)
                            .child(hearing_status(doing, times.value, ink.opacity(0.84))),
                    )
            }))
            .into_any_element()
    }

    /// The words beside the cover in the music player, asked for by
    /// themselves; or how they are doing in their place.
    pub(in crate::ui) fn lyrics_column(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<(AnyElement, Words)> {
        if matches!(self.playback.player.lyrics, LyricsPanel::Closed)
            && self.demo_session.is_none()
            && self.active_playback_kind() == PlaybackKind::Audio
            && let Some(track) = self.active_playback_key()
        {
            self.ask_lyrics(track, cx);
        }
        let shown = self.lyrics_shown(cx)?;
        let there = match shown.text {
            LyricsText::Done(Found::Text(ref song))
            | LyricsText::Hearing(Found::Text(ref song), _) => Words::There(song.sung_at()),
            LyricsText::Loading | LyricsText::Hearing(..) => Words::Coming,
            LyricsText::Done(_) => Words::Missing,
        };
        let body = self.lyrics_body(&shown.text, shown.track, Stage { big: true }, cx);
        Some((body, there))
    }

    /// The panel over the history's right side, while it is open and music
    /// plays. It slides in from the edge and back out.
    pub(in crate::ui) fn lyrics_panel(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        // The open music player shows the words itself.
        let state = if self.music.is_open() {
            None
        } else {
            self.lyrics_shown(cx)
        };
        let now = surface_reveal::now();
        let animate = surface_reveal::animate(cx);
        let presence = &mut self.frame.surfaces.lyrics;
        let drawn = presence.follow(state, 0, animate, now);
        if presence.moving(now) {
            self.request_animation_tick(60, cx);
        }
        let surface_reveal::Drawn { value, shown, .. } = drawn?;
        let LyricsShown {
            track,
            title,
            subtitle,
            text,
        } = value;
        if !self.music.is_open() {
            let playing = self.music_playing(cx);
            if self.follow_music_colors(playing.as_ref(), animate, now, cx) {
                self.request_animation_tick(60, cx);
            }
            self.live_music(now, cx);
        }
        // Under the header and over the composer, wherever they stand.
        let insets = self.history_insets();
        let top = match self.conversation_frame() {
            ConversationFrame::Stacked => px(HEADER_HEIGHT),
            ConversationFrame::Floating(_) => insets.top,
        };
        let theme = cx.theme();
        let ink = gpui_kit::white();
        let muted = ink.opacity(0.7);
        let button = ink.opacity(0.14);
        let button_hover = ink.opacity(0.22);
        let shadow = crate::ui::chrome::frames::card_shadow(theme);

        let head = div()
            .h(px(HEAD_H))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(10.))
            .child(
                div()
                    .id("lyrics-close")
                    .size(px(36.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .role(Role::Button)
                    .aria_label(tr(keys::CLOSE))
                    .bg(button)
                    .hover(move |s| s.bg(button_hover))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.playback.player.lyrics = LyricsPanel::Closed;
                        cx.notify();
                    }))
                    .child(Icon::new(IconName::X).size(px(16.)).text_color(ink)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(super::super::bidi_line::name_line(title)),
                    )
                    .when(!subtitle.is_empty(), |this| {
                        this.child(
                            div()
                                .truncate()
                                .text_size(px(13.))
                                .text_color(muted)
                                .child(super::super::bidi_line::one_line_plain(subtitle)),
                        )
                    }),
            );

        let body = self.lyrics_body(&text, track, Stage { big: false }, cx);

        Some(
            div()
                .absolute()
                .top(top + px(8.))
                .bottom(insets.bottom + px(8.))
                .right(px(8. - 24. * (1. - shown)))
                .w(px(PANEL_W))
                .opacity(shown)
                .child(
                    div()
                        .id("lyrics-panel")
                        .size_full()
                        .occlude()
                        .flex()
                        .flex_col()
                        .rounded(px(22.))
                        .clip_rounded()
                        .shadow(shadow)
                        .text_color(ink)
                        .role(Role::Group)
                        .aria_label(tr(keys::Q_AV_LYRICS))
                        .child(self.lyrics_ground())
                        .child(head)
                        .child(body),
                )
                .into_any_element(),
        )
    }
}

/// `lyrics` in place of `old`: the very same text stays as it moves.
fn better(old: Option<&Rc<Karaoke>>, lyrics: Lyrics) -> Rc<Karaoke> {
    match old {
        Some(old) if old.lyrics == lyrics => old.clone(),
        Some(old) => Rc::new(Karaoke::in_place_of(old, lyrics)),
        None => Rc::new(Karaoke::new(lyrics)),
    }
}

fn status_line(text: &'static str, color: Hsla) -> Div {
    div()
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .px(px(24.))
        .text_center()
        .text_size(px(14.))
        .text_color(color)
        .child(text)
}

/// How the listening goes: the words over a thin bar.
fn hearing_status(text: &'static str, part: f32, color: Hsla) -> Div {
    const BAR_W: f32 = 160.;
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(6.))
        .text_size(px(14.))
        .line_height(px(18.))
        .text_color(color)
        .child(text)
        .child(
            div()
                .w(px(BAR_W))
                .h(px(2.))
                .rounded_full()
                .bg(color.opacity(0.2))
                .child(
                    div()
                        .h_full()
                        .w(px(BAR_W * part.clamp(0., 1.)))
                        .rounded_full()
                        .bg(color),
                ),
        )
}

/// Two fifths heard, for the screenshots.
#[cfg(feature = "demo-capture")]
fn demo_hearing(found: Found) -> LyricsFetch {
    LyricsFetch::Hearing {
        found,
        progress: Arc::new(AtomicU32::new(400)),
        bar: Glide::settled(0.4, surface_reveal::now(), crate::ui::motion::linear),
        _cancel: CancelOnDrop(Arc::default()),
        _task: Task::ready(()),
    }
}
