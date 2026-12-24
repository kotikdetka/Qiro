//! The queue and the sound. A SoundCloud track plays through the same
//! player as a chat's song: it stands as a message of no chat, with an id no
//! message and no saved track has.
use super::*;
use crate::ui::playback::PlaybackKind;
use crate::ui::player_bar::TrackMeta;
use qiro::ids::{ChatId, MessageId};
use qiro::soundcloud::library::Recent;
use std::path::PathBuf;

/// Below every saved track's id (a negated file id, 32 bits).
const CLOUD_BASE: i64 = -(1 << 40);
pub(super) const CLOUD_CHAT: ChatId = ChatId(0);

/// Whether `id` stands for a SoundCloud track.
pub(in crate::ui) fn is_cloud_message(id: MessageId) -> bool {
    id.0 < CLOUD_BASE
}

/// The player's id for a track; `None` for one with no number of its own.
pub(super) fn cloud_message(track: &str) -> Option<MessageId> {
    let number: i64 = track.parse().ok()?;
    (number > 0)
        .then(|| CLOUD_BASE.checked_sub(number))
        .flatten()
        .map(MessageId)
}

/// The track that was asked to play and has no sound yet.
#[derive(Default)]
pub(super) enum Load {
    #[default]
    Idle,
    Fetching {
        track: Box<Track>,
        _task: Task<()>,
    },
}

#[derive(Default)]
pub(super) struct Queue {
    /// What plays in turn, each track once.
    pub(super) tracks: Vec<Track>,
    pub(super) load: Load,
    /// The next track's file, asked ahead so that the music does not pause.
    ahead: Option<Task<()>>,
    /// The latest one-off request of a menu or a link.
    pub(super) errand: Option<Task<()>>,
}

impl Queue {
    pub(super) fn set(&mut self, tracks: impl IntoIterator<Item = Track>) {
        self.tracks.clear();
        for track in tracks {
            if cloud_message(&track.id).is_some() && !self.has(&track.id) {
                self.tracks.push(track);
            }
        }
    }

    fn has(&self, id: &str) -> bool {
        self.tracks.iter().any(|track| track.id == id)
    }

    pub(super) fn by_message(&self, id: MessageId) -> Option<&Track> {
        self.tracks
            .iter()
            .find(|track| cloud_message(&track.id) == Some(id))
    }

    /// The playing track's ids in order, as the playlist rules take them.
    pub(super) fn ids(&self) -> Vec<i64> {
        self.tracks
            .iter()
            .filter_map(|track| cloud_message(&track.id))
            .map(|id| id.0)
            .collect()
    }

    /// Put `track` right after `after`, or at the end.
    pub(super) fn insert(&mut self, track: Track, after: Option<&str>) {
        if after == Some(track.id.as_str()) {
            return;
        }
        self.tracks.retain(|kept| kept.id != track.id);
        let at = after
            .and_then(|id| self.tracks.iter().position(|kept| kept.id == id))
            .map_or(self.tracks.len(), |ix| ix + 1);
        self.tracks.insert(at.min(self.tracks.len()), track);
    }

    /// Move a track one place up or down.
    pub(super) fn shift(&mut self, id: &str, down: bool) {
        let Some(at) = self.tracks.iter().position(|track| track.id == id) else {
            return;
        };
        let to = if down { at + 1 } else { at.wrapping_sub(1) };
        if to < self.tracks.len() {
            self.tracks.swap(at, to);
        }
    }

    pub(super) fn remove(&mut self, id: &str) {
        self.tracks.retain(|track| track.id != id);
    }
}

impl QiroApp {
    pub(in crate::ui) fn playing_cloud_track(&self) -> bool {
        self.active_playback_id().is_some_and(is_cloud_message)
    }

    /// The SoundCloud track that plays or is about to.
    pub(super) fn cloud_now(&self) -> Option<&Track> {
        if let Load::Fetching { track, .. } = &self.music.queue.load {
            return Some(track);
        }
        self.music.queue.by_message(self.active_playback_id()?)
    }

    pub(super) fn is_cloud_now(&self, id: &str) -> bool {
        self.cloud_now().is_some_and(|track| track.id == id)
    }

    pub(super) fn cloud_is_loading(&self) -> bool {
        matches!(self.music.queue.load, Load::Fetching { .. })
    }

    pub(in crate::ui) fn cloud_meta(&self, id: MessageId) -> Option<TrackMeta> {
        self.music.queue.by_message(id).map(|track| TrackMeta {
            title: track.title.clone(),
            subtitle: track.artist.clone(),
        })
    }

    /// The queue's ids for previous / next.
    pub(in crate::ui) fn cloud_queue_ids(&self) -> Vec<i64> {
        self.music.queue.ids()
    }

    pub(in crate::ui) fn cloud_cover(&mut self, cx: &mut Context<Self>) -> Option<PathBuf> {
        let art = self.cloud_now()?.artwork.clone();
        self.music_cover(&qiro::soundcloud::sized_artwork(&art, "t200x200"), cx)
    }

    /// Play `tracks` from `at`; the playing one pauses or goes on instead.
    pub(super) fn play_cloud_list(
        &mut self,
        tracks: Rc<[Track]>,
        at: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(track) = tracks.get(at).cloned() else {
            return;
        };
        if self.is_cloud_now(&track.id) {
            self.toggle_active_playback(cx);
            return;
        }
        self.music.queue.set(tracks.iter().cloned());
        self.playback.player.shuffle.clear();
        self.play_cloud(track, cx);
    }

    /// A song of the queue by its player id.
    pub(in crate::ui) fn play_cloud_message(&mut self, id: MessageId, cx: &mut Context<Self>) {
        if self.active_playback_id() == Some(id) {
            self.toggle_active_playback(cx);
        } else if let Some(track) = self.music.queue.by_message(id).cloned() {
            self.play_cloud(track, cx);
        }
    }

    pub(super) fn play_cloud(&mut self, track: Track, cx: &mut Context<Self>) {
        let Some(id) = cloud_message(&track.id) else {
            self.set_note(StatusNote::error(tr(keys::Q_MUSIC_ERR_STREAM)));
            return;
        };
        self.stop_voice_playback();
        self.stop_audio_playback();
        let wanted = track.clone();
        if self.demo_session.is_some() {
            self.cloud_sound_came(id, wanted, PathBuf::from("demo.m4a"), cx);
            return;
        }
        let asked = track.clone();
        let task = self.ask_cloud(
            cx,
            move |client| client.audio(&asked),
            move |this, answer, cx| match answer {
                Ok(path) => this.cloud_sound_came(id, wanted, path, cx),
                Err(error) => {
                    this.music.queue.load = Load::Idle;
                    this.set_note(StatusNote::error(error_text(&error)));
                }
            },
        );
        self.music.queue.load = Load::Fetching {
            track: Box::new(track),
            _task: task,
        };
        cx.notify();
    }

    fn cloud_sound_came(
        &mut self,
        id: MessageId,
        track: Track,
        path: PathBuf,
        cx: &mut Context<Self>,
    ) {
        self.music.queue.load = Load::Idle;
        let started = self.begin_track_playback(
            PlaybackKind::Audio,
            CLOUD_CHAT,
            id,
            track.duration_secs(),
            0.,
            &path,
            cx,
        );
        if !started {
            self.set_note(StatusNote::error(tr(keys::Q_MUSIC_CANNOT_PLAY)));
            return;
        }
        self.music.library.note_recent(Recent::Track(track));
        self.save_music_library(cx);
        self.fetch_ahead(id, cx);
    }

    fn fetch_ahead(&mut self, playing: MessageId, cx: &mut Context<Self>) {
        let ids = self.music.queue.ids();
        let next = ids
            .iter()
            .position(|id| *id == playing.0)
            .and_then(|at| ids.get(at + 1))
            .and_then(|id| self.music.queue.by_message(MessageId(*id)))
            .cloned();
        self.music.queue.ahead = next.map(|track| {
            self.ask_cloud(
                cx,
                move |client| client.audio(&track),
                // Playing it asks again and says what is wrong.
                |_, _, _| {},
            )
        });
    }

    /// «Радио»: the track, then what sounds like it.
    pub(super) fn play_radio(&mut self, track: Track, cx: &mut Context<Self>) {
        self.music.queue.set([track.clone()]);
        if !self.is_cloud_now(&track.id) {
            self.play_cloud(track.clone(), cx);
        }
        let task = self.ask_cloud(
            cx,
            move |client| client.related(&track.id, 40),
            |this, answer, _| match answer {
                Ok(related) => {
                    let first = this.music.queue.tracks.clone();
                    this.music.queue.set(first.into_iter().chain(related));
                }
                Err(error) => this.set_note(StatusNote::error(error_text(&error))),
            },
        );
        self.music.queue.errand = Some(task);
    }

    pub(super) fn queue_track(&mut self, track: Track, next: bool, cx: &mut Context<Self>) {
        let now = self.cloud_now().map(|track| track.id.clone());
        if next {
            self.music.queue.insert(track, now.as_deref());
        } else {
            self.music.queue.insert(track, None);
        }
        self.set_note(StatusNote::info(tr(keys::Q_MUSIC_QUEUED)));
        cx.notify();
    }

    /// Like or unlike here and, when signed in, in the account.
    pub(super) fn toggle_music_like(&mut self, track: &Track, cx: &mut Context<Self>) {
        let liked = !self.music.library.is_liked(&track.id);
        self.music.library.set_liked(track, liked);
        self.save_music_library(cx);
        if !self.music.account.is_signed_in() {
            return;
        }
        let id = track.id.clone();
        self.spawn_like(id, liked, cx);
    }

    pub(super) fn spawn_like(&mut self, id: String, liked: bool, cx: &mut Context<Self>) {
        // Each like is its own request: a second one must not drop the first.
        self.ask_cloud(
            cx,
            move |client| client.set_liked(&id, liked),
            |this, answer, _| {
                if answer.is_err() {
                    this.set_note(StatusNote::error(tr(keys::Q_MUSIC_LIKE_FAILED)));
                }
            },
        )
        .detach();
    }

    pub(super) fn copy_track_link(&mut self, track: &Track, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(track.permalink.clone()));
        self.set_note(StatusNote::info(tr(keys::Q_MUSIC_LINK_COPIED)));
    }

    pub(super) fn download_track(&mut self, track: Track, cx: &mut Context<Self>) {
        self.set_note(StatusNote::info(tr(keys::Q_MUSIC_DOWNLOADING)));
        self.ask_cloud(
            cx,
            move |client| {
                let failed = |reason: String| Error::Failed(reason);
                let path = client.audio(&track)?;
                let dir = qiro::media_viewer::downloads_dir()
                    .ok_or_else(|| failed("no downloads folder".into()))?;
                qiro::media_viewer::save_file_in_dir_as(&path, &dir, &file_title(&track, &path))
                    .map_err(|error| failed(error.to_string()))
            },
            |this, answer, _| {
                this.set_note(match answer {
                    Ok(_) => StatusNote::info(tr(keys::Q_MUSIC_SAVED_TO)),
                    Err(error) => StatusNote::error(error_text(&error)),
                });
            },
        )
        .detach();
    }

    /// Hand the file to the usual «кому отправить».
    pub(super) fn forward_track(
        &mut self,
        track: Track,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_note(StatusNote::info(tr(keys::Q_MUSIC_DOWNLOADING)));
        let client = self.music_client();
        let task = self.spawn_screen_in(window, cx, async move |this, cx| {
            let Some(client) = client else {
                return;
            };
            let answer = cx
                .background_spawn(async move {
                    let path = client.audio(&track)?;
                    // The recipient sees the song's name, not our number.
                    let dir = client.dir().join("send");
                    let named = dir.join(file_title(&track, &path));
                    std::fs::create_dir_all(&dir)
                        .and_then(|()| std::fs::copy(&path, &named))
                        .map_err(|error| Error::Failed(error.to_string()))?;
                    Ok::<_, Error>(named)
                })
                .await;
            this.update_in(cx, |this, window, cx| match answer {
                Ok(path) => {
                    this.close_music(window, cx);
                    this.begin_start_files(vec![path], cx);
                }
                Err(error) => {
                    this.set_note(StatusNote::error(error_text(&error)));
                    cx.notify();
                }
            })
            .ok();
        });
        self.music.queue.errand = Some(task);
    }
}

/// «Artist - Title.m4a», with nothing a file name may not hold.
pub(super) fn file_title(track: &Track, path: &std::path::Path) -> String {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("m4a");
    let name: String = format!("{} - {}", track.artist, track.title)
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(120)
        .collect();
    format!("{}.{ext}", name.trim_matches([' ', '.', '-']))
}
