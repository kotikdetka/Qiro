//! Which rows a page has, and the rows that are no track: headers, notes,
//! the card of an album, a track or an artist.
use super::cards::{Card, SIDE, chip, columns};
use super::rows::{Look, pill_button, second_pill, spinner};
use super::*;
use crate::ui::pressable::PressableDiv as _;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use qiro::soundcloud::{ReleaseKind, sized_artwork};
use qiro::voice::format_voice_duration;
use std::collections::HashSet;

/// Tracks of an artist's page before «Показать все» (`kArtistTrackPageSize`).
const ARTIST_TRACKS: usize = 12;

/// Which releases of an artist are listed (mokaGram `DiscographyFilter`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) enum Releases {
    #[default]
    All,
    Albums,
    SinglesAndEps,
}

impl Releases {
    pub(super) fn has(self, kind: ReleaseKind) -> bool {
        let short = matches!(kind, ReleaseKind::Single | ReleaseKind::Ep);
        match self {
            Self::All => true,
            Self::Albums => !short,
            Self::SinglesAndEps => short,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::All => tr(keys::Q_MUSIC_ALL_RELEASES),
            Self::Albums => tr(keys::Q_MUSIC_ALBUMS),
            Self::SinglesAndEps => tr(keys::Q_MUSIC_SINGLES_AND_EPS),
        }
    }
}

/// One row of a page.
#[derive(Clone)]
pub(super) enum Row {
    /// A section's name; with a shelf, «Показать все» opens it.
    Title(SharedString, Option<Shelf>),
    /// «‹  Name» over an opened shelf or playlist.
    PageTitle(SharedString),
    Recent,
    Cards(SharedString, Rc<[Card]>),
    /// Line `.2` of an opened shelf.
    Grid(SharedString, Rc<[Card]>, usize),
    /// The chips over an artist's releases.
    Releases,
    Hero,
    Track(Rc<[Track]>, usize, Look),
    Find(Found),
    Featured(Artist),
    Playlist(usize),
    CreatePlaylist,
    Account,
    Note(SharedString),
    Spinner(SharedString),
    Failed(SharedString),
    ChatFinds,
    Room(f32),
}

pub(super) fn kind_label(kind: ReleaseKind) -> &'static str {
    match kind {
        ReleaseKind::Album => tr(keys::Q_MUSIC_ALBUM),
        ReleaseKind::Single => tr(keys::Q_MUSIC_SINGLE),
        ReleaseKind::Ep => tr(keys::Q_MUSIC_EP),
        ReleaseKind::Compilation => tr(keys::Q_MUSIC_COMPILATION),
        ReleaseKind::Playlist => tr(keys::Q_MUSIC_PLAYLIST),
    }
}

fn shelf_title(shelf: Shelf) -> &'static str {
    match shelf {
        Shelf::Weekly => tr(keys::Q_MUSIC_WEEKLY),
        Shelf::Trending => tr(keys::Q_MUSIC_TRENDING),
        Shelf::Daily => tr(keys::Q_MUSIC_DAILY),
        Shelf::ForYou => tr(keys::Q_MUSIC_FOR_YOU),
        Shelf::Favorites => tr(keys::Q_MUSIC_FAVORITES),
    }
}

/// «Для вас» out of what sounds like the latest likes: in turn from each
/// list, nothing liked already, four of one artist at most.
pub(super) fn pick_for_you(related: Vec<Vec<Track>>, known: &HashSet<String>) -> Vec<Track> {
    let longest = related.iter().map(Vec::len).max().unwrap_or(0);
    let mut picked: Vec<Track> = Vec::new();
    for at in 0..longest {
        for track in related.iter().filter_map(|list| list.get(at)) {
            let same = picked.iter().filter(|t| t.artist == track.artist).count();
            if !known.contains(&track.id) && same < 4 && !picked.iter().any(|t| t.id == track.id) {
                picked.push(track.clone());
            }
        }
    }
    picked
}

fn track_cards(tracks: &Rc<[Track]>) -> Rc<[Card]> {
    (0..tracks.len())
        .map(|ix| Card::Track(tracks.clone(), ix))
        .collect()
}

/// Whoever made the similar tracks, once each and without the artist
/// themself.
pub(super) fn similar_makers(tracks: &[Track], artist: &str) -> Vec<Card> {
    let mut seen = HashSet::from([artist.to_lowercase()]);
    tracks
        .iter()
        .filter(|track| !track.artist.is_empty() && seen.insert(track.artist.to_lowercase()))
        .map(|track| Card::Maker(track.clone()))
        .collect()
}

impl QiroApp {
    fn liked_tracks(&self) -> Rc<[Track]> {
        self.music
            .library
            .liked
            .iter()
            .map(|liked| liked.track.clone())
            .collect()
    }

    fn shelf_cards(&self, shelf: Shelf) -> Rc<[Card]> {
        let home = self.music.home.ready();
        let mix = |title: &str| -> Rc<[Card]> {
            home.into_iter()
                .flat_map(|home| &home.mixes)
                .filter(|album| album.title.trim().eq_ignore_ascii_case(title))
                .take(1)
                .map(|album| Card::Album(album.clone()))
                .collect()
        };
        match shelf {
            Shelf::Weekly => mix("weekly wave"),
            Shelf::Daily => mix("daily drops"),
            Shelf::Trending => home.map_or_else(|| Rc::from([]), |h| track_cards(&h.trending)),
            Shelf::ForYou => home.map_or_else(|| Rc::from([]), |h| track_cards(&h.for_you)),
            Shelf::Favorites => track_cards(&self.liked_tracks()),
        }
    }

    /// Lay the page out again: something it shows changed.
    pub(in crate::ui) fn rebuild_music(&mut self, cx: &mut Context<Self>) {
        if !self.music.is_open() {
            return;
        }
        let rows = self.music_rows(cx);
        let old = self.music.rows.len();
        self.music.rows = rows.into();
        // The rows are measured again; the place stays.
        self.music.list.splice(0..old, self.music.rows.len());
        cx.notify();
    }

    fn music_rows(&mut self, cx: &mut Context<Self>) -> Vec<Row> {
        let mut rows = match self.music.place.page.clone() {
            Page::Tab(Tab::Now) => return Vec::new(),
            Page::Tab(Tab::Home) => self.home_rows(),
            Page::Tab(Tab::Search) => self.search_rows(cx),
            Page::Tab(Tab::Library) => {
                let liked = self.liked_tracks();
                let mut rows = vec![Row::Account];
                if liked.is_empty() {
                    rows.push(Row::Note(tr(keys::Q_MUSIC_LIBRARY_EMPTY).into()));
                }
                rows.extend(track_rows(&liked, &Look::Covers, usize::MAX));
                rows
            }
            Page::Tab(Tab::Playlists) => {
                let count = self.music.library.playlists.len();
                let mut rows = vec![Row::CreatePlaylist, Row::Account];
                rows.extend((0..count).map(Row::Playlist));
                if count == 0 {
                    rows.push(Row::Note(tr(keys::Q_MUSIC_PLAYLISTS_EMPTY).into()));
                }
                rows
            }
            Page::Shelf(shelf) => {
                let cards = self.shelf_cards(shelf);
                let title = SharedString::from(shelf_title(shelf));
                let mut rows = vec![Row::PageTitle(title.clone())];
                if cards.is_empty() {
                    rows.push(Row::Note(tr(keys::Q_MUSIC_NO_TRACKS).into()));
                }
                // As many lines as one column would need; the empty ones
                // take no room (the width is known only when drawn).
                rows.extend((0..cards.len()).map(|at| Row::Grid(title.clone(), cards.clone(), at)));
                rows
            }
            Page::Playlist(id) => {
                let Some(list) = self.music.library.playlist(&id) else {
                    return vec![Row::Note(tr(keys::Q_MUSIC_NO_TRACKS).into())];
                };
                let look = if list.origin == qiro::soundcloud::library::Origin::Here {
                    Look::Own(id)
                } else {
                    Look::Covers
                };
                let tracks: Rc<[Track]> = list.tracks.clone().into();
                let mut rows = vec![Row::Hero];
                if tracks.is_empty() {
                    rows.push(Row::Note(tr(keys::Q_MUSIC_NO_TRACKS).into()));
                }
                rows.extend(track_rows(&tracks, &look, usize::MAX));
                rows
            }
            page @ (Page::Album(_) | Page::Artist(_) | Page::Track(_)) => self.detail_rows(&page),
        };
        rows.push(Row::Room(16.));
        rows
    }

    fn home_rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        if !self.music.library.recent.is_empty() {
            rows.push(Row::Title(tr(keys::Q_MUSIC_RECENT).into(), None));
            rows.push(Row::Recent);
        }
        if matches!(self.music.home, Fetch::Loading { .. }) {
            rows.push(Row::Spinner(tr(keys::Q_MUSIC_LOADING_MIXES).into()));
        }
        for shelf in [Shelf::Weekly, Shelf::Trending, Shelf::Daily] {
            if shelf != Shelf::Trending || !self.chat_prefs.hide_trending {
                self.push_shelf(&mut rows, shelf);
            }
        }
        match &self.music.home {
            Fetch::Failed(text) => rows.push(Row::Failed(text.clone())),
            Fetch::Ready(home) if home.trending.is_empty() && home.mixes.is_empty() => {
                rows.push(Row::Failed(tr(keys::Q_MUSIC_MIXES_FAILED).into()));
            }
            _ => {}
        }
        self.push_shelf(&mut rows, Shelf::ForYou);
        if self.music.library.liked.is_empty() {
            rows.push(Row::Note(tr(keys::Q_MUSIC_LIKES_FOR_RECS).into()));
        }
        self.push_shelf(&mut rows, Shelf::Favorites);
        rows
    }

    fn push_shelf(&self, rows: &mut Vec<Row>, shelf: Shelf) {
        let cards = self.shelf_cards(shelf);
        if !cards.is_empty() {
            let title = SharedString::from(shelf_title(shelf));
            rows.push(Row::Title(title.clone(), Some(shelf)));
            rows.push(Row::Cards(title, cards));
        }
    }

    fn search_rows(&mut self, cx: &mut Context<Self>) -> Vec<Row> {
        let query = self.music_query(cx);
        if self.music.search.source == Source::Chats {
            return vec![Row::ChatFinds];
        }
        let search = &self.music.search;
        match &search.found {
            Fetch::Idle => Vec::new(),
            Fetch::Loading { .. } => vec![Row::Spinner(tr(keys::Q_MUSIC_SEARCHING).into())],
            Fetch::Failed(text) => vec![Row::Failed(text.clone())],
            Fetch::Ready(page) if page.found.is_empty() => vec![Row::Note(
                tr_with(keys::Q_MUSIC_NOTHING_FOUND, &[("query", &query)]).into(),
            )],
            Fetch::Ready(page) => {
                let tracks: Rc<[Track]> = page
                    .found
                    .iter()
                    .filter_map(|found| match found {
                        Found::Track(track) => Some(track.clone()),
                        _ => None,
                    })
                    .collect();
                let mut at = 0;
                let mut rows: Vec<Row> = page
                    .found
                    .iter()
                    .enumerate()
                    .map(|(ix, found)| match found {
                        Found::Track(_) => {
                            at += 1;
                            Row::Track(tracks.clone(), at - 1, Look::Covers)
                        }
                        Found::Artist(artist)
                            if ix == 0 && artist.name.eq_ignore_ascii_case(&query) =>
                        {
                            Row::Featured(artist.clone())
                        }
                        other => Row::Find(other.clone()),
                    })
                    .collect();
                match &search.more {
                    Fetch::Loading { .. } => {
                        rows.push(Row::Spinner(tr(keys::CONTACTS_LOADING).into()));
                    }
                    Fetch::Failed(text) => rows.push(Row::Note(text.clone())),
                    _ => {}
                }
                rows
            }
        }
    }

    fn detail_rows(&self, page: &Page) -> Vec<Row> {
        let mut rows = vec![Row::Hero];
        let detail = match &self.music.place.detail {
            Fetch::Idle => return rows,
            Fetch::Loading { .. } => {
                rows.push(Row::Spinner(tr(keys::CONTACTS_LOADING).into()));
                return rows;
            }
            Fetch::Failed(text) => {
                rows.push(Row::Failed(text.clone()));
                return rows;
            }
            Fetch::Ready(detail) => detail,
        };
        let listed = self.music.place.releases;
        let albums: Rc<[Card]> = detail
            .albums
            .iter()
            .filter(|album| listed.has(album.kind))
            .cloned()
            .map(Card::Album)
            .collect();
        let name = match page {
            Page::Album(album) => &album.artist,
            Page::Track(track) => &track.artist,
            Page::Artist(artist) => &artist.name,
            _ => return rows,
        };
        if detail.tracks.is_empty() && detail.albums.is_empty() {
            rows.push(Row::Note(tr(keys::Q_MUSIC_NO_TRACKS).into()));
        }
        if !detail.tracks.is_empty() {
            let (title, look, most) = match page {
                Page::Artist(_) => (tr(keys::Q_MUSIC_POPULAR), Look::Covers, ARTIST_TRACKS),
                Page::Album(_) => (tr(keys::Q_MUSIC_TRACKS), Look::Numbers, usize::MAX),
                _ => (tr(keys::Q_MUSIC_TRACKS), Look::Covers, usize::MAX),
            };
            rows.push(Row::Title(title.into(), None));
            rows.extend(track_rows(&detail.tracks, &look, most));
        }
        if matches!(page, Page::Artist(_)) && !detail.albums.is_empty() {
            rows.push(Row::Title(tr(keys::Q_MUSIC_DISCOGRAPHY).into(), None));
            rows.push(Row::Releases);
            rows.push(if albums.is_empty() {
                Row::Note(tr(keys::Q_MUSIC_NO_RELEASES).into())
            } else {
                // Each filter's shelf starts at its first card.
                Row::Cards(listed.label().into(), albums)
            });
        } else if !albums.is_empty() {
            let title: SharedString = tr_with(keys::Q_MUSIC_MORE_FROM, &[("name", name)]).into();
            rows.push(Row::Title(title.clone(), None));
            rows.push(Row::Cards(title, albums));
        }
        let (title, similar) = if matches!(page, Page::Artist(_)) {
            (
                tr(keys::Q_MUSIC_SIMILAR_ARTISTS),
                similar_makers(&detail.similar, name).into(),
            )
        } else {
            (tr(keys::Q_MUSIC_SIMILAR), track_cards(&detail.similar))
        };
        if !similar.is_empty() {
            rows.push(Row::Title(title.into(), None));
            rows.push(Row::Cards(title.into(), similar));
        }
        rows
    }

    pub(super) fn music_row(
        &mut self,
        ix: usize,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(row) = self.music.rows.get(ix).cloned() else {
            return div().into_any_element();
        };
        if ix + 1 == self.music.rows.len() && self.music.place.page == Page::Tab(Tab::Search) {
            self.music_search_more(cx);
        }
        match row {
            Row::Title(title, shelf) => self.section_title(title, shelf, cx),
            Row::PageTitle(title) => {
                let look = self.music_theme(cx);
                let theme = &*look;
                div()
                    .h(px(56.))
                    .px(px(SIDE))
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .id("music-page-title")
                            .max_w_full()
                            .h(px(40.))
                            .px(px(8.))
                            .rounded(px(20.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .cursor_pointer()
                            .role(Role::Button)
                            .aria_label(tr(keys::CREATE_GROUP_BACK))
                            .pressable(theme)
                            .on_click(cx.listener(|this, _, _, cx| this.music_back(cx)))
                            .child(Icon::new(IconName::ChevronLeft).size(px(20.)).flex_none())
                            .child(heading(title)),
                    )
                    .into_any_element()
            }
            Row::Recent => self.recent_grid(width, cx),
            Row::Cards(name, cards) => self.shelf(&name, &cards, width, cx),
            Row::Grid(name, cards, line) => {
                if line * columns(width - 2. * SIDE, 180., 8) >= cards.len() {
                    div().into_any_element()
                } else {
                    self.grid_line(&name, &cards, line, width, cx)
                }
            }
            Row::Releases => {
                let look = self.music_theme(cx);
                let listed = self.music.place.releases;
                let all = [Releases::All, Releases::Albums, Releases::SinglesAndEps];
                div()
                    .px(px(SIDE + 8.))
                    .pb(px(8.))
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .children(all.map(|of| {
                        chip(of.label(), listed == of, &look).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.music.place.releases = of;
                                this.rebuild_music(cx);
                            },
                        ))
                    }))
                    .into_any_element()
            }
            Row::Hero => self.hero(width, cx),
            Row::Track(list, at, look) => self.track_row(&list, at, &look, cx),
            Row::Find(found) => self.entity_row(ix, &found, cx),
            Row::Featured(artist) => self.featured_artist(&artist, cx),
            Row::Playlist(at) => match self.music.library.playlists.get(at).cloned() {
                Some(list) => self.playlist_row(at, &list, cx),
                None => div().into_any_element(),
            },
            Row::CreatePlaylist => {
                let look = self.music_theme(cx);
                let theme = &*look;
                div()
                    .h(px(56.))
                    .px(px(SIDE))
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .id("music-create-playlist")
                            .h(px(40.))
                            .px(px(8.))
                            .rounded(px(20.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .cursor_pointer()
                            .role(Role::Button)
                            .pressable(theme)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.start_playlist_name(rows::Naming::New(None), window, cx);
                            }))
                            .child(Icon::new(IconName::Plus).size(px(20.)).flex_none())
                            .child(heading(tr(keys::Q_MUSIC_CREATE_PLAYLIST).into())),
                    )
                    .into_any_element()
            }
            Row::Account => self.soundcloud_card(cx),
            Row::Note(text) => note(text, self.music_theme(cx).muted_foreground).into_any_element(),
            Row::Spinner(text) => {
                let color = self.music_theme(cx).muted_foreground;
                note(text, color)
                    .child(div().mt(px(12.)).child(spinner(24., color)))
                    .into_any_element()
            }
            Row::Failed(text) => {
                let button = pill_button(
                    "music-retry",
                    tr(keys::STORY_UPLOAD_RETRY),
                    140.,
                    &self.music_theme(cx),
                );
                note(text, self.music_theme(cx).muted_foreground)
                    .child(
                        button.mt(px(12.)).on_click(
                            cx.listener(|this, _, window, cx| this.retry_music(window, cx)),
                        ),
                    )
                    .into_any_element()
            }
            Row::ChatFinds => self.music_chat_finds(cx),
            Row::Room(height) => div().h(px(height)).into_any_element(),
        }
    }

    fn retry_music(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.music.place.page {
            Page::Tab(Tab::Search) => self.music_search(std::time::Duration::ZERO, window, cx),
            Page::Tab(_) | Page::Shelf(_) | Page::Playlist(_) => {
                self.music.home = Fetch::Idle;
                self.load_music_home(cx);
            }
            _ => self.load_music_detail(cx),
        }
        self.rebuild_music(cx);
    }

    fn section_title(
        &self,
        title: SharedString,
        shelf: Option<Shelf>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let look = self.music_theme(cx);
        let theme = &*look;
        div()
            .h(px(56.))
            .px(px(SIDE + 8.))
            .flex()
            .items_center()
            .justify_between()
            .child(heading(title.clone()))
            .when_some(shelf, |row, shelf| {
                row.child(
                    div()
                        .id(SharedString::from(format!("{title}-all")))
                        .h(px(40.))
                        .px(px(16.))
                        .flex_none()
                        .rounded_full()
                        .flex()
                        .items_center()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.primary)
                        .cursor_pointer()
                        .role(Role::Button)
                        .pressable(theme)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.go_music(Page::Shelf(shelf), cx);
                        }))
                        .child(tr(keys::RECENT_FREQUENT_ALL)),
                )
            })
            .into_any_element()
    }

    /// The card over an album's, a track's or an artist's page
    /// (`HomeAlbumHeader`).
    fn hero(&mut self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let view = width - 2. * 16.;
        let compact = view < 420.;
        let detail_artist = self
            .music
            .place
            .detail
            .ready()
            .and_then(|detail| detail.artist.clone());
        let page = self.music.place.page.clone();
        if let Page::Artist(artist) = &page {
            return self.artist_hero(detail_artist.as_ref().unwrap_or(artist), view, cx);
        }
        let (kind, title, author, art) = match &page {
            Page::Album(album) => (
                kind_label(album.kind),
                album.title.clone(),
                album.artist.clone(),
                album.artwork.clone(),
            ),
            Page::Track(track) => (
                tr(keys::Q_MUSIC_TRACK),
                track.title.clone(),
                track.artist.clone(),
                track.artwork.clone(),
            ),
            Page::Playlist(id) => match self.music.library.playlist(id) {
                Some(list) => (
                    kind_label(ReleaseKind::Playlist),
                    rows::playlist_name(list),
                    String::new(),
                    list.tracks
                        .first()
                        .map(|track| track.artwork.clone())
                        .unwrap_or_default(),
                ),
                None => return div().into_any_element(),
            },
            _ => return div().into_any_element(),
        };
        let named = !author.is_empty();
        let mut facts = Vec::new();
        match (&page, self.music.place.detail.ready()) {
            (Page::Album(album), detail) => {
                if album.year > 0 {
                    facts.push(album.year.to_string());
                }
                let count = detail.map_or(album.track_count as usize, |d| d.tracks.len());
                facts.push(tr_with(
                    keys::Q_MUSIC_TRACK_COUNT,
                    &[("count", &count.to_string())],
                ));
                if let Some(detail) = detail {
                    let secs: f64 = detail.tracks.iter().map(Track::duration_secs).sum();
                    facts.push(format_voice_duration(secs as i32));
                }
            }
            (Page::Track(track), _) => {
                facts.push(format_voice_duration(track.duration_secs() as i32));
                if !track.genre.is_empty() {
                    facts.push(track.genre.clone());
                }
            }
            (Page::Playlist(id), _) => {
                if let Some(list) = self.music.library.playlist(id) {
                    facts.push(tr_with(
                        keys::Q_MUSIC_TRACK_COUNT,
                        &[("count", &list.tracks.len().to_string())],
                    ));
                    let secs: f64 = list.tracks.iter().map(Track::duration_secs).sum();
                    facts.push(format_voice_duration(secs as i32));
                }
            }
            _ => {}
        }
        let side = (view / if compact { 2. } else { 3. }).clamp(128., 200.);
        let path = self.music_cover(&sized_artwork(&art, "t500x500"), cx);
        let avatar = match &detail_artist {
            Some(artist) => self.music_cover(&sized_artwork(&artist.avatar, "t200x200"), cx),
            None => None,
        };
        // A long name gets smaller letters, not a third line.
        let largest = (view / 12.).clamp(32., 60.);
        let room = (view - if compact { 32. } else { side + 56. }).max(120.);
        let size = (room * 2. / (title.chars().count().max(1) as f32 * 0.56)).clamp(28., largest);
        let look = self.music_theme(cx);
        let theme = &*look;
        let (open_page, asked) = (page.clone(), author.clone());
        let text = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .text_color(theme.muted_foreground)
                    .child(kind),
            )
            .child(
                div()
                    .line_clamp(2)
                    .text_size(px(size))
                    .line_height(px(size * 1.15))
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .child(
                div()
                    .mt(px(8.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(14.))
                    .line_height(px(24.))
                    .when(avatar.is_some(), |line| {
                        line.child(covers::cover_box(avatar.as_deref(), 24., 12., theme))
                    })
                    .when(named, |line| {
                        line.child(
                            div()
                                .id("music-hero-author")
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .cursor_pointer()
                                .role(Role::Link)
                                .hover(|s| s.underline())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(artist) = &detail_artist {
                                        this.go_music(Page::Artist(artist.clone()), cx);
                                    } else if let Page::Track(track) = &open_page {
                                        this.open_track_artist(track.clone(), asked.clone(), cx);
                                    }
                                }))
                                .child(author),
                        )
                    })
                    .children(facts.into_iter().enumerate().map(|(at, fact)| {
                        div()
                            .flex()
                            .gap(px(8.))
                            .text_color(theme.muted_foreground)
                            .when(at > 0 || named, |line| line.child("·"))
                            .child(fact)
                    })),
            )
            .child(self.play_buttons(page, theme, cx).mt(px(12.)));
        div()
            .p(px(16.))
            .child(
                div()
                    .p(px(16.))
                    .rounded(px(22.))
                    .bg(theme.popover)
                    .flex()
                    .when(compact, |card| card.flex_col())
                    .when(!compact, |card| card.items_center())
                    .gap(px(24.))
                    .child(covers::cover_box(path.as_deref(), side, 16., theme))
                    .child(text),
            )
            .into_any_element()
    }

    fn artist_hero(&mut self, artist: &Artist, view: f32, cx: &mut Context<Self>) -> AnyElement {
        let small = view < 480.;
        let side = if small { 64. } else { 88. };
        let avatar = self.music_cover(&sized_artwork(&artist.avatar, "t200x200"), cx);
        let banner = self.music_cover(&artist.banner, cx);
        let banner_h = (view / 4.).clamp(112., 220.);
        let look = self.music_theme(cx);
        let theme = &*look;
        let play = Page::Artist(artist.clone());
        div()
            .p(px(16.))
            .child(
                div()
                    .rounded(px(22.))
                    .overflow_hidden()
                    .bg(theme.popover)
                    .when_some(banner, |card, path| {
                        card.child(
                            div().relative().h(px(banner_h)).w_full().child(
                                img(crate::ui::image_budget::sized_media(
                                    &path,
                                    (px(view), px(banner_h)),
                                    None,
                                    crate::ui::image_budget::Fit::Cover,
                                ))
                                .size_full()
                                .rounded_t(px(22.))
                                .object_fit(ObjectFit::Cover),
                            ),
                        )
                    })
                    .child(
                        div()
                            .p(px(16.))
                            .flex()
                            .items_center()
                            .gap(px(16.))
                            .child(covers::cover_box(avatar.as_deref(), side, side / 2., theme))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(if small { 28. } else { 36. }))
                                            .line_height(px(if small { 40. } else { 48. }))
                                            .font_weight(FontWeight::BOLD)
                                            .child(artist.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(14.))
                                            .line_height(px(20.))
                                            .text_color(theme.muted_foreground)
                                            .child(tr(keys::Q_MUSIC_ARTIST)),
                                    ),
                            )
                            .child(
                                self.play_buttons(play, theme, cx)
                                    .when(small, |row| row.flex_col()),
                            ),
                    ),
            )
            .into_any_element()
    }

    /// «Слушать», and «Перемешать» where there is more than one track.
    fn play_buttons(&self, page: Page, theme: &Theme, cx: &Context<Self>) -> Div {
        let many = !matches!(page, Page::Track(_));
        let play = page.clone();
        div()
            .flex()
            .flex_none()
            .gap(px(8.))
            .child(
                pill_button("music-hero-play", tr(keys::Q_MUSIC_LISTEN), 112., theme)
                    .on_click(cx.listener(move |this, _, _, cx| this.play_page(&play, cx))),
            )
            .when(many, |row| {
                row.child(
                    second_pill("music-hero-shuffle", tr(keys::Q_MUSIC_SHUFFLE), 132., theme)
                        .on_click(cx.listener(move |this, _, _, cx| this.shuffle_page(&page, cx))),
                )
            })
    }

    /// What an inner page has to play, once it is there.
    fn page_tracks(&self, page: &Page) -> Option<Rc<[Track]>> {
        match page {
            Page::Playlist(id) => {
                let list = self.music.library.playlist(id)?;
                Some(list.tracks.clone().into())
            }
            _ => {
                let detail = self.music.place.detail.ready()?;
                Some(detail.tracks.clone())
            }
        }
        .filter(|tracks: &Rc<[Track]>| !tracks.is_empty())
    }

    /// Play what an inner page shows out of order, from any of its tracks.
    fn shuffle_page(&mut self, page: &Page, cx: &mut Context<Self>) {
        self.playback.player.order = qiro::playlist::OrderMode::Shuffle;
        let Some(tracks) = self.page_tracks(page) else {
            self.play_page(page, cx);
            return;
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |passed| passed.as_nanos());
        let first = (now % tracks.len() as u128) as usize;
        self.play_cloud_list(tracks, first, cx);
    }

    /// Play what an inner page shows.
    fn play_page(&mut self, page: &Page, cx: &mut Context<Self>) {
        let loaded = self.page_tracks(page);
        match (loaded, page) {
            (Some(tracks), _) => self.play_cloud_list(tracks, 0, cx),
            (None, Page::Track(track)) => self.play_cloud_list(Rc::from([track.clone()]), 0, cx),
            (None, Page::Album(album)) => self.play_album(album.clone(), cx),
            (None, Page::Artist(artist)) => self.play_artist(artist.clone(), cx),
            _ => {}
        }
    }
}

fn track_rows<'a>(
    tracks: &'a Rc<[Track]>,
    look: &'a Look,
    most: usize,
) -> impl Iterator<Item = Row> + 'a {
    (0..tracks.len().min(most)).map(|ix| Row::Track(tracks.clone(), ix, look.clone()))
}

fn heading(text: SharedString) -> Div {
    div()
        .min_w_0()
        .truncate()
        .text_size(px(20.))
        .line_height(px(28.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

pub(super) fn note(text: SharedString, color: Hsla) -> Div {
    div()
        .px(px(24.))
        .py(px(32.))
        .flex()
        .flex_col()
        .items_center()
        .text_center()
        .text_size(px(14.))
        .line_height(px(20.))
        .text_color(color)
        .child(text)
}
