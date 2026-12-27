//! Cards of the home page and of the inner pages: the shelves that slide
//! sideways, the grids they open into, and «Недавно».
use super::rows::spinner;
use super::track_menu::{Spot, track_menu};
use super::*;
use crate::ui::pressable::PressableDiv as _;
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use qiro::soundcloud::library::Recent;
use qiro::soundcloud::sized_artwork;
use std::collections::HashMap;
use std::time::Duration;

/// `kHomeCardWidth` 200 × 256 with an 8 gap; a shelf shows a dozen.
const CARD_W: f32 = 200.;
const CARD_H: f32 = 256.;
const GAP: f32 = 8.;
const INSET: f32 = 10.;
const SHELF_MAX: usize = 12;
const SLIDE_MS: u64 = 320;
/// The page's side margin (`BoxParts::kOuterSide`).
pub(super) const SIDE: f32 = 14.;

/// A choice among a few over a list.
pub(super) fn chip(label: &'static str, on: bool, theme: &Theme) -> Stateful<Div> {
    let over = theme.secondary_hover;
    div()
        .id(label)
        .h(px(32.))
        .px(px(12.))
        .rounded(px(16.))
        .flex()
        .items_center()
        .text_size(px(14.))
        .cursor_pointer()
        .role(Role::Button)
        .bg(if on { theme.secondary } else { theme.popover })
        .when(on, |chip| chip.text_color(theme.primary))
        .hover(move |s| s.bg(over))
        .child(label)
}

/// One card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Card {
    Track(Rc<[Track]>, usize),
    Album(Album),
    /// Whoever made this track.
    Maker(Track),
}

/// Where a shelf has slid to, and from where.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Slide {
    from: f32,
    to: f32,
    step: u32,
}

/// The shelves' places by the name of the shelf.
#[derive(Default)]
pub(super) struct Shelves(HashMap<SharedString, Slide>);

impl Shelves {
    /// Slide by `by`, kept inside `0..=max`; `glide` animates it.
    fn shift(&mut self, name: &SharedString, by: f32, max: f32, glide: bool) -> bool {
        let slide = self.0.entry(name.clone()).or_default();
        let to = (slide.to + by).clamp(0., max.max(0.));
        if to == slide.to {
            return false;
        }
        slide.from = if glide { slide.to } else { to };
        slide.to = to;
        if glide {
            slide.step = slide.step.wrapping_add(1);
        }
        true
    }
}

/// How many columns of at least `min` fit in `width`.
pub(super) fn columns(width: f32, min: f32, most: usize) -> usize {
    (((width + GAP) / (min + GAP)).floor() as usize).clamp(1, most)
}

impl QiroApp {
    fn open_card(&mut self, card: &Card, cx: &mut Context<Self>) {
        match card {
            Card::Track(list, ix) => {
                if let Some(track) = list.get(*ix) {
                    self.go_music(Page::Track(track.clone()), cx);
                }
            }
            Card::Album(album) => self.open_found(&Found::Album(album.clone()), cx),
            Card::Maker(track) => {
                self.open_track_artist(track.clone(), track.artist.clone(), cx);
            }
        }
    }

    fn play_card(&mut self, card: &Card, cx: &mut Context<Self>) {
        match card {
            Card::Track(list, ix) => self.play_cloud_list(list.clone(), *ix, cx),
            Card::Album(album) => self.play_album(album.clone(), cx),
            Card::Maker(_) => {}
        }
    }

    pub(super) fn play_album(&mut self, album: Album, cx: &mut Context<Self>) {
        self.set_note(StatusNote::info(tr(keys::CONTACTS_LOADING)));
        let task = self.ask_cloud(
            cx,
            move |client| client.album_tracks(&album.id),
            |this, answer, cx| match answer {
                Ok(tracks) if tracks.is_empty() => {
                    this.set_note(StatusNote::info(tr(keys::Q_MUSIC_NO_TRACKS)));
                }
                Ok(tracks) => this.play_cloud_list(tracks.into(), 0, cx),
                Err(error) => this.set_note(StatusNote::error(error_text(&error))),
            },
        );
        self.music.queue.errand = Some(task);
    }

    /// The round play mark over a cover; it reports what the track does.
    fn play_mark(&self, now: bool, side: f32, theme: &Theme) -> Div {
        let mark = if now && self.cloud_is_loading() {
            spinner(18., theme.primary_foreground)
        } else {
            Icon::new(if now && self.is_playing() {
                IconName::Pause
            } else {
                IconName::Play
            })
            .size(px(18.))
            .text_color(theme.primary_foreground)
            .into_any_element()
        };
        div()
            .size(px(side))
            .flex_none()
            .rounded_full()
            .bg(theme.primary)
            .flex()
            .items_center()
            .justify_center()
            .child(mark)
    }

    fn card(
        &mut self,
        name: &str,
        ix: usize,
        card: &Card,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (title, details, art, track) = match card {
            Card::Track(list, at) => {
                let Some(track) = list.get(*at) else {
                    return div().into_any_element();
                };
                (
                    track.title.clone(),
                    track.artist.clone(),
                    track.artwork.clone(),
                    Some(track.clone()),
                )
            }
            Card::Album(album) => (
                album.title.clone(),
                [super::pages::kind_label(album.kind), album.artist.as_str()]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · "),
                album.artwork.clone(),
                None,
            ),
            Card::Maker(track) => (
                track.artist.clone(),
                tr(keys::Q_MUSIC_ARTIST).to_string(),
                track.artwork.clone(),
                None,
            ),
        };
        let side = width - 2. * INSET;
        let round = matches!(card, Card::Maker(_));
        let path = self.music_cover(&sized_artwork(&art, "t500x500"), cx);
        let now = track.as_ref().is_some_and(|t| self.is_cloud_now(&t.id));
        let group = SharedString::from(format!("{name}-{ix}"));
        let look = self.music_theme(cx);
        let theme = &*look;
        let mark = (!round).then(|| {
            let card = card.clone();
            div()
                .id("play")
                .absolute()
                .right(px(8.))
                .bottom(px(8.))
                .rounded_full()
                .role(Role::Button)
                .aria_label(tr(keys::Q_AV_PLAY))
                .cursor_pointer()
                .when(!now, |mark| {
                    mark.opacity(0.)
                        .group_hover(group.clone(), |s| s.opacity(1.))
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.play_card(&card, cx);
                }))
                .child(self.play_mark(now, 38., theme))
        });
        let open = card.clone();
        let app = cx.entity().downgrade();
        let body = div()
            .id(group.clone())
            .group(group)
            .w(px(width))
            .h(px(CARD_H - CARD_W + width))
            .flex_none()
            .p(px(INSET))
            .rounded(px(22.))
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(title.clone())
            .pressable(theme)
            .on_click(cx.listener(move |this, _, _, cx| this.open_card(&open, cx)))
            .child(
                covers::cover_box(
                    path.as_deref(),
                    side,
                    if round { side / 2. } else { 12. },
                    theme,
                )
                .relative()
                .children(mark),
            )
            .child(
                div()
                    .mt(px(8.))
                    .truncate()
                    .when(round, |line| line.text_center())
                    .text_size(px(15.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(crate::ui::bidi_line::name_line(title)),
            )
            .child(
                div()
                    .truncate()
                    .when(round, |line| line.text_center())
                    .text_size(px(14.))
                    .line_height(px(22.))
                    .text_color(theme.muted_foreground)
                    .child(crate::ui::bidi_line::one_line_plain(details)),
            );
        match track {
            Some(track) => body
                .context_menu(move |menu, window, cx| {
                    track_menu(menu, &app, &track, &Spot::List, window, cx)
                })
                .into_any_element(),
            None => body.into_any_element(),
        }
    }

    /// A shelf that slides sideways.
    pub(super) fn shelf(
        &mut self,
        name: &SharedString,
        cards: &[Card],
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let view = width - 2. * SIDE;
        let count = cards.len().min(SHELF_MAX);
        let max = (count as f32 * (CARD_W + GAP) - GAP - view).max(0.);
        let slide = self.music.shelves.0.get(name).copied().unwrap_or_default();
        let to = slide.to.min(max);
        let drawn: Vec<AnyElement> = cards
            .iter()
            .take(count)
            .enumerate()
            .map(|(ix, card)| self.card(name, ix, card, CARD_W, cx))
            .collect();
        let strip = div().absolute().top_0().flex().gap(px(GAP)).children(drawn);
        let strip = if crate::ui::motion::interface_animations_off() || slide.step == 0 {
            strip.left(px(-to)).into_any_element()
        } else {
            strip
                .with_animation(
                    SharedString::from(format!("{name}-slide-{}", slide.step)),
                    Animation::new(Duration::from_millis(SLIDE_MS)),
                    move |strip, t| {
                        let t = 1. - (1. - t).powi(3);
                        strip.left(px(-(slide.from + (to - slide.from) * t)))
                    },
                )
                .into_any_element()
        };
        let look = self.music_theme(cx);
        let theme = &*look;
        // Over the covers: a surface nothing shines through.
        let raised = cx.theme().popover.blend(theme.primary.opacity(0.12));
        let arrow = |left: bool| {
            let key = name.clone();
            let (fill, over) = (raised, raised.blend(theme.secondary_hover));
            let by = if left { -view * 0.75 } else { view * 0.75 };
            let button = div()
                .id(if left { "shelf-left" } else { "shelf-right" })
                .absolute()
                .top(px(INSET + (CARD_W - 2. * INSET) / 2. - 20.))
                .size(px(40.))
                .rounded_full()
                .bg(fill)
                .shadow(crate::ui::chrome::frames::card_shadow(theme))
                .hover(move |s| s.bg(over))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .role(Role::Button)
                .aria_label(if left {
                    tr(keys::CREATE_GROUP_BACK)
                } else {
                    tr(keys::RECENT_FREQUENT_ALL)
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.music.shelves.shift(&key, by, max, true) {
                        cx.notify();
                    }
                }))
                .child(
                    Icon::new(if left {
                        IconName::ChevronLeft
                    } else {
                        IconName::ChevronRight
                    })
                    .size(px(20.)),
                );
            if left {
                button.left(px(4.))
            } else {
                button.right(px(4.))
            }
        };
        let key = name.clone();
        div()
            .id(SharedString::from(format!("{name}-shelf")))
            .relative()
            .mx(px(SIDE))
            .h(px(CARD_H))
            .overflow_hidden()
            .on_scroll(cx.listener(move |this, event: &ScrollEvent, _, cx| {
                let delta = event.delta.pixel_delta(px(20.));
                if delta.x.abs() <= delta.y.abs() {
                    return;
                }
                cx.stop_propagation();
                if this
                    .music
                    .shelves
                    .shift(&key, -f32::from(delta.x), max, false)
                {
                    cx.notify();
                }
            }))
            .child(strip)
            .when(to > 0., |this| this.child(arrow(true)))
            .when(to < max, |this| this.child(arrow(false)))
            .into_any_element()
    }

    /// One line of an opened shelf; the list draws the lines it needs.
    pub(super) fn grid_line(
        &mut self,
        name: &SharedString,
        cards: &[Card],
        line: usize,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let view = width - 2. * SIDE;
        let across = columns(view, 180., 8);
        let cell = (view + GAP) / across as f32 - GAP;
        let drawn: Vec<AnyElement> = cards
            .iter()
            .enumerate()
            .skip(line * across)
            .take(across)
            .map(|(ix, card)| self.card(name, ix, card, cell, cx))
            .collect();
        div()
            .px(px(SIDE))
            .pb(px(GAP))
            .flex()
            .gap(px(GAP))
            .children(drawn)
            .into_any_element()
    }

    /// «Недавно»: eight at most, in up to four columns.
    pub(super) fn recent_grid(&mut self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let view = width - 2. * SIDE;
        let across = columns(view, 240., 4);
        // Whole points: a hair over the width would push the last one down.
        let cell = ((view + GAP) / across as f32 - GAP).floor();
        let recent: Vec<Recent> = self.music.library.recent.iter().take(8).cloned().collect();
        let tiles: Vec<AnyElement> = recent
            .into_iter()
            .enumerate()
            .map(|(ix, item)| self.recent_tile(ix, item, cell, cx))
            .collect();
        div()
            .px(px(SIDE))
            .flex()
            .flex_wrap()
            .gap(px(GAP))
            .children(tiles)
            .into_any_element()
    }

    fn recent_tile(
        &mut self,
        ix: usize,
        item: Recent,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (title, details, art, card) = match item {
            Recent::Track(track) => (
                track.title.clone(),
                track.artist.clone(),
                track.artwork.clone(),
                Card::Track(Rc::from([track]), 0),
            ),
            Recent::Album(album) => (
                album.title.clone(),
                album.artist.clone(),
                album.artwork.clone(),
                Card::Album(album),
            ),
        };
        let path = self.music_cover(&sized_artwork(&art, "t200x200"), cx);
        let now = matches!(&card, Card::Track(list, _)
            if list.first().is_some_and(|track| self.is_cloud_now(&track.id)));
        let look = self.music_theme(cx);
        let theme = &*look;
        let (open, play) = (card.clone(), card);
        let group = SharedString::from(format!("music-recent-{ix}"));
        div()
            .id(group.clone())
            .group(group.clone())
            .w(px(width))
            .h(px(64.))
            .rounded(px(16.))
            .bg(theme.popover)
            .flex()
            .items_center()
            .gap(px(12.))
            .pl(px(10.))
            .pr(px(16.))
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(title.clone())
            .pressable(theme)
            .on_click(cx.listener(move |this, _, _, cx| this.open_card(&open, cx)))
            .child(covers::cover_box(path.as_deref(), 44., 8., theme))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(14.))
                            .line_height(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(crate::ui::bidi_line::name_line(title)),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .text_color(theme.muted_foreground)
                            .child(crate::ui::bidi_line::one_line_plain(details)),
                    ),
            )
            .child(
                div()
                    .id("play")
                    .rounded_full()
                    .role(Role::Button)
                    .aria_label(tr(keys::Q_AV_PLAY))
                    .when(!now, |mark| {
                        mark.opacity(0.).group_hover(group, |s| s.opacity(1.))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.play_card(&play, cx);
                    }))
                    .child(self.play_mark(now, 38., theme)),
            )
            .into_any_element()
    }
}
