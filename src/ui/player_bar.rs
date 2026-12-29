//! The "now playing" bar and the playlist behind it.
//!
//! Telegram Desktop shows a bar above the chat while a voice note or a music
//! file plays (`media/player/media_player_widget.cpp`): play/pause,
//! previous/next, title and performer, progress, speed, volume, repeat and
//! order, close. It stays when the user opens another chat, a click on the
//! title jumps to the message, and the playlist
//! (`media_player_instance.cpp`) continues on its own: a voice note goes on
//! to the next voice note, music walks the chat's audio files by the
//! repeat / order settings. The OS media keys and the Now Playing widget
//! drive the same controls (`qiro::media_session`).
//!
//! The bar keeps to this module and is added to the conversation column by
//! one call, above the call bar and the chat's own bars.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::message_media::{AudioScrubber, ScrubberFace};
use super::playback::PlaybackKind;
use super::playback_state::SeekSite;
use super::pressable::PressableDiv;
use super::*;
use crate::ui::chrome::bars::BarLine;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use owner::Whose;
use qiro::ids::{ChatId, MessageId};
use qiro::lang::{keys, tr};
use qiro::media_session::{self, Command, NowPlaying};
use qiro::playlist::{self, Move, OrderMode, RepeatMode, ShuffleState, Step};
use qiro::telegram::envelope::MessageContent;
use qiro::voice::format_voice_duration;

/// What the bar shows about the active track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TrackMeta {
    pub(super) title: String,
    pub(super) subtitle: String,
}

/// Player-bar state that outlives a chat switch.
#[derive(Default)]
pub(super) struct PlayerBarState {
    /// The bar's own progress slider (the row has another one), one for
    /// each window that draws the bar (`None`: the main window). A slider
    /// keeps the geometry of its last paint and maps a press through it,
    /// so one slider drawn in two windows sought with the other window's
    /// layout (docs/decisions/lock-field-per-window.md, "Rejected").
    pub(super) sliders: std::collections::HashMap<Option<ChatId>, Entity<SliderState>>,
    pub(super) repeat: RepeatMode,
    pub(super) order: OrderMode,
    pub(super) shuffle: ShuffleState,
    shuffle_seed: u64,
    /// Files fetched ahead for the track that plays (`queue`).
    fetched: Vec<qiro::ids::FileId>,
    held_song: Option<queue::HeldSong>,
    /// The search's songs one was started from (`queue`), in their order.
    pub(super) found: Vec<qiro::state::HistoryMessage>,
    /// The tracks the player goes through by itself.
    run: Option<queue::Run>,
    /// The chat's playable ids, kept while its messages are unchanged.
    playlist: PlaylistCache,
    /// The music island's face (`island`).
    pub(super) island: island::IslandView,
    /// The lyrics panel (`lyrics_panel`).
    pub(super) lyrics: lyrics_panel::LyricsPanel,
    /// The next song's text, asked for while the panel is open.
    lyrics_ahead: Option<(qiro::ids::ChatMessage, Task<()>)>,
}

/// A chat's playlist (`playlist_audio_ids`) for one state of its loaded
/// messages: the ids come from `HistoryMessages::revision`, which moves on
/// any change, so the answer is the one a fresh scan would give.
#[derive(Default)]
pub(super) struct PlaylistCache(std::cell::RefCell<Option<(i64, u64, std::rc::Rc<[i64]>)>>);

impl PlaylistCache {
    /// The ids for `chat` at `revision`: the kept ones, or `compute`d anew
    /// and kept.
    pub(super) fn ids(
        &self,
        chat: i64,
        revision: u64,
        compute: impl FnOnce() -> Vec<i64>,
    ) -> std::rc::Rc<[i64]> {
        if let Ok(kept) = self.0.try_borrow()
            && let Some((kept_chat, kept_revision, ids)) = kept.as_ref()
            && *kept_chat == chat
            && *kept_revision == revision
        {
            return ids.clone();
        }
        let ids: std::rc::Rc<[i64]> = compute().into();
        if let Ok(mut kept) = self.0.try_borrow_mut() {
            *kept = Some((chat, revision, ids.clone()));
        }
        ids
    }
}

impl QiroApp {
    /// Title and subtitle for a message, from the chat history.
    pub(super) fn track_meta_for(
        &self,
        chat: ChatId,
        id: MessageId,
        kind: PlaybackKind,
    ) -> TrackMeta {
        if let Some(meta) = self.cloud_meta(id) {
            return meta;
        }
        let message = self
            .session_of(Whose::Player)
            .and_then(|session| Some((session, self.track_message(chat, id)?)));
        // A saved-music track has no message: its id is the negated file id.
        if id.0 < 0
            && let Some(track) = self.saved_track(id)
        {
            return TrackMeta {
                title: [&track.title, &track.file_name]
                    .into_iter()
                    .find(|t| !t.trim().is_empty())
                    .cloned()
                    .unwrap_or_else(|| tr(keys::Q_AV_AUDIO).into()),
                subtitle: track.performer.clone(),
            };
        }
        match (kind, message) {
            (PlaybackKind::Audio, Some((_, m))) => {
                if let MessageContent::Audio(audio) = &m.content {
                    let title = [&audio.title, &audio.file_name]
                        .into_iter()
                        .find(|t| !t.trim().is_empty())
                        .cloned()
                        .unwrap_or_else(|| tr(keys::Q_AV_AUDIO).into());
                    return TrackMeta {
                        title,
                        subtitle: audio.performer.clone(),
                    };
                }
                // A rich message names its playing track by the file.
                if let MessageContent::RichMessage(rich) = &m.content
                    && let Some(audio) = qiro::rich::rich_audio(
                        &rich.blocks,
                        self.playback.active.track().and_then(|track| track.file),
                    )
                {
                    return TrackMeta {
                        title: [&audio.title, &audio.file_name]
                            .into_iter()
                            .find(|t| !t.trim().is_empty())
                            .cloned()
                            .unwrap_or_else(|| tr(keys::Q_AV_AUDIO).into()),
                        subtitle: audio.performer.clone(),
                    };
                }
                TrackMeta {
                    title: tr(keys::Q_AV_AUDIO).into(),
                    subtitle: String::new(),
                }
            }
            (PlaybackKind::Voice, Some((session, m))) => TrackMeta {
                title: session
                    .sender_name_and_accent(m.sender)
                    .0
                    .unwrap_or_else(|| tr(keys::Q_AV_VOICE_MESSAGE).into()),
                subtitle: tr(keys::Q_AV_VOICE_MESSAGE).into(),
            },
            (PlaybackKind::Voice, None) => TrackMeta {
                title: tr(keys::Q_AV_VOICE_MESSAGE).into(),
                subtitle: String::new(),
            },
            (PlaybackKind::Audio, None) => TrackMeta {
                title: tr(keys::Q_AV_AUDIO).into(),
                subtitle: String::new(),
            },
        }
    }

    /// The bar is about a new track (its chat and text are the track's own,
    /// set with it); called when a track starts.
    pub(super) fn note_track_started(&mut self, cx: &mut Context<Self>) {
        // Each window makes its slider for the new track when it draws.
        self.playback.player.sliders.clear();
        self.playback.player.fetched.clear();
        self.ask_player_tracks();
        self.prepare_next(cx);
        cx.notify();
    }

    /// The bar's slider in the window whose state is in place, made at its
    /// first draw for the track; the closed windows' go.
    pub(super) fn player_bar_slider(&mut self, cx: &mut Context<Self>) -> Entity<SliderState> {
        let scope = self.windows.scope;
        if let Some(slider) = self.playback.player.sliders.get(&scope) {
            return slider.clone();
        }
        let open: Vec<ChatId> = self.windows.open_windows().map(|(chat, _)| chat).collect();
        self.playback
            .player
            .sliders
            .retain(|window, _| window.is_none_or(|chat| open.contains(&chat)));
        let duration = self.playback.track_duration().map_or(0.1, |d| d.max(0.1));
        let offset = self.active_position_secs().unwrap_or(0.0);
        let slider = cx.new(|_| {
            SliderState::new()
                .label(tr(keys::Q_AV_PLAYBACK_POSITION))
                .min(0.0)
                .max(duration as f32)
                .step(0.1)
                .default_value(offset.clamp(0.0, duration) as f32)
        });
        cx.subscribe(&slider, |this, _entity, event: &SliderEvent, cx| {
            this.on_seek_event(event, cx);
        })
        .detach();
        self.playback.player.sliders.insert(scope, slider.clone());
        slider
    }

    /// Pause when playing, resume when paused.
    pub(super) fn toggle_active_playback(&mut self, cx: &mut Context<Self>) {
        if self.playback.track_duration().is_none() {
            return;
        }
        if self.is_playing() {
            self.pause_active_playback();
        } else {
            self.resume_active_playback(cx);
        }
        cx.notify();
    }

    /// The bar's close button: stop and forget the track.
    pub(super) fn close_player(&mut self, cx: &mut Context<Self>) {
        self.stop_voice_playback();
        self.stop_audio_playback();
        self.playback.player.held_song = None;
        self.playback.player.found.clear();
        self.restart_shuffle();
        media_session::publish(None);
        cx.notify();
    }

    /// After updates land: the track's message was deleted (a tombstone:
    /// deleted by anyone, a cleared history, a deleted chat), or its chat
    /// is gone (`deleteChat` removes the chat with no message update), so
    /// the track stops and the bar goes, as tdesktop stops on
    /// `itemRemoved`. A message only paged out of the loaded history plays
    /// on, and so does a profile's saved track, which is no message.
    pub(in crate::ui) fn check_playing_track(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.active_playback_key() else {
            return;
        };
        if self.playing_saved_track() {
            return;
        }
        let deleted = self.session_of(Whose::Player).is_some_and(|session| {
            !session.chats.contains_key(&key.chat.0)
                || session
                    .histories
                    .get(&key.chat.0)
                    .is_some_and(|history| history.is_tombstone(key.message))
        });
        if deleted {
            self.close_player(cx);
        }
    }

    /// Apply what the OS asked for (media keys, the Now Playing widget).
    /// While locked the OS controls are off, as tdesktop turns its system
    /// media controls off under the lock: a key pressed then does nothing.
    pub(super) fn drain_media_commands(&mut self, cx: &mut Context<Self>) {
        let commands = media_session::take_commands();
        if self.refused_while_locked() {
            return;
        }
        for command in commands {
            let playing = self.is_playing();
            match command {
                Command::Play if !playing => self.toggle_active_playback(cx),
                Command::Pause if playing => self.toggle_active_playback(cx),
                Command::Toggle => self.toggle_active_playback(cx),
                Command::Stop => self.close_player(cx),
                Command::Next => self.player_step(Step::Next, cx),
                Command::Previous => self.player_step(Step::Previous, cx),
                Command::SeekTo(secs) => self.seek_active_to(secs, cx),
                Command::Play | Command::Pause => {}
            }
        }
    }

    /// Tell the OS what is playing (cheap: deduplicated downstream).
    /// Nothing while locked: Now Playing would name the sender or the song
    /// over the lock. The unlock publishes again (`resume_after_unlock`).
    pub(super) fn publish_now_playing(&mut self) {
        if self.refused_while_locked() {
            media_session::publish(None);
            return;
        }
        let (Some(id), Some(duration), Some(position)) = (
            self.active_playback_id(),
            self.playback.track_duration(),
            self.active_position_secs(),
        ) else {
            media_session::publish(None);
            return;
        };
        let meta = match (
            self.playback
                .active
                .track()
                .and_then(|track| track.meta.as_ref()),
            self.playback.active.chat(),
        ) {
            (Some(meta), _) => meta.clone(),
            (None, Some(chat)) => self.track_meta_for(chat, id, self.active_playback_kind()),
            (None, None) => TrackMeta {
                title: tr(keys::Q_AV_AUDIO).into(),
                subtitle: String::new(),
            },
        };
        let (can_previous, can_next) = self.playlist_can_move();
        let info = NowPlaying {
            title: meta.title,
            artist: meta.subtitle,
            duration_secs: duration,
            position_secs: position,
            playing: self.is_playing(),
            rate: self.players.speed,
            can_next,
            can_previous,
        };
        media_session::publish(Some(&info));
    }

    /// Open the track's chat if needed and scroll to the message.
    /// A profile's saved track is no message: its title opens the owner's
    /// Playlist page instead, in the main window, the one that draws it.
    /// The track's chat opens at the track in the window that shows it
    /// (`route_chat_open`), so a chat window's track never scrolls the
    /// clicking window's history.
    /// A SoundCloud track opens «Сейчас играет». A track of another account
    /// brings that account on screen first.
    pub(super) fn jump_to_playing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.playing_cloud_track() {
            self.open_music_now(window, cx);
            return;
        }
        if let Some(account) = self.player_away().cloned() {
            self.switch_account(&account, "", window, cx);
            if !self.player_is_here() {
                return;
            }
        }
        if self.playing_saved_track() {
            if let Some(owner) = self.saved_track_owner()
                && !self
                    .hand_to_main_window(cx, move |this, _, cx| this.open_playlist_ui(owner, cx))
            {
                self.open_playlist_ui(owner, cx);
            }
            return;
        }
        let (Some(chat), Some(id)) = (self.playback.active.chat(), self.active_playback_id())
        else {
            return;
        };
        if self.open_chat_id() == Some(chat) {
            self.jump_to_pinned_message(id, cx);
            return;
        }
        let open = super::chat_window::ChatOpen::new(chat).at(id);
        self.select_chat_request(open, window, cx);
    }

    /// The bar, when a voice note or music file is active.
    pub(super) fn player_bar(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        // Music sits in the header's island instead.
        if self.island_shows() {
            return None;
        }
        self.active_playback_id()?;
        self.playback.track_duration()?;
        self.active_position_secs()?;
        self.player_bar_body(cx)
    }

    /// `player_bar` past its cheap check. A debug build reserves this
    /// builder's whole frame on entry, so frames that show nothing skip
    /// it (docs/decisions/main-thread-stack.md).
    /// The outer function repeats this body's first check; keep the two in step.
    #[inline(never)]
    fn player_bar_body(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let id = self.active_playback_id()?;
        let duration = self.playback.track_duration()?;
        let position = self.active_position_secs()?;
        let kind = self.active_playback_kind();
        let meta = match (
            self.playback
                .active
                .track()
                .and_then(|track| track.meta.as_ref()),
            self.playback.active.chat(),
        ) {
            (Some(meta), _) => meta.clone(),
            (None, Some(chat)) => self.track_meta_for(chat, id, kind),
            (None, None) => TrackMeta {
                title: if kind == PlaybackKind::Audio {
                    tr(keys::Q_AV_AUDIO).into()
                } else {
                    tr(keys::Q_AV_VOICE_MESSAGE).into()
                },
                subtitle: String::new(),
            },
        };
        let playing = self.is_playing();
        let slider = self.player_bar_slider(cx);
        let elapsed = self.playback.scrub().preview().unwrap_or(position);
        let time = format!(
            "{} / {}",
            format_voice_duration(elapsed as i32),
            format_voice_duration(duration as i32)
        );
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
        let music = kind == PlaybackKind::Audio;
        let like = music
            .then(|| self.playing_heart("player-bar-like", 28., 16., text_muted().into(), cx))
            .flatten();
        let lyrics_open = matches!(
            self.playback.player.lyrics,
            lyrics_panel::LyricsPanel::Open { .. }
        );
        let (can_previous, can_next) = self.playlist_can_move();
        let (repeat, order) = (self.playback.player.repeat, self.playback.player.order);
        let muted = self.players.volume.is_muted();
        // The shared trigger is white for the video overlay; the bar sits on
        // the theme surface.
        let speed_trigger = self
            .speed_label_trigger("player-bar-speed")
            .text_color(text_primary());
        let speed_dial = self.speed_dial("player-bar-speed", speed_trigger, cx);

        let icon_button = |id: &'static str, icon: IconName, label: &'static str| {
            Button::new(id)
                .icon(icon)
                .ghost()
                .small()
                .tooltip(label)
                .accessibility_label(label)
        };

        let title_block = div()
            .id("player-bar-jump")
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .role(Role::Button)
            .aria_label(tr(keys::Q_AV_GO_TO_MESSAGE))
            .tab_index(0)
            .cursor_pointer()
            .focus_ring_visible(cx.theme())
            .on_click(cx.listener(|this, _, window, cx| this.jump_to_playing(window, cx)))
            .child(
                div()
                    .text_sm()
                    .font_medium()
                    .truncate()
                    .text_color(text_primary())
                    .child(super::bidi_line::name_line(meta.title)),
            )
            .when(!meta.subtitle.is_empty(), |this| {
                this.child(
                    div()
                        .text_xs()
                        .truncate()
                        .text_color(text_muted())
                        .child(super::bidi_line::one_line_plain(meta.subtitle)),
                )
            });

        Some(
            div()
                // square: a full-width bar; top_block fills and rounds it.
                .id("player-bar")
                .flex_none()
                .flex()
                .items_center()
                .gap_1()
                .h(px(48.))
                .px_3()
                .bg(bg_canvas())
                .map(|this| self.bar_frame(this, BarLine::Under, cx))
                .role(Role::Group)
                .aria_label(tr(keys::Q_AV_NOW_PLAYING))
                .when(music, |this| {
                    this.child(
                        icon_button(
                            "player-bar-prev",
                            IconName::SkipBack,
                            tr(keys::Q_AV_PREVIOUS_TRACK),
                        )
                        .disabled(!can_previous)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.player_step(Step::Previous, cx);
                        })),
                    )
                })
                .child(
                    icon_button(
                        "player-bar-play",
                        if playing {
                            IconName::Pause
                        } else {
                            IconName::Play
                        },
                        if playing {
                            tr(keys::MAC_MENU_PLAYER_PAUSE)
                        } else {
                            tr(keys::Q_AV_PLAY)
                        },
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_active_playback(cx))),
                )
                .when(music, |this| {
                    this.child(
                        icon_button(
                            "player-bar-next",
                            IconName::SkipForward,
                            tr(keys::Q_AV_NEXT_TRACK),
                        )
                        .disabled(!can_next)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.player_step(Step::Next, cx);
                        })),
                    )
                })
                .child(title_block)
                .children(like)
                .child(
                    div().flex_none().w(px(140.)).child(
                        AudioScrubber::new(
                            "player-bar-seek",
                            &slider,
                            ScrubberFace::Line,
                            accent(),
                            QiroApp::seek_hover_handler(SeekSite::PlayerBar, cx),
                        )
                        .progress(progress)
                        .hover(hover)
                        .dragging(dragging),
                    ),
                )
                .child(
                    div()
                        .flex_none()
                        .text_xs()
                        .text_color(text_muted())
                        .child(time),
                )
                .child(speed_dial)
                .child(
                    icon_button(
                        "player-bar-volume",
                        if muted {
                            IconName::VolumeX
                        } else {
                            IconName::Volume2
                        },
                        if muted {
                            tr(keys::Q_AV_UNMUTE)
                        } else {
                            tr(keys::GROUP_CALL_CONTEXT_MUTE)
                        },
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_playback_mute(cx))),
                )
                .when(music, |this| {
                    this.child(
                        icon_button("player-bar-lyrics", IconName::Quote, tr(keys::Q_AV_LYRICS))
                            .selected(lyrics_open)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_lyrics(cx))),
                    )
                    .child(
                        icon_button(
                            "player-bar-repeat",
                            if repeat == RepeatMode::One {
                                IconName::Repeat1
                            } else {
                                IconName::Repeat
                            },
                            match repeat {
                                RepeatMode::Off => tr(keys::Q_AV_REPEAT_OFF),
                                RepeatMode::One => tr(keys::Q_AV_REPEAT_THIS_TRACK),
                                RepeatMode::All => tr(keys::Q_AV_REPEAT_ALL_TRACKS),
                            },
                        )
                        .selected(repeat != RepeatMode::Off)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.playback.player.repeat = this.playback.player.repeat.cycled();
                            cx.notify();
                        })),
                    )
                    .child(
                        icon_button(
                            "player-bar-order",
                            if order == OrderMode::Shuffle {
                                IconName::Shuffle
                            } else {
                                IconName::ArrowDownUp
                            },
                            match order {
                                OrderMode::InOrder => tr(keys::Q_AV_ORDER_IN_ORDER),
                                OrderMode::Reverse => tr(keys::Q_AV_ORDER_NEWEST_FIRST),
                                OrderMode::Shuffle => tr(keys::Q_AV_ORDER_SHUFFLE),
                            },
                        )
                        .selected(order != OrderMode::InOrder)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.cycle_play_order(cx);
                        })),
                    )
                })
                .child(
                    icon_button("player-bar-close", IconName::X, tr(keys::Q_AV_CLOSE_PLAYER))
                        .on_click(cx.listener(|this, _, _, cx| this.close_player(cx))),
                )
                .into_any_element(),
        )
    }
}

pub(in crate::ui) mod island;
mod karaoke;
mod lyrics_panel;
pub(in crate::ui) mod owner;
mod queue;
pub(in crate::ui) use lyrics_panel::LyricsPanel;
pub(in crate::ui) use lyrics_panel::{LyricsShown, Words};
pub(in crate::ui) use queue::TrackSource;

#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod cache_tests;
