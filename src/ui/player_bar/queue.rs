//! What the player goes on with: the chat's songs and voice notes, the
//! track after the one that ended, the tracks fetched ahead so that a skip
//! starts at once, and the song a voice note interrupted.
use super::*;
use crate::ui::music::Then;
use crate::ui::player_bar::owner::Whose;
use crate::ui::status_note::StatusNote;
use qiro::connect::AUTO_MEDIA_DOWNLOAD_PRIORITY;
use qiro::ids::{ChatMessage, FileId};
use qiro::state::{HistoryMessage, playlist_message_id};
use qiro::telegram::envelope::ProfileAudio;

/// How many tracks are fetched ahead: several skips in a row still land on
/// one that is there.
const AHEAD: usize = 3;

/// What starting a track takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct TrackSource {
    pub(in crate::ui) kind: PlaybackKind,
    pub(in crate::ui) file: FileId,
    pub(in crate::ui) duration: f64,
    /// A voice note already heard.
    pub(in crate::ui) listened: bool,
}

/// The song a voice note took the player from; it comes back after it.
pub(super) struct HeldSong {
    pub(super) key: ChatMessage,
    /// `None` for a SoundCloud track, which its queue knows.
    source: Option<TrackSource>,
    length: f64,
    plays: bool,
}

/// Tracks the player goes through by itself: the one the user started and
/// the one it came to. A track that is not `at` starts a run of its own.
#[derive(Clone, Copy)]
pub(super) struct Run {
    from: ChatMessage,
    at: ChatMessage,
}

fn saved_source(track: &ProfileAudio) -> TrackSource {
    TrackSource {
        kind: PlaybackKind::Audio,
        file: track.file_id,
        duration: f64::from(track.duration),
        listened: true,
    }
}

impl QiroApp {
    /// A message by id: of the loaded history, else of the lists the
    /// player goes through.
    pub(in crate::ui) fn track_message(
        &self,
        chat: ChatId,
        id: MessageId,
    ) -> Option<&HistoryMessage> {
        let session = self.session_of(Whose::Player)?;
        let history = session.histories.get(&chat.0);
        if let Some(message) = history.and_then(|h| h.messages.get(&id.0)) {
            return Some(message);
        }
        if history.is_some_and(|h| h.is_tombstone(id)) {
            return None;
        }
        let asked = session.media.player_tracks.as_ref();
        asked
            .filter(|tracks| tracks.chat == chat)
            .into_iter()
            .flat_map(|tracks| tracks.messages())
            .chain(&self.playback.player.found)
            .find(|message| message.chat_id == chat && message.id == id)
    }

    /// Where `key` stands in the found list the player goes through.
    fn found_at(&self, key: ChatMessage) -> Option<usize> {
        self.playback
            .player
            .found
            .iter()
            .position(|song| song.chat_id == key.chat && song.id == key.message)
    }

    /// A press on a song the search found: it plays, and the found list
    /// around it, songs of any chats, is what the player goes on with. On
    /// the song in the player it is pause and play.
    pub(in crate::ui) fn press_found_song(
        &mut self,
        chat: ChatId,
        id: MessageId,
        cx: &mut Context<Self>,
    ) {
        self.bring_player_here(cx);
        if self.active_playback_key() == Some(ChatMessage::new(chat, id))
            && (self.has_sound() || self.waits_for_sound())
        {
            self.toggle_active_playback(cx);
            return;
        }
        let Some(session) = self.session() else {
            return;
        };
        let found = session
            .search
            .search
            .messages
            .iter()
            .filter(|hit| matches!(hit.content, MessageContent::Audio(_)))
            .map(|hit| hit.clone().into_history())
            .collect();
        self.playback.player.found = found;
        self.restart_shuffle();
        if let Some(source) = self.track_source(chat, id) {
            self.go_to_track(chat, id, source, cx);
        }
    }

    fn saved_tracks(&self) -> impl Iterator<Item = (i64, &[ProfileAudio])> {
        self.session_of(Whose::Player)
            .into_iter()
            .flat_map(|session| &session.media.playlists)
            .map(|(owner, playlist)| (*owner, playlist.tracks()))
    }

    pub(super) fn saved_track(&self, id: MessageId) -> Option<&ProfileAudio> {
        self.saved_tracks()
            .flat_map(|(_, tracks)| tracks)
            .find(|track| playlist_message_id(track.file_id) == id)
    }

    /// The user whose saved music holds the active track.
    pub(in crate::ui) fn saved_track_owner(&self) -> Option<i64> {
        let id = self.active_playback_id()?;
        self.saved_tracks()
            .find(|(_, tracks)| {
                tracks
                    .iter()
                    .any(|track| playlist_message_id(track.file_id) == id)
            })
            .map(|(owner, _)| owner)
    }

    pub(super) fn track_source(&self, chat: ChatId, id: MessageId) -> Option<TrackSource> {
        if id.0 < 0 {
            return self.saved_track(id).map(saved_source);
        }
        match self.track_message(chat, id).map(|m| &m.content) {
            Some(MessageContent::VoiceNote(v)) => Some(TrackSource {
                kind: PlaybackKind::Voice,
                file: v.file_id,
                duration: f64::from(v.duration),
                listened: v.is_listened,
            }),
            Some(MessageContent::Audio(a)) => Some(TrackSource {
                kind: PlaybackKind::Audio,
                file: a.file_id,
                duration: f64::from(a.duration),
                listened: true,
            }),
            Some(_) => None,
            // Not loaded: a song of the Music list.
            None => self
                .shared_music(chat)
                .into_iter()
                .find(|song| song.0 == id.0)
                .map(|(_, file, duration)| TrackSource {
                    kind: PlaybackKind::Audio,
                    file,
                    duration,
                    listened: true,
                }),
        }
    }

    /// The chat's songs listed in the open shared-media Music tab (the
    /// profile's Music list), oldest first: `(message, file, seconds)`.
    /// A song played from there has its neighbours there even when the
    /// chat's history around it is not loaded.
    fn shared_music(&self, chat: ChatId) -> Vec<(i64, FileId, f64)> {
        use qiro::state::{SharedMediaMeta, SharedMediaTab};
        let Some(media) = self
            .session_of(Whose::Player)
            .map(|s| &s.media.shared_media)
        else {
            return Vec::new();
        };
        if media.chat_id() != Some(chat) {
            return Vec::new();
        }
        media
            .tab_at(SharedMediaTab::Music)
            .map(|tab| {
                tab.items
                    .iter()
                    .filter_map(|item| match &item.meta {
                        SharedMediaMeta::Music { duration, .. } if item.file.0 != 0 => {
                            Some((item.message_id.0, item.file, f64::from(*duration)))
                        }
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The ids of the list the player asked for, without what was deleted.
    fn asked_ids(&self, chat: ChatId, voice: bool) -> Vec<i64> {
        let Some(session) = self.session_of(Whose::Player) else {
            return Vec::new();
        };
        let history = session.histories.get(&chat.0);
        session
            .media
            .player_tracks
            .as_ref()
            .filter(|tracks| tracks.chat == chat && tracks.voice == voice)
            .map(|tracks| {
                tracks
                    .messages()
                    .iter()
                    .filter(|m| m.self_destruct.is_none())
                    .map(|m| m.id)
                    .filter(|id| !history.is_some_and(|h| h.is_tombstone(*id)))
                    .map(|id| id.0)
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(super) fn playlist_audio_ids(&self, chat: ChatId) -> std::rc::Rc<[i64]> {
        let loaded = self.history_audio_ids(chat);
        let mut more = self.asked_ids(chat, false);
        more.extend(self.shared_music(chat).iter().map(|song| song.0));
        if more.is_empty() {
            return loaded;
        }
        more.extend(loaded.iter());
        more.sort_unstable();
        more.dedup();
        more.into()
    }

    fn history_audio_ids(&self, chat: ChatId) -> std::rc::Rc<[i64]> {
        let history = self
            .session_of(Whose::Player)
            .and_then(|s| s.histories.get(&chat.0));
        self.playback.player.playlist.ids(
            chat.0,
            history.map_or(0, |h| h.messages.revision()),
            || {
                history
                    .map(|h| {
                        h.ordered()
                            .into_iter()
                            .filter(|m| matches!(m.content, MessageContent::Audio(_)))
                            .map(|m| m.id.0)
                            .collect()
                    })
                    .unwrap_or_default()
            },
        )
    }

    /// The chat's voice notes, oldest first. One that is gone once heard
    /// plays only when pressed.
    fn playlist_voice_ids(&self, chat: ChatId) -> Vec<i64> {
        let mut ids = self.asked_ids(chat, true);
        if let Some(history) = self
            .session_of(Whose::Player)
            .and_then(|s| s.histories.get(&chat.0))
        {
            ids.extend(
                history
                    .messages
                    .values()
                    .filter(|m| {
                        matches!(m.content, MessageContent::VoiceNote(_))
                            && m.self_destruct.is_none()
                    })
                    .map(|m| m.id.0),
            );
        }
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// The list `id` is a song of.
    fn song_ids(&self, chat: ChatId, id: MessageId) -> std::rc::Rc<[i64]> {
        if crate::ui::music::is_cloud_message(id) {
            return self.cloud_queue_ids().into();
        }
        if id.0 < 0 {
            // A saved track goes on through its owner's list, not the chat's.
            return self
                .saved_tracks()
                .map(|(_, tracks)| tracks)
                .find(|tracks| {
                    tracks
                        .iter()
                        .any(|track| playlist_message_id(track.file_id) == id)
                })
                .into_iter()
                .flatten()
                .map(|track| playlist_message_id(track.file_id).0)
                .collect();
        }
        self.playlist_audio_ids(chat)
    }

    /// Whether the bar offers previous / next for the active track.
    pub(in crate::ui) fn playlist_can_move(&self) -> (bool, bool) {
        let (Some(key), PlaybackKind::Audio) =
            (self.active_playback_key(), self.active_playback_kind())
        else {
            return (false, false);
        };
        // Previous starts the song over when none is before it. SoundCloud
        // finds more at the end of its queue.
        let mut shuffle = self.playback.player.shuffle.clone();
        let next = self
            .neighbor(PlaybackKind::Audio, key, Step::Next, false, &mut shuffle)
            .is_some_and(|next| next != key);
        (true, next || self.playing_cloud_track())
    }

    /// A saved-music track plays (`playlist_message_id`: a negated file id,
    /// never a message's).
    pub(super) fn playing_saved_track(&self) -> bool {
        self.active_playback_id().is_some_and(|id| id.0 < 0)
    }

    /// The track beside `from` by the playlist rules; `shuffle` walks along.
    fn neighbor(
        &self,
        kind: PlaybackKind,
        from: ChatMessage,
        step: Step,
        auto: bool,
        shuffle: &mut ShuffleState,
    ) -> Option<ChatMessage> {
        let current = from.message.0;
        let next = match kind {
            PlaybackKind::Voice if step == Step::Next && auto => {
                playlist::next_voice(&self.playlist_voice_ids(from.chat), current)
            }
            PlaybackKind::Voice => None,
            PlaybackKind::Audio => {
                let player = &self.playback.player;
                // After the last song comes the one at the other end, so
                // the newest song of a chat has a next one too. By itself
                // the player stops where the user started it. A SoundCloud
                // queue asks for more instead.
                let found = self.found_at(from);
                let round = player.repeat == RepeatMode::Off
                    && step == Step::Next
                    && player.order != OrderMode::Shuffle
                    && !crate::ui::music::is_cloud_message(from.message);
                // Found songs go by their places: message ids of different
                // chats may be the same.
                let (ids, chat, current) = match found {
                    Some(at) => {
                        let places = 0..player.found.len() as i64;
                        (places.collect(), ChatId(0), at as i64)
                    }
                    None => (self.song_ids(from.chat, from.message), from.chat, current),
                };
                let mv = Move {
                    chat,
                    current,
                    step,
                    auto,
                    repeat: if round {
                        RepeatMode::All
                    } else {
                        player.repeat
                    },
                    order: player.order,
                };
                // The same pick for the same track, so the one fetched
                // ahead is the one that plays.
                let seed = self.playback.player.shuffle_seed ^ current.unsigned_abs();
                let next = playlist::next_track(&ids, mv, shuffle, |n| scattered(seed, n))?;
                let next = if found.is_some() {
                    let song = player.found.get(usize::try_from(next).ok()?)?;
                    ChatMessage::new(song.chat_id, song.id)
                } else {
                    ChatMessage::new(from.chat, MessageId(next))
                };
                return Some(next).filter(|next| !(round && auto && *next == self.run_start(from)));
            }
        };
        next.map(|id| ChatMessage::new(from.chat, MessageId(id)))
    }

    /// The track the user started the run with that came to `at`.
    fn run_start(&self, at: ChatMessage) -> ChatMessage {
        self.playback
            .player
            .run
            .filter(|run| run.at == at)
            .map_or(at, |run| run.from)
    }

    /// The chat's list is still on its way, and `next` is not simply the
    /// track after `key` of those already here.
    fn next_may_arrive(&self, key: ChatMessage, next: Option<ChatMessage>) -> bool {
        let voice = self.active_playback_kind() == PlaybackKind::Voice;
        let reverse = !voice && self.playback.player.order == OrderMode::Reverse;
        let beside = next.is_some_and(|next| (next.message.0 < key.message.0) == reverse);
        !beside
            && self.found_at(key).is_none()
            && self.session_of(Whose::Player).is_some_and(|session| {
                session.connection == qiro::telegram::envelope::ConnectionState::Ready
                    && session.media.player_tracks.as_ref().is_some_and(|tracks| {
                        tracks.chat == key.chat
                            && tracks.voice == voice
                            && tracks.fetch.is_loading()
                    })
            })
    }

    /// A track the player came to by itself cannot play: it goes on.
    pub(in crate::ui) fn skip_unplayable(&mut self, cx: &mut Context<Self>) -> bool {
        // Repeating songs would come back to it without end.
        let ends = self.active_playback_kind() == PlaybackKind::Voice
            || self.playback.player.repeat == RepeatMode::Off;
        let skips = ends
            && self
                .active_playback_key()
                .is_some_and(|key| self.run_start(key) != key);
        if skips {
            self.finish_track(cx);
        }
        skips
    }

    fn playlist_neighbor(&mut self, step: Step, auto: bool) -> Option<ChatMessage> {
        let from = self.active_playback_key()?;
        let kind = self.active_playback_kind();
        let mut shuffle = std::mem::take(&mut self.playback.player.shuffle);
        let next = self.neighbor(kind, from, step, auto, &mut shuffle);
        self.playback.player.shuffle = shuffle;
        next
    }

    /// The next tracks and the previous one, nearest first.
    fn tracks_near(&self) -> Vec<ChatMessage> {
        let Some(from) = self.active_playback_key() else {
            return Vec::new();
        };
        let kind = self.active_playback_kind();
        let kept = &self.playback.player.shuffle;
        let mut walk = kept.clone();
        let next = std::iter::successors(Some(from), |at| {
            self.neighbor(
                kind,
                *at,
                Step::Next,
                kind == PlaybackKind::Voice,
                &mut walk,
            )
        });
        let mut near: Vec<ChatMessage> = next.skip(1).take(AHEAD).collect();
        near.extend(self.neighbor(kind, from, Step::Previous, false, &mut kept.clone()));
        near
    }

    /// Fetch what plays next, each file once per track.
    pub(in crate::ui) fn prepare_next(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.active_playback_key() else {
            return;
        };
        let near = self.tracks_near();
        self.lyrics_ahead(key, near.first().copied(), cx);
        if self.playing_cloud_track() {
            let mut shuffle = self.playback.player.shuffle.clone();
            if self.chat_prefs.autoplay_next
                && self
                    .neighbor(PlaybackKind::Audio, key, Step::Next, false, &mut shuffle)
                    .is_none()
            {
                self.ask_cloud_more(Then::Stay, cx);
            }
            self.fetch_cloud_ahead(&near, cx);
            return;
        }
        let saver = self
            .session_of(Whose::Player)
            .is_none_or(|session| session.settings.media_prefs.data_saver);
        // Data saver keeps to the one that plays next.
        let songs = if saver { 1 } else { near.len() };
        for (n, track) in std::iter::once(key).chain(near).enumerate() {
            let song = self
                .track_source(track.chat, track.message)
                .map(|source| source.file)
                .filter(|_| track != key && n <= songs);
            let cover =
                self.track_message(track.chat, track.message)
                    .and_then(|m| match &m.content {
                        MessageContent::Audio(audio) => audio.cover_file_id(),
                        _ => None,
                    });
            for file in song.into_iter().chain(cover) {
                self.fetch_ahead(file);
            }
        }
    }

    fn fetch_ahead(&mut self, file: FileId) {
        if self.playback.player.fetched.contains(&file) {
            return;
        }
        if let Some(live) = self.client_of(Whose::Player) {
            live.driver.session.forget_missing_files(&[file]);
        }
        if !self.file_can_play(file, Whose::Player)
            && let Some(live) = self.client_of(Whose::Player)
            && !live.driver.session.media.downloads.is_requested(file.0)
            && live
                .driver
                .download_file(file, AUTO_MEDIA_DOWNLOAD_PRIORITY)
                .is_err()
        {
            // Not sent: the next tick asks again.
            return;
        }
        self.playback.player.fetched.push(file);
    }

    /// The track that starts has its neighbours asked for.
    pub(super) fn ask_player_tracks(&mut self) {
        let Some(key) = self
            .active_playback_key()
            .filter(|key| key.message.0 > 0 && self.found_at(*key).is_none())
        else {
            return;
        };
        let voice = self.active_playback_kind() == PlaybackKind::Voice;
        if let Some(live) = self.client_of(Whose::Player) {
            // Without the answer the player goes on through what is loaded.
            let _ = live
                .driver
                .fetch_player_tracks(key.chat, voice, key.message);
        }
    }

    /// Go to a track by message id: it shows in the player at once and
    /// sounds as soon as its file can play.
    pub(in crate::ui) fn play_message(
        &mut self,
        chat: ChatId,
        id: MessageId,
        cx: &mut Context<Self>,
    ) {
        if crate::ui::music::is_cloud_message(id) {
            self.play_cloud_message(id, cx);
            return;
        }
        if self.active_playback_key() == Some(ChatMessage::new(chat, id)) && self.has_sound() {
            self.toggle_active_playback(cx);
        } else if let Some(source) = self.track_source(chat, id) {
            self.go_to_track(chat, id, source, cx);
        }
    }

    fn go_to_track(
        &mut self,
        chat: ChatId,
        id: MessageId,
        source: TrackSource,
        cx: &mut Context<Self>,
    ) {
        self.start_track(chat, id, source, cx);
        let waits = self.playback.intent.as_ref().is_some_and(|intent| {
            intent.target.player_chat() == Some(chat) && intent.target.message() == id
        });
        if waits && self.active_playback_key() != Some(ChatMessage::new(chat, id)) {
            let intent = self.playback.intent.take();
            self.leave_track_for(source.kind);
            self.playback.intent = intent;
            self.show_track(source.kind, chat, id, source.duration, cx);
        }
    }

    /// The active track ends for one of `kind`: a song waits for the voice
    /// notes to end, any other song replaces it.
    pub(in crate::ui) fn leave_track_for(&mut self, kind: PlaybackKind) {
        match (kind, self.active_playback_key()) {
            (PlaybackKind::Audio, _) => self.playback.player.held_song = None,
            (PlaybackKind::Voice, Some(key))
                if self.active_playback_kind() == PlaybackKind::Audio =>
            {
                self.playback.player.held_song = Some(HeldSong {
                    key,
                    source: self.track_source(key.chat, key.message),
                    length: self.playback.track_duration().unwrap_or(0.0),
                    plays: self.is_playing(),
                });
            }
            (PlaybackKind::Voice, _) => {}
        }
        self.stop_voice_playback();
        self.stop_audio_playback();
    }

    /// The voice notes ended: the song they interrupted is back, playing
    /// again if it played.
    pub(super) fn return_held_song(&mut self, cx: &mut Context<Self>) {
        self.stop_voice_playback();
        let Some(song) = self.playback.player.held_song.take() else {
            return;
        };
        let (chat, id) = (song.key.chat, song.key.message);
        match song.source {
            _ if !song.plays => self.show_track(PlaybackKind::Audio, chat, id, song.length, cx),
            Some(source) => self.go_to_track(chat, id, source, cx),
            None => self.play_message(chat, id, cx),
        }
    }

    /// Previous / next from the bar or the media keys. With no song before
    /// it the song starts over; after a chat's last one comes the first, and
    /// a SoundCloud queue goes on with what sounds alike.
    pub(in crate::ui) fn player_step(&mut self, step: Step, cx: &mut Context<Self>) {
        let current = self.active_playback_key();
        let to = self
            .playlist_neighbor(step, false)
            .filter(|to| Some(*to) != current);
        match (to, step) {
            (Some(to), _) => {
                self.playback.positions.remove(&to);
                self.play_message(to.chat, to.message, cx);
            }
            (None, Step::Next) if self.playing_cloud_track() => {
                self.ask_cloud_more(Then::Play, cx);
            }
            (None, Step::Previous) if self.active_playback_kind() == PlaybackKind::Audio => {
                self.seek_active_to(0.0, cx);
                if !self.is_playing() && !self.waits_for_sound() {
                    self.resume_active_playback(cx);
                }
            }
            (None, _) => {}
        }
    }

    /// The sound ran out: the playlist goes on, or the song rests at its
    /// start in the player, which only the user closes.
    pub(in crate::ui) fn finish_track(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.active_playback_key() else {
            return;
        };
        let kind = self.active_playback_kind();
        let mut shuffle = self.playback.player.shuffle.clone();
        let next = self.neighbor(kind, key, Step::Next, true, &mut shuffle);
        if self.next_may_arrive(key, next) {
            // The sound stays ended, so the next tick comes here again.
            return;
        }
        self.playback.player.shuffle = shuffle;
        let from = self.run_start(key);
        self.playback.player.run = next.map(|at| Run { from, at });
        self.players.audio.stop();
        self.playback.positions.insert(key, 0.0);
        self.set_note(StatusNote::silent(tr(keys::Q_AV_PLAYBACK_FINISHED)));
        match next {
            Some(next) => {
                self.playback.positions.remove(&next);
                self.play_message(next.chat, next.message, cx);
            }
            None if kind == PlaybackKind::Voice => self.return_held_song(cx),
            None if self.playing_cloud_track() && self.chat_prefs.autoplay_next => {
                self.ask_cloud_more(Then::Play, cx);
            }
            None => {}
        }
    }

    pub(in crate::ui) fn restart_shuffle(&mut self) {
        self.playback.player.shuffle.clear();
        self.playback.player.shuffle_seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| u64::from(d.subsec_nanos()));
    }

    /// The order button.
    pub(in crate::ui) fn cycle_play_order(&mut self, cx: &mut Context<Self>) {
        self.playback.player.order = self.playback.player.order.cycled();
        self.restart_shuffle();
        cx.notify();
    }
}

/// An index below `n` that looks random and is the same for the same seed.
fn scattered(seed: u64, n: usize) -> usize {
    use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
    let hash = BuildHasherDefault::<DefaultHasher>::default().hash_one((seed, n));
    (hash % n.max(1) as u64) as usize
}
