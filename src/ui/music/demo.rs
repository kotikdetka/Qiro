//! Screenshot demos of the player: a catalog of made-up tracks, nothing
//! asked of the net.
use super::*;
use qiro::soundcloud::library::{Liked, Origin, Playlist, Recent};
use qiro::soundcloud::{AccountInfo, Comment, ReleaseKind, sized_artwork};
use std::path::PathBuf;

const NAMES: [(&str, &str); 8] = [
    ("Северный ветер", "Аврора"),
    ("Night Drive", "Violet Coast"),
    ("Тихий город", "Сергей Лунин"),
    ("Paper Planes at Dawn", "Mono Hall"),
    ("Море внутри", "Аврора, Mono Hall"),
    ("Golden Static", "The Lanterns"),
    ("Последний трамвай до самой дальней станции", "Кварц"),
    ("Slow Orbit", "Violet Coast"),
];
const PICTURES: [&str; 5] = [
    "demo-video-avatar-still.jpg",
    "demo-gif-still-wide.jpg",
    "demo-gif-still-photo.jpg",
    "demo-map-tile.png",
    "demo-thumb.png",
];

fn art(at: usize) -> String {
    format!("https://demo.invalid/art-{}-large.jpg", at % PICTURES.len())
}

fn said(at: usize, text: &str) -> Comment {
    Comment {
        id: at.to_string(),
        text: text.into(),
        author: NAMES
            .get(at)
            .map(|(_, who)| *who)
            .unwrap_or_default()
            .into(),
        avatar: if at.is_multiple_of(2) {
            art(at)
        } else {
            String::new()
        },
        at_ms: 0,
    }
}

fn track(at: usize) -> Track {
    let (title, artist) = NAMES.get(at % NAMES.len()).copied().unwrap_or_default();
    Track {
        id: (at + 1).to_string(),
        title: title.into(),
        artist: artist.into(),
        uploader: "demo".into(),
        artist_id: "7".into(),
        artwork: art(at),
        permalink: "https://soundcloud.com/demo".into(),
        duration_ms: 151_000 + at as u64 * 17_000,
        genre: "Electronic".into(),
        plays: 1_250_000 / (at as u64 + 1),
        ..Track::default()
    }
}

fn album(at: usize, kind: ReleaseKind) -> Album {
    let (title, artist) = NAMES
        .get((at + 3) % NAMES.len())
        .copied()
        .unwrap_or_default();
    Album {
        id: format!("a{at}"),
        title: title.into(),
        artist: artist.into(),
        artist_id: "7".into(),
        artwork: art(at + 1),
        track_count: 12,
        kind,
        year: 2024,
    }
}

fn artist() -> Artist {
    Artist {
        id: "7".into(),
        name: "Violet Coast".into(),
        avatar: art(0),
        banner: String::new(),
    }
}

impl QiroApp {
    fn demo_music(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        let fixtures = crate::ui::demo::demo_media_allowlist();
        for (at, name) in PICTURES.iter().enumerate() {
            let url = art(at);
            let path: PathBuf = fixtures.join(name);
            for size in ["t200x200", "t500x500"] {
                self.music
                    .covers
                    .put(&sized_artwork(&url, size), path.clone());
            }
            self.music.covers.put(&url, path);
        }
        let tracks: Vec<Track> = (0..NAMES.len()).map(track).collect();
        let mixes = |kind| (0..7).map(|at| album(at, kind)).collect::<Vec<_>>();
        self.music.library = Library {
            liked: tracks
                .iter()
                .step_by(2)
                .map(|track| Liked {
                    track: track.clone(),
                    origin: Origin::Here,
                })
                .collect(),
            playlists: vec![
                Playlist {
                    id: "p1".into(),
                    name: "В дорогу".into(),
                    tracks: tracks.clone(),
                    origin: Origin::Here,
                },
                Playlist {
                    id: "p2".into(),
                    name: "Focus".into(),
                    tracks: tracks.iter().skip(4).cloned().collect(),
                    origin: Origin::Account,
                },
            ],
            recent: tracks
                .iter()
                .take(5)
                .cloned()
                .map(Recent::Track)
                .chain([Recent::Album(album(2, ReleaseKind::Album))])
                .collect(),
        };
        self.music.home = Fetch::Ready(Home {
            trending: tracks.clone().into(),
            mixes: mixes(ReleaseKind::Playlist),
            for_you: tracks.iter().rev().cloned().collect(),
        });
        self.music.account = login::Account::known(Some(AccountInfo {
            id: "1".into(),
            username: "demo".into(),
            avatar: art(0),
        }));
        self.music.queue.set(tracks);
        self.open_music(tab, window, cx);
    }

    fn demo_music_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.demo_music(Tab::Search, window, cx);
        self.music
            .search_input
            .update(cx, |input, cx| input.set_value("violet", window, cx));
        let mut found = vec![Found::Artist(artist())];
        found.extend((0..5).map(|at| Found::Track(track(at))));
        found.push(Found::Album(album(1, ReleaseKind::Ep)));
        self.music.search.found = Fetch::Ready(SearchPage { found, next: None });
        self.music.search.note_kinds("violet".into());
        self.rebuild_music(cx);
    }

    /// The search's answer: the two songs of chat 11 and one of chat 12,
    /// whose history is not loaded and whose message id is the same.
    pub(in crate::ui) fn demo_found_songs(&mut self) {
        use qiro::ids::{ChatId, MessageId};
        use qiro::state::SearchMessageHit;
        use qiro::telegram::envelope::MessageContent;
        let Some(session) = self.demo_session.as_mut() else {
            return;
        };
        let mut hits: Vec<SearchMessageHit> = [MessageId(801), MessageId(802)]
            .into_iter()
            .filter_map(|id| session.histories.get(&11)?.messages.get(&id.0))
            .map(SearchMessageHit::from_history)
            .collect();
        if let Some(mut other) = hits.first().cloned() {
            other.chat_id = ChatId(12);
            if let MessageContent::Audio(audio) = &mut other.content {
                audio.title = "Morning Train".into();
                audio.performer = "Grace Hopper".into();
            }
            hits.insert(1, other);
        }
        session.search.search.open_field();
        session.search.search.messages = hits;
    }

    /// «Из чатов» kept to one chat, with the box over it when `picking`.
    fn demo_music_source(&mut self, picking: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.demo_ready_audio(window, cx);
        self.demo_music(Tab::Search, window, cx);
        self.set_music_source(Source::Chats, window, cx);
        let first = self
            .session()
            .and_then(|s| Some(s.ordered_chats().first()?.id));
        self.pick_music_source(first, cx);
        self.demo_found_songs();
        self.rebuild_music(cx);
        if picking {
            self.open_music_source(cx);
            let pin = self
                .session()
                .and_then(|s| Some(s.ordered_chats().get(2)?.id.0));
            if let (Some(open), Some(pin)) = (self.message_ui.music_source.as_mut(), pin) {
                open.pin_for_demo(pin);
            }
        }
    }

    /// An inner page with its answer in place.
    fn demo_music_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.demo_music(Tab::Home, window, cx);
        self.go_music(page, cx);
        self.music.place.detail = Fetch::Ready(Detail {
            tracks: (0..NAMES.len()).map(track).collect(),
            albums: (0..6)
                .map(|at| {
                    let kinds = [ReleaseKind::Album, ReleaseKind::Single, ReleaseKind::Ep];
                    album(at, kinds.get(at % 3).copied().unwrap_or_default())
                })
                .collect(),
            artist: Some(artist()),
            similar: (0..NAMES.len()).rev().map(track).collect(),
        });
        self.rebuild_music(cx);
    }

    /// The first track "on its way", as after a click on it.
    fn demo_music_now(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        self.demo_music(Tab::Now, window, cx);
        self.music.queue.load = play::Load::Fetching {
            track: Box::new(track(1)),
            _task: Task::ready(()),
        };
        self.music.side = side;
        self.music.comments = comments::Comments::ready(
            &track(1).id,
            vec![
                said(0, "Вот это вступление!"),
                said(1, "Listening on the night bus, perfect"),
                said(2, "Кто здесь в 2026?"),
            ],
        );
        self.rebuild_music(cx);
    }

    /// A song of a chat playing with its text (`timed`, or still without
    /// times): beside the chat, or `big` on the player's own page.
    fn demo_karaoke(
        &mut self,
        big: bool,
        timed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.demo_ready_audio(window, cx);
        self.demo_lyrics(timed.then_some(88_600));
        if big {
            self.open_music(Tab::Now, window, cx);
            if let Some(song) = self.music_playing(cx) {
                self.music.matches.songs.push((
                    (song.title.trim().into(), song.artist.trim().into()),
                    Fetch::Ready(Some(track(1))),
                ));
            }
            let said = |at: usize, at_ms: u64, text: &str| Comment {
                at_ms,
                ..said(at, text)
            };
            self.music.comments = comments::Comments::ready(
                &track(1).id,
                vec![
                    said(0, 82_000, "Вот это вступление!"),
                    said(1, 83_000, "Listening on the night bus, perfect"),
                    said(2, 84_000, "Кто здесь в 2026?"),
                    said(
                        3,
                        85_000,
                        "Этот припев не выходит из головы уже вторую неделю, слушаю по дороге на работу и обратно",
                    ),
                ],
            );
        }
    }
}

crate::ui::screenshot_demo::register_demos![
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-extras-music")
        .setup(|app, window, cx| app.demo_music(Tab::Home, window, cx)),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-music-search")
        .setup(QiroApp::demo_music_search),
    crate::ui::screenshot_demo::DemoSpec::chats(
        "ready-music-source",
        "screenshot demo — music source"
    )
    .setup(|app, window, cx| app.demo_music_source(true, window, cx)),
    crate::ui::screenshot_demo::DemoSpec::chats(
        "ready-music-chats",
        "screenshot demo — music source"
    )
    .setup(|app, window, cx| app.demo_music_source(false, window, cx)),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-music-library")
        .setup(|app, window, cx| app.demo_music(Tab::Library, window, cx)),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-music-playlists")
        .setup(|app, window, cx| app.demo_music(Tab::Playlists, window, cx)),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-music-album").setup(
        |app, window, cx| app.demo_music_page(
            Page::Album(album(1, ReleaseKind::Album)),
            window,
            cx
        )
    ),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-music-artist")
        .setup(|app, window, cx| app.demo_music_page(Page::Artist(artist()), window, cx)),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-music-now")
        .setup(|app, window, cx| app.demo_music_now(Side::Closed, window, cx)),
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-music-queue")
        .setup(|app, window, cx| app.demo_music_now(Side::Queue, window, cx)),
    crate::ui::screenshot_demo::DemoSpec::chats("ready-lyrics", "screenshot demo — lyrics")
        .setup(|app, window, cx| app.demo_karaoke(false, true, window, cx)),
    crate::ui::screenshot_demo::DemoSpec::chats("ready-music-lyrics", "screenshot demo — lyrics")
        .setup(|app, window, cx| app.demo_karaoke(true, true, window, cx)),
    crate::ui::screenshot_demo::DemoSpec::chats(
        "ready-lyrics-plain",
        "screenshot demo — lyrics without times"
    )
    .setup(|app, window, cx| app.demo_karaoke(false, false, window, cx)),
    crate::ui::screenshot_demo::DemoSpec::chats(
        "ready-music-lyrics-plain",
        "screenshot demo — lyrics without times"
    )
    .setup(|app, window, cx| app.demo_karaoke(true, false, window, cx)),
    crate::ui::screenshot_demo::DemoSpec::chats(
        "ready-music-lyrics-heard",
        "screenshot demo — lyrics being recognized"
    )
    .setup(|app, window, cx| {
        app.demo_ready_audio(window, cx);
        app.demo_hearing();
        app.open_music(Tab::Now, window, cx);
    }),
];
