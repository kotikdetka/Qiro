//! The full-screen music player (Telegram Desktop fork's
//! `FullscreenPlayer`): «Сейчас играет», «Главная», «Поиск», «Библиотека»
//! and «Плейлисты» over the whole window, with SoundCloud's catalog behind
//! them (`qiro::soundcloud`).
//!
//! `mod.rs` holds the state and the ways in and out; `play` the queue and
//! the sound, `covers` the pictures, `palette` and `aura` the colours taken
//! from them and the live background, `rows`/`cards` what the pages are made
//! of, `pages` which rows a page has, `shell` the frame around them, `now`
//! the playing track with its queue, `account` the SoundCloud sign-in.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::status_note::StatusNote;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::slider::SliderState;
use gpui_kit::*;
use qiro::lang::{keys, tr, tr_with};
use qiro::soundcloud::library::Library;
use qiro::soundcloud::{Album, Artist, Category, Client, Error, Found, SearchPage, Track};
use std::rc::Rc;
use std::sync::Arc;

mod account;
mod aura;
mod cards;
mod comments;
mod covers;
#[cfg(feature = "demo-capture")]
mod demo;
mod login;
mod matched;
mod now;
mod pages;
mod palette;
mod play;
mod rows;
mod shell;
mod source;
#[cfg(test)]
mod tests;
mod track_menu;

pub(crate) use comments::CommentCard;
pub(crate) use now::Playing;
pub(in crate::ui) use play::{Then, is_cloud_message};
pub(in crate::ui) use rows::cover_mark;
pub(in crate::ui) use source::MusicSourceBox;

/// How long the search waits for more typing (`runSearch`).
const SEARCH_DELAY: std::time::Duration = std::time::Duration::from_millis(400);

/// Something asked of SoundCloud. Replacing it drops the request.
#[derive(Default)]
pub(super) enum Fetch<T> {
    #[default]
    Idle,
    Loading {
        _task: Task<()>,
    },
    Ready(T),
    Failed(SharedString),
}

impl<T> Fetch<T> {
    fn ready(&self) -> Option<&T> {
        match self {
            Self::Ready(value) => Some(value),
            _ => None,
        }
    }
}

/// The five tabs of the player's bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Tab {
    Now,
    Home,
    Search,
    Library,
    Playlists,
}

impl Tab {
    const ALL: [Self; 5] = [
        Self::Now,
        Self::Home,
        Self::Search,
        Self::Library,
        Self::Playlists,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Now => tr(keys::Q_MUSIC_NOW),
            Self::Home => tr(keys::Q_MUSIC_HOME),
            Self::Search => tr(keys::DLG_FILTER),
            Self::Library => tr(keys::Q_MUSIC_LIBRARY),
            Self::Playlists => tr(keys::Q_MUSIC_PLAYLISTS),
        }
    }
}

/// A shelf of the home page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Shelf {
    Weekly,
    Trending,
    Daily,
    ForYou,
    Favorites,
}

/// What the page shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Page {
    Tab(Tab),
    Shelf(Shelf),
    Album(Album),
    Artist(Artist),
    /// A playlist of the library, by its id.
    Playlist(String),
    Track(Track),
}

/// What an inner page asked SoundCloud for.
#[derive(Default)]
pub(super) struct Detail {
    pub(super) tracks: Rc<[Track]>,
    pub(super) albums: Vec<Album>,
    pub(super) artist: Option<Artist>,
    /// What sounds alike.
    pub(super) similar: Rc<[Track]>,
}

/// An inner page's answer as it comes from the client's thread.
struct Loaded {
    tracks: Vec<Track>,
    albums: Vec<Album>,
    artist: Option<Artist>,
    similar: Vec<Track>,
}

/// What an inner page shows. The page stands on its tracks; the rest is
/// extra, and it stands without them.
fn load_page(client: &Client, page: &Page) -> qiro::soundcloud::Result<Loaded> {
    let (tracks, artist_id, own) = match page {
        Page::Album(album) => (
            client.album_tracks(&album.id)?,
            album.artist_id.as_str(),
            album.id.as_str(),
        ),
        Page::Artist(artist) => (client.artist_tracks(&artist.id)?, artist.id.as_str(), ""),
        Page::Track(track) => (vec![track.clone()], track.artist_id.as_str(), ""),
        Page::Tab(_) | Page::Shelf(_) | Page::Playlist(_) => (Vec::new(), "", ""),
    };
    let (mut albums, mut artist) = (Vec::new(), None);
    if !artist_id.is_empty() {
        albums = client.artist_albums(artist_id).unwrap_or_default();
        albums.retain(|album| album.id != own);
        artist = client.artist(artist_id).ok().flatten();
    }
    let similar = tracks
        .first()
        .and_then(|first| client.related(&first.id, 30).ok())
        .unwrap_or_default();
    Ok(Loaded {
        tracks,
        albums,
        artist,
        similar,
    })
}

/// One page of the player's own history, with what it loaded.
pub(super) struct Place {
    /// Tells this visit's answers from another's.
    token: u64,
    pub(super) page: Page,
    pub(super) detail: Fetch<Detail>,
    /// Which releases an artist's page lists.
    pub(super) releases: pages::Releases,
    scroll: ListOffset,
}

impl Place {
    fn new(token: u64, page: Page) -> Self {
        Self {
            token,
            page,
            detail: Fetch::Idle,
            releases: pages::Releases::default(),
            scroll: ListOffset::default(),
        }
    }
}

/// The home page's SoundCloud part.
#[derive(Default)]
pub(super) struct Home {
    pub(super) trending: Rc<[Track]>,
    pub(super) mixes: Vec<Album>,
    pub(super) for_you: Rc<[Track]>,
}

/// Where the search looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Source {
    #[default]
    Cloud,
    Chats,
}

/// The catalog search: one query of one category.
#[derive(Default)]
pub(super) struct Search {
    pub(super) source: Source,
    pub(super) category: Category,
    pub(super) found: Fetch<SearchPage>,
    /// The page after the ones in `found`.
    more: Fetch<()>,
    /// The kinds the search for `kinds_of` found among everything.
    pub(super) kinds: Vec<Category>,
    kinds_of: String,
}

impl Search {
    /// What a search among everything for `query` found, by kind.
    fn note_kinds(&mut self, query: String) {
        let (Category::All, Fetch::Ready(page)) = (self.category, &self.found) else {
            return;
        };
        self.kinds.clear();
        for found in &page.found {
            let kind = match found {
                Found::Track(_) => Category::Tracks,
                Found::Album(album) if album.kind == qiro::soundcloud::ReleaseKind::Playlist => {
                    Category::Playlists
                }
                Found::Album(_) => Category::Albums,
                Found::Artist(_) => Category::Artists,
            };
            if !self.kinds.contains(&kind) {
                self.kinds.push(kind);
            }
        }
        self.kinds_of = query;
    }
}

/// Whether the player covers the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Stage {
    #[default]
    Closed,
    Open,
}

/// The queue beside the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Side {
    #[default]
    Closed,
    Queue,
    Recent,
}

pub(in crate::ui) struct MusicUi {
    pub(super) stage: Stage,
    pub(super) place: Place,
    back: Vec<Place>,
    tokens: u64,
    /// Made with the first opening: the library is read from disk then.
    client: Option<Arc<Client>>,
    pub(super) library: Library,
    pub(super) home: Fetch<Home>,
    pub(super) search: Search,
    pub(super) search_input: Entity<InputState>,
    pub(super) queue_input: Entity<InputState>,
    pub(super) name_input: Entity<InputState>,
    naming: rows::Naming,
    pub(super) side: Side,
    queue: play::Queue,
    covers: covers::Covers,
    tints: palette::Tints,
    comments: comments::Comments,
    matches: matched::Matches,
    /// How much the words stand beside the cover, 0 to 1.
    words: crate::ui::motion::Glide,
    shelves: cards::Shelves,
    account: login::Account,
    rows: Rc<[pages::Row]>,
    pub(super) list: ListState,
    volume: Option<Entity<SliderState>>,
}

impl super::on_screen::Farewell for MusicUi {}

impl MusicUi {
    /// What the next account's screen takes over: all of it, with the page
    /// closed and without «Из чатов», which searches the old account.
    pub(in crate::ui) fn carried(self: Box<Self>) -> Box<Self> {
        let mut music = self;
        music.stage = Stage::Closed;
        music.side = Side::Closed;
        if music.search.source == Source::Chats {
            music.search.source = Source::Cloud;
        }
        music
    }

    pub(in crate::ui) fn new(window: &mut Window, cx: &mut Context<QiroApp>) -> Self {
        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr(keys::Q_MUSIC_SEARCH_CLOUD)));
        cx.subscribe_in(&search_input, window, |this, _, event, window, cx| {
            let wait = match event {
                InputEvent::Change => SEARCH_DELAY,
                InputEvent::PressEnter { .. } => std::time::Duration::ZERO,
                _ => return,
            };
            this.music_search(wait, window, cx);
        })
        .detach();
        let queue_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr(keys::Q_MUSIC_QUEUE_SEARCH)));
        cx.subscribe_in(&queue_input, window, |_, _, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        let name_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr(keys::Q_MUSIC_PLAYLIST_NAME)));
        cx.subscribe_in(&name_input, window, |this, _, event, _, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.finish_playlist_name(cx);
            }
        })
        .detach();
        Self {
            stage: Stage::Closed,
            place: Place::new(0, Page::Tab(Tab::Home)),
            back: Vec::new(),
            tokens: 0,
            client: None,
            library: Library::default(),
            home: Fetch::Idle,
            search: Search::default(),
            search_input,
            queue_input,
            name_input,
            naming: rows::Naming::Idle,
            side: Side::Closed,
            queue: play::Queue::default(),
            covers: covers::Covers::default(),
            tints: palette::Tints::default(),
            comments: comments::Comments::default(),
            matches: matched::Matches::default(),
            words: crate::ui::motion::Glide::settled(
                0.,
                std::time::Instant::now(),
                crate::ui::motion::ease_out_circ,
            ),
            shelves: cards::Shelves::default(),
            account: login::Account::default(),
            rows: Rc::from([]),
            list: ListState::new(0, ListAlignment::Top, px(600.)),
            volume: None,
        }
    }

    pub(in crate::ui) fn is_open(&self) -> bool {
        self.stage == Stage::Open
    }

    pub(super) fn has_back(&self) -> bool {
        !self.back.is_empty()
    }

    fn place_mut(&mut self, token: u64) -> Option<&mut Place> {
        if self.place.token == token {
            return Some(&mut self.place);
        }
        self.back.iter_mut().find(|place| place.token == token)
    }
}

/// What went wrong, in the player's own words.
pub(super) fn error_text(error: &Error) -> SharedString {
    match error {
        Error::Unauthorized => tr(keys::Q_MUSIC_ERR_401).into(),
        Error::Forbidden => tr(keys::Q_MUSIC_ERR_403).into(),
        Error::TooMany => tr(keys::Q_MUSIC_ERR_429).into(),
        Error::Http(code) => tr_with(keys::Q_MUSIC_ERR_HTTP, &[("code", &code.to_string())]).into(),
        Error::Failed(reason) => {
            log::warn!("SoundCloud: {reason}");
            tr(keys::Q_MUSIC_ERR_NETWORK).into()
        }
        Error::NoStream => tr(keys::Q_MUSIC_ERR_STREAM).into(),
    }
}

impl QiroApp {
    /// The shared SoundCloud client; `None` in the offline demos and when
    /// Qiro's folder is not there.
    pub(super) fn music_client(&mut self) -> Option<Arc<Client>> {
        if self.demo_session.is_some() {
            return None;
        }
        if self.music.client.is_none() {
            let dir = qiro::settings::safe_app_root()?.join("soundcloud");
            let client = Client::new(dir.clone());
            self.music.library = Library::load(&dir);
            self.music.account = login::Account::known(client.account());
            covers::trim(dir);
            self.music.client = Some(Arc::new(client));
        }
        self.music.client.clone()
    }

    /// Ask SoundCloud off the UI thread and hear the answer. The task is
    /// the request: dropping it forgets the answer.
    pub(super) fn ask_cloud<T: Send + 'static>(
        &mut self,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Client) -> qiro::soundcloud::Result<T> + Send + 'static,
        done: impl FnOnce(&mut Self, qiro::soundcloud::Result<T>, &mut Context<Self>) + 'static,
    ) -> Task<()> {
        let client = self.music_client();
        // screen-scope: the music outlives a switch of accounts.
        Self::spawn_app(cx, async move |this, cx| {
            let Some(client) = client else {
                return;
            };
            let answer = cx.background_spawn(async move { work(&client) }).await;
            this.update(cx, |this, cx| {
                done(this, answer, cx);
                cx.notify();
            })
            .ok();
        })
    }

    pub(super) fn save_music_library(&mut self, cx: &mut Context<Self>) {
        let Some(client) = self.music_client() else {
            return;
        };
        let library = self.music.library.clone();
        // The write is short; done here, two saves cannot land out of order.
        if let Err(error) = library.save(client.dir()) {
            log::warn!("music library was not saved: {error}");
        }
        self.rebuild_music(cx);
    }

    /// Open the player on a tab.
    pub(in crate::ui) fn open_music(
        &mut self,
        tab: Tab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.refused_while_locked() {
            return;
        }
        self.music_client();
        self.music.stage = Stage::Open;
        self.show_music_tab(tab, window, cx);
    }

    pub(in crate::ui) fn open_music_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_settings();
        self.open_music(Tab::Home, window, cx);
    }

    pub(in crate::ui) fn open_music_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_music(Tab::Now, window, cx);
    }

    /// Esc: out of a name being typed, then the inner page, then the player.
    pub(in crate::ui) fn step_out_of_music(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.music.naming, rows::Naming::Idle) {
            self.music.naming = rows::Naming::Idle;
            self.rebuild_music(cx);
        } else if self.music.has_back() {
            self.music_back(cx);
        } else {
            self.close_music(window, cx);
        }
    }

    pub(in crate::ui) fn close_music(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.music.is_open() {
            return;
        }
        self.leave_chat_search(window, cx);
        self.music.stage = Stage::Closed;
        self.music.side = Side::Closed;
        self.playback.player.lyrics = super::player_bar::LyricsPanel::Closed;
        cx.notify();
    }

    /// The chats' own search state is lent to «Из чатов» and given back.
    fn leave_chat_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.music.search.source == Source::Chats {
            self.music.search.source = Source::Cloud;
            self.close_search_ui(window, cx);
        }
    }

    pub(super) fn show_music_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        if tab != Tab::Search {
            self.leave_chat_search(window, cx);
        }
        self.music.back.clear();
        self.music.naming = rows::Naming::Idle;
        self.go_music(Page::Tab(tab), cx);
        self.music.back.clear();
        match tab {
            Tab::Home => self.load_music_home(cx),
            Tab::Search => {
                let focus = self.music.search_input.focus_handle(cx);
                window.focus(&focus, cx);
            }
            Tab::Library | Tab::Playlists => self.sync_soundcloud_if_stale(cx),
            Tab::Now => {}
        }
        self.rebuild_music(cx);
    }

    /// Go one page deeper; the one left keeps its place.
    pub(super) fn go_music(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.music.place.page == page {
            return;
        }
        self.music.tokens += 1;
        let next = Place::new(self.music.tokens, page.clone());
        let mut left = std::mem::replace(&mut self.music.place, next);
        left.scroll = self.music.list.logical_scroll_top();
        self.music.back.push(left);
        self.load_music_detail(cx);
        self.music.rows = Rc::from([]);
        self.music.list.reset(0);
        self.rebuild_music(cx);
    }

    pub(super) fn music_back(&mut self, cx: &mut Context<Self>) {
        let Some(place) = self.music.back.pop() else {
            return;
        };
        let scroll = place.scroll;
        self.music.place = place;
        self.rebuild_music(cx);
        self.music.list.scroll_to(scroll);
        cx.notify();
    }

    /// Ask for what the page on screen needs from SoundCloud.
    pub(super) fn load_music_detail(&mut self, cx: &mut Context<Self>) {
        let token = self.music.place.token;
        let page = self.music.place.page.clone();
        if matches!(page, Page::Tab(_) | Page::Shelf(_) | Page::Playlist(_)) {
            return;
        }
        let task = self.ask_cloud(
            cx,
            move |client| load_page(client, &page),
            move |this, answer, cx| this.music_detail_came(token, answer, cx),
        );
        self.music.place.detail = Fetch::Loading { _task: task };
    }

    fn music_detail_came(
        &mut self,
        token: u64,
        answer: qiro::soundcloud::Result<Loaded>,
        cx: &mut Context<Self>,
    ) {
        let Some(place) = self.music.place_mut(token) else {
            return;
        };
        place.detail = match answer {
            Ok(loaded) => Fetch::Ready(Detail {
                tracks: loaded.tracks.into(),
                albums: loaded.albums,
                artist: loaded.artist,
                similar: loaded.similar.into(),
            }),
            Err(error) => Fetch::Failed(error_text(&error)),
        };
        self.rebuild_music(cx);
    }

    /// The home page's SoundCloud part, asked once until it fails or the
    /// account changes.
    pub(super) fn load_music_home(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.music.home, Fetch::Idle | Fetch::Failed(_)) {
            return;
        }
        let seeds: Vec<String> = self
            .music
            .library
            .liked
            .iter()
            .take(3)
            .map(|liked| liked.track.id.clone())
            .collect();
        let known: std::collections::HashSet<String> = self
            .music
            .library
            .liked
            .iter()
            .map(|liked| liked.track.id.clone())
            .collect();
        let task = self.ask_cloud(
            cx,
            move |client| {
                let trending = client.trending()?;
                let mixes = client.discovery().unwrap_or_default();
                let related = seeds
                    .iter()
                    .filter_map(|id| client.related(id, 30).ok())
                    .collect();
                Ok((trending, mixes, pages::pick_for_you(related, &known)))
            },
            |this, answer, cx| {
                this.music.home = match answer {
                    Ok((trending, mixes, for_you)) => Fetch::Ready(Home {
                        trending: trending.into(),
                        mixes,
                        for_you: for_you.into(),
                    }),
                    Err(error) => Fetch::Failed(error_text(&error)),
                };
                this.rebuild_music(cx);
            },
        );
        self.music.home = Fetch::Loading { _task: task };
    }

    pub(super) fn music_query(&self, cx: &App) -> String {
        self.music.search_input.read(cx).value().trim().to_string()
    }

    /// The query, the category or the source changed.
    pub(super) fn music_search(
        &mut self,
        wait: std::time::Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = self.music_query(cx);
        self.music.search.more = Fetch::Idle;
        if self.music.search.source == Source::Chats {
            self.music.search.found = Fetch::Idle;
            self.sync_search_query(&query, cx);
            self.rebuild_music(cx);
            return;
        }
        let _ = window;
        if query.is_empty() {
            self.music.search.found = Fetch::Idle;
            self.rebuild_music(cx);
            return;
        }
        let category = self.music.search.category;
        let asked = query.clone();
        if category != Category::All && self.music.search.kinds_of != query {
            self.music.search.kinds.clear();
        }
        let client = self.music_client();
        // screen-scope: the music outlives a switch of accounts.
        let task = Self::spawn_app(cx, async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let Some(client) = client else {
                return;
            };
            let answer = cx
                .background_spawn(async move { client.search(&query, category, 0) })
                .await;
            this.update(cx, |this, cx| {
                this.music.search.found = match answer {
                    Ok(page) => Fetch::Ready(page),
                    Err(error) => Fetch::Failed(error_text(&error)),
                };
                this.music.search.note_kinds(asked);
                this.rebuild_music(cx);
            })
            .ok();
        });
        self.music.search.found = Fetch::Loading { _task: task };
        self.rebuild_music(cx);
    }

    /// The next page of the catalog, asked when the last row is drawn.
    pub(super) fn music_search_more(&mut self, cx: &mut Context<Self>) {
        let Fetch::Ready(SearchPage {
            next: Some(offset), ..
        }) = self.music.search.found
        else {
            return;
        };
        if !matches!(self.music.search.more, Fetch::Idle) {
            return;
        }
        let query = self.music_query(cx);
        let category = self.music.search.category;
        let task = self.ask_cloud(
            cx,
            {
                let query = query.clone();
                move |client| client.search(&query, category, offset)
            },
            move |this, answer, cx| {
                this.music.search.more = match answer {
                    Ok(page) => {
                        if let Fetch::Ready(shown) = &mut this.music.search.found {
                            shown.next = page.next;
                            for found in page.found {
                                if !shown.found.contains(&found) {
                                    shown.found.push(found);
                                }
                            }
                        }
                        Fetch::Idle
                    }
                    // The rest stays unasked until the query changes.
                    Err(error) => Fetch::Failed(error_text(&error)),
                };
                this.music.search.note_kinds(query);
                this.rebuild_music(cx);
            },
        );
        self.music.search.more = Fetch::Loading { _task: task };
    }

    pub(super) fn set_music_category(
        &mut self,
        category: Category,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.music.search.category != category {
            self.music.search.category = category;
            self.music_search(std::time::Duration::ZERO, window, cx);
        }
    }

    pub(super) fn set_music_source(
        &mut self,
        source: Source,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.music.search.source == source {
            return;
        }
        if source == Source::Chats {
            self.open_search_ui(window, cx);
            self.pick_search_tab(qiro::search_tabs::SearchTab::Music, cx);
            self.music.search.source = source;
        } else {
            self.leave_chat_search(window, cx);
        }
        let placeholder = match source {
            Source::Cloud => tr(keys::Q_MUSIC_SEARCH_CLOUD),
            Source::Chats => tr(keys::Q_MUSIC_SEARCH_CHATS),
        };
        self.music.search_input.update(cx, |input, cx| {
            input.set_placeholder(placeholder, window, cx);
        });
        let focus = self.music.search_input.focus_handle(cx);
        window.focus(&focus, cx);
        self.music_search(std::time::Duration::ZERO, window, cx);
    }

    /// Open the artist behind a track's name.
    pub(super) fn open_track_artist(&mut self, track: Track, name: String, cx: &mut Context<Self>) {
        let asked = name.clone();
        let task = self.ask_cloud(
            cx,
            move |client| client.track_artist(&track, &asked),
            move |this, answer, cx| match answer {
                Ok(Some(artist)) => this.go_music(Page::Artist(artist), cx),
                Ok(None) => this.set_note(StatusNote::info(tr_with(
                    keys::Q_MUSIC_ARTIST_MISSING,
                    &[("name", &name)],
                ))),
                Err(error) => this.set_note(StatusNote::error(error_text(&error))),
            },
        );
        self.music.queue.errand = Some(task);
    }

    pub(super) fn open_found(&mut self, found: &Found, cx: &mut Context<Self>) {
        match found {
            Found::Track(track) => self.go_music(Page::Track(track.clone()), cx),
            Found::Album(album) => {
                self.music
                    .library
                    .note_recent(qiro::soundcloud::library::Recent::Album(album.clone()));
                self.save_music_library(cx);
                self.go_music(Page::Album(album.clone()), cx);
            }
            Found::Artist(artist) => self.go_music(Page::Artist(artist.clone()), cx),
        }
    }
}
