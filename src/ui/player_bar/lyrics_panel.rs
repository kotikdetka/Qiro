//! The lyrics panel: Qiro's column of timed lyrics beside the chat
//! (`qiro/music/qiro_lyrics_ui.cpp`, `LyricsPanel`): 340 wide, a
//! 56-high head with the title, the artist and a close button, then the
//! lines in bold 24/32 (`karaoke.rs`). The surface takes the cover's
//! colours (`music::palette`), the words on it are white. The text
//! comes from `qiro::lyrics`.
#![deny(clippy::indexing_slicing)]

use super::karaoke::{Karaoke, Playing, Stage, karaoke};
use super::*;
use crate::ui::chrome::frame::ConversationFrame;
use crate::ui::conversation::header_view::HEADER_HEIGHT;
use crate::ui::music::palette;
use crate::ui::surface_reveal;
use qiro::ids::ChatMessage;
use qiro::lyrics::Lyrics;
use std::rc::Rc;

const PANEL_W: f32 = 340.;
const HEAD_H: f32 = 56.;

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
    /// The services are being asked; the task ends with the answer.
    Loading {
        _task: Task<()>,
    },
    Ready(Rc<Karaoke>),
    Missing,
    Failed,
}

/// What the panel draws, kept while it slides away.
#[derive(Clone, PartialEq)]
pub(in crate::ui) struct LyricsShown {
    track: ChatMessage,
    title: String,
    subtitle: String,
    text: LyricsText,
}

#[derive(Clone, PartialEq)]
enum LyricsText {
    Loading,
    Ready(Rc<Karaoke>),
    Missing,
    Failed,
}

impl QiroApp {
    /// A screenshot demo's made-up lines, timed by the word around `at_ms`,
    /// for the track that is playing.
    #[cfg(feature = "demo-capture")]
    pub(in crate::ui) fn demo_lyrics(&mut self, at_ms: u64) {
        use qiro::lyrics::{LyricLine, LyricWord};
        const LINES: [&str; 11] = [
            "Город уснул, и гаснут окна",
            "Только фонари не спят",
            "Я иду вдоль тихой набережной",
            "И считаю всё подряд",
            "Огни на той стороне реки",
            "Горят, как будто ждут меня",
            "И ветер носит обрывки песен",
            "Которых не помню я",
            "Останься до первого света",
            "Останься, пока не рассвело",
            "Пусть будет одно только лето",
        ];
        const LINE_MS: u64 = 4_000;
        const WORD_MS: u64 = 520;
        let Some(track) = self.active_playback_key() else {
            return;
        };
        let start = at_ms.saturating_sub(LINE_MS * 4 + WORD_MS * 5 / 2);
        let lines = (0_u64..).zip(LINES).map(|(line, text)| {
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
                at_ms,
                text: text.into(),
                words,
            }
        });
        self.playback.player.lyrics = LyricsPanel::Open {
            track,
            fetch: LyricsFetch::Ready(Rc::new(Karaoke::new(Lyrics {
                synced: true,
                lines: lines.collect(),
            }))),
        };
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
        let meta = self
            .playback
            .active
            .track()
            .and_then(|t| t.meta.clone())
            .unwrap_or_else(|| self.track_meta_for(track.chat, track.message, PlaybackKind::Audio));
        let duration = self.playback.track_duration().unwrap_or(0.);
        // screen-scope: the player and its lyrics are the app's, not an account's.
        let task = cx.spawn(async move |this, cx| {
            let answer = cx
                .background_spawn(async move {
                    qiro::lyrics::fetch(&meta.title, &meta.subtitle, duration)
                })
                .await;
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
                *fetch = match answer {
                    Ok(Some(lyrics)) => LyricsFetch::Ready(Rc::new(Karaoke::new(lyrics))),
                    Ok(None) => LyricsFetch::Missing,
                    Err(_) => LyricsFetch::Failed,
                };
                cx.notify();
            });
        });
        self.playback.player.lyrics = LyricsPanel::Open {
            track,
            fetch: LyricsFetch::Loading { _task: task },
        };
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
        let meta = self
            .playback
            .active
            .track()
            .and_then(|t| t.meta.clone())
            .unwrap_or_else(|| self.track_meta_for(track.chat, track.message, PlaybackKind::Audio));
        let LyricsPanel::Open { fetch, .. } = &self.playback.player.lyrics else {
            return None;
        };
        Some(LyricsShown {
            track,
            title: meta.title,
            subtitle: meta.subtitle,
            text: match fetch {
                LyricsFetch::Loading { .. } => LyricsText::Loading,
                LyricsFetch::Ready(lyrics) => LyricsText::Ready(lyrics.clone()),
                LyricsFetch::Missing => LyricsText::Missing,
                LyricsFetch::Failed => LyricsText::Failed,
            },
        })
    }

    /// The words, white on the cover's deep colours, or how they are doing.
    fn lyrics_body(
        &self,
        text: &LyricsText,
        track: ChatMessage,
        stage: Stage,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ink = gpui_kit::white();
        let muted = if stage.big {
            self.music_theme(cx).muted_foreground
        } else {
            ink.opacity(0.7)
        };
        match text {
            LyricsText::Ready(song) if song.lyrics.synced => {
                let moving = self.is_playing();
                let still = crate::ui::motion::interface_animations_off();
                if !still && (moving || song.settling()) {
                    self.request_animation_tick(60, cx);
                }
                let playing = Playing {
                    at_ms: (self.active_position_secs().unwrap_or(0.).max(0.) * 1000.) as u64,
                    speed: self.players.speed,
                    moving,
                };
                karaoke(song.clone(), stage, playing, ink, cx)
            }
            LyricsText::Ready(song) => plain_lines(&song.lyrics, ink),
            LyricsText::Failed => status_line(tr(keys::Q_AV_LYRICS_FAILED), muted)
                .id("lyrics-retry")
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.ask_lyrics(track, cx);
                    cx.notify();
                }))
                .into_any_element(),
            LyricsText::Missing => {
                status_line(tr(keys::Q_AV_LYRICS_MISSING), muted).into_any_element()
            }
            LyricsText::Loading => {
                status_line(tr(keys::Q_AV_LYRICS_LOADING), muted).into_any_element()
            }
        }
    }

    /// The words beside the cover in the music player, asked for by
    /// themselves; false with how they are doing in their place.
    pub(in crate::ui) fn lyrics_column(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<(AnyElement, bool)> {
        if matches!(self.playback.player.lyrics, LyricsPanel::Closed)
            && self.demo_session.is_none()
            && self.active_playback_kind() == PlaybackKind::Audio
            && let Some(track) = self.active_playback_key()
        {
            self.ask_lyrics(track, cx);
        }
        let shown = self.lyrics_shown(cx)?;
        let there = matches!(shown.text, LyricsText::Ready(_));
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
                        .overflow_hidden()
                        .rounded(px(22.))
                        .bg(palette::deep(self.music_colors()))
                        .shadow(shadow)
                        .text_color(ink)
                        .role(Role::Group)
                        .aria_label(tr(keys::Q_AV_LYRICS))
                        .child(head)
                        .child(body),
                )
                .into_any_element(),
        )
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

/// Untimed text: every line at the same weight, scrolled by hand.
fn plain_lines(lyrics: &Lyrics, ink: Hsla) -> AnyElement {
    div()
        .id("lyrics-plain")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .px(px(16.))
        .py(px(12.))
        .gap(px(4.))
        .children(lyrics.lines.iter().map(|line| {
            div()
                .text_size(px(20.))
                .line_height(px(28.))
                .font_weight(FontWeight::BOLD)
                .text_color(ink.opacity(0.84))
                .child(line.text.clone())
        }))
        .into_any_element()
}
