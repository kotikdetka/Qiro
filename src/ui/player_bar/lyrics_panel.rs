//! The lyrics panel: Qiro's column of timed lyrics beside the chat
//! (`qiro/music/qiro_lyrics_ui.cpp`, `LyricsPanel`): 340 wide, a
//! 56-high head with the title, the artist and a close button, then the
//! lines in bold 24/32. Surface and text are the theme's, as in mokaGram's
//! side panel. The line being sung is at full strength; the others fade
//! with distance (past 0.34, upcoming 0.44, 0.04 less a line, 0.22 at
//! least). A click on a timed line seeks there. The text comes from LRCLIB
//! (`qiro::lyrics`).
#![deny(clippy::indexing_slicing)]

use super::*;
use crate::ui::surface_reveal;
use qiro::ids::ChatMessage;
use qiro::lyrics::Lyrics;
use std::rc::Rc;
use std::time::Duration;

const PANEL_W: f32 = 340.;
const HEAD_H: f32 = 56.;
/// Lines shown before the one being sung.
const LINES_BEFORE: usize = 2;
const LINES_AFTER: usize = 12;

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
    /// LRCLIB is being asked; the task ends with the answer.
    Loading {
        _task: Task<()>,
    },
    Ready(Rc<Lyrics>),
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
    Ready(Rc<Lyrics>),
    Missing,
    Failed,
}

impl QiroApp {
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

    /// Ask LRCLIB for `track`'s text; the panel shows the answer if it is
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
                    Ok(Some(lyrics)) => LyricsFetch::Ready(Rc::new(lyrics)),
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

    /// The words, or how they are doing.
    fn lyrics_body(
        &self,
        text: &LyricsText,
        track: ChatMessage,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let pos_ms = (self.active_position_secs().unwrap_or(0.).max(0.) * 1000.) as u64;
        let (ink, muted) = (cx.theme().foreground, cx.theme().muted_foreground);
        match text {
            LyricsText::Ready(lyrics) if lyrics.synced => {
                synced_lines(lyrics.clone(), pos_ms, ink, cx)
            }
            LyricsText::Ready(lyrics) => plain_lines(lyrics, ink),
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
    /// themselves.
    pub(in crate::ui) fn lyrics_column(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if matches!(self.playback.player.lyrics, LyricsPanel::Closed)
            && self.demo_session.is_none()
            && self.active_playback_kind() == PlaybackKind::Audio
            && let Some(track) = self.active_playback_key()
        {
            self.ask_lyrics(track, cx);
        }
        let shown = self.lyrics_shown(cx)?;
        Some(self.lyrics_body(&shown.text, shown.track, cx))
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
        let insets = self.conversation_frame().insets();
        let theme = cx.theme();
        let ink = theme.foreground;
        let muted = theme.muted_foreground;
        let surface = theme.popover;
        let button = theme.secondary;
        let button_hover = theme.secondary_hover;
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

        let body = self.lyrics_body(&text, track, cx);

        Some(
            div()
                .absolute()
                .top(insets.top + px(8.))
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
                        .bg(surface)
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

/// The timed lines around the one being sung, which slides up into place
/// when it changes.
fn synced_lines(
    lyrics: Rc<Lyrics>,
    pos_ms: u64,
    ink: Hsla,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let current = lyrics.current(pos_ms);
    let anchor = current.unwrap_or(0);
    let first = anchor.saturating_sub(LINES_BEFORE);
    let rows: Vec<AnyElement> = lyrics
        .lines
        .iter()
        .enumerate()
        .skip(first)
        .take(LINES_BEFORE + 1 + LINES_AFTER)
        .map(|(ix, line)| {
            let alpha = match current {
                Some(now) if ix == now => 1.,
                Some(now) if ix < now => (0.34 - 0.04 * (now - ix) as f32).max(0.22),
                Some(now) => (0.44 - 0.04 * (ix - now) as f32).max(0.22),
                None => (0.44 - 0.04 * ix as f32).max(0.22),
            };
            let at = line.at_ms as f64 / 1000.;
            div()
                .id(("lyrics-line", ix))
                .w_full()
                .py(px(4.))
                .text_size(px(24.))
                .line_height(px(32.))
                .font_weight(FontWeight::BOLD)
                .text_color(ink.opacity(alpha))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.seek_active_to(at, cx)))
                .child(if line.text.is_empty() {
                    "♪".to_string()
                } else {
                    line.text.clone()
                })
                .into_any_element()
        })
        .collect();
    let column = div()
        .relative()
        .flex()
        .flex_col()
        .px(px(16.))
        .pt(px(16.))
        .children(rows);
    let column = if crate::ui::motion::interface_animations_off() {
        column.into_any_element()
    } else {
        column
            .with_animation(
                ("lyrics-step", anchor),
                Animation::new(Duration::from_millis(360)),
                |column, t| {
                    let t = 1. - (1. - t).powi(3);
                    column.top(px(32. * (1. - t)))
                },
            )
            .into_any_element()
    };
    div()
        .flex_1()
        .min_h_0()
        .overflow_hidden()
        .child(column)
        .into_any_element()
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
