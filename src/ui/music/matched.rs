//! The SoundCloud track behind a song of a chat (mokaGram's
//! `resolvePlayingTrack`): with it the song has comments, artist pages, a
//! heart and, when it brought none of its own, a cover.
use super::*;

/// Songs whose answer is remembered.
const KNOWN: usize = 256;

type Song = (String, String);

#[derive(Default)]
pub(super) struct Matches {
    /// The latest asked last.
    pub(super) songs: Vec<(Song, Fetch<Option<Track>>)>,
}

/// The one track of that very name; of several, the one by that artist.
fn pick(found: Vec<Found>, title: &str, artist: &str) -> Option<Track> {
    let mut same: Vec<Track> = found
        .into_iter()
        .filter_map(|found| match found {
            Found::Track(track) => Some(track),
            _ => None,
        })
        .filter(|track| track.title.trim() == title && track.id.parse::<u64>().is_ok())
        .collect();
    if same.len() > 1 {
        same.retain(|track| track.artist.trim() == artist);
    }
    match same.len() {
        1 => same.pop(),
        _ => None,
    }
}

impl QiroApp {
    /// The track of that name on SoundCloud, asked for once.
    pub(super) fn matched_track(
        &mut self,
        title: &str,
        artist: &str,
        cx: &mut Context<Self>,
    ) -> Option<Track> {
        let song: Song = (title.trim().into(), artist.trim().into());
        if song.0.is_empty() {
            return None;
        }
        let demo = self.demo_session.is_some();
        let songs = &mut self.music.matches.songs;
        if let Some((_, answer)) = songs.iter().find(|(known, _)| *known == song) {
            return answer.ready().cloned().flatten();
        }
        if demo {
            return None;
        }
        // A song that got no answer is asked for again when it plays again.
        songs.retain(|(_, answer)| !matches!(answer, Fetch::Failed(_)));
        if songs.len() >= KNOWN {
            songs.remove(0);
        }
        let (title, asked) = (song.0.clone(), song.clone());
        let task = self.ask_cloud(
            cx,
            move |client| client.search(&title, Category::Tracks, 0),
            move |this, answer, _| {
                let songs = &mut this.music.matches.songs;
                if let Some((_, slot)) = songs.iter_mut().find(|(known, _)| *known == asked) {
                    *slot = match answer {
                        Ok(page) => Fetch::Ready(pick(page.found, &asked.0, &asked.1)),
                        Err(error) => Fetch::Failed(error_text(&error)),
                    };
                }
            },
        );
        self.music
            .matches
            .songs
            .push((song, Fetch::Loading { _task: task }));
        None
    }

    /// The heart of what plays, for the players outside the music window;
    /// `None` while SoundCloud does not know the song.
    pub(in crate::ui) fn playing_heart(
        &mut self,
        id: &'static str,
        side: f32,
        glyph: f32,
        idle: Hsla,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let track = self.music_playing(cx)?.track?;
        let liked = self.music.library.is_liked(&track.id);
        Some(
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
                .hover(move |s| s.bg(idle.opacity(0.12)))
                .active(move |s| s.bg(idle.opacity(0.15)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.toggle_music_like(&track, cx);
                    cx.notify();
                }))
                .child(rows::heart(liked, glyph, idle))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn a_song_is_matched_only_when_there_is_no_doubt() {
        let track = |id: &str, title: &str, artist: &str| {
            Found::Track(Track {
                id: id.into(),
                title: title.into(),
                artist: artist.into(),
                ..Track::default()
            })
        };
        let id = |found, title, artist| pick(found, title, artist).map(|track| track.id);
        let one = || vec![track("1", " Song ", "A"), track("2", "Song (remix)", "A")];
        assert_eq!(id(one(), "Song", "whoever").as_deref(), Some("1"));
        let two = || vec![track("1", "Song", "A"), track("2", "Song", "B")];
        assert_eq!(id(two(), "Song", "B").as_deref(), Some("2"));
        assert_eq!(id(two(), "Song", "C"), None);
        assert_eq!(id(vec![track("x", "Song", "A")], "Song", "A"), None);
    }
}
