//! The frame of the player: the tabs, the page under them, the queue's
//! column and the bar at the bottom (`FullscreenPlayer::computeLayout`).
use super::Side;
use super::pages::Row;
use super::*;
use crate::ui::dismiss_layer::DismissLayer;
use crate::ui::message_media::{AudioScrubber, ScrubberFace};
use crate::ui::playback_state::SeekSite;
use crate::ui::surface_reveal;
use gpui_base::A11yDisabledExt as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder as _;
use qiro::playlist::{OrderMode, RepeatMode, Step};
use qiro::voice::format_voice_duration;

const GAP: f32 = 12.;
const PAD: f32 = 16.;
/// `kBarHeight`, `kBarMaxWidth`.
const BAR_H: f32 = 108.;
const BAR_MAX_W: f32 = 1040.;
/// A page's list is never wider (`kListMaxWidth`).
const LIST_MAX_W: f32 = 1000.;

/// Where the parts stand in a window `width` wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Layout {
    pub(super) margin: f32,
    /// The five tabs in two rows.
    pub(super) two_rows: bool,
    pub(super) queue: f32,
    /// The page's width beside an open queue, `side` of it shown.
    pub(super) content: f32,
}

pub(super) fn layout(width: f32, side: f32) -> Layout {
    let margin = if width < 560. { 8. } else { 16. };
    let queue = (width / 4.)
        .clamp(280., 360.)
        .min(((width - 3. * margin) / 2.).max(0.));
    Layout {
        margin,
        two_rows: width < 720.,
        queue,
        content: (width - 2. * margin - (queue + GAP) * side).max(0.),
    }
}

/// A glyph on a round button.
pub(super) fn round_button(
    id: &'static str,
    icon: IconName,
    side: f32,
    glyph: f32,
    label: &'static str,
    on: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let over = theme.secondary_hover;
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
        .aria_label(label)
        .hover(move |s| s.bg(over))
        .child(Icon::new(icon).size(px(glyph)).text_color(if on {
            theme.primary
        } else {
            theme.foreground
        }))
}

impl QiroApp {
    /// The player over the window, while it is open or fading.
    pub(in crate::ui) fn music_overlay(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let state = self.music.is_open().then_some(());
        let now = surface_reveal::now();
        let animate = surface_reveal::animate(cx);
        let presence = &mut self.frame.surfaces.music;
        let drawn = presence.follow(state, 0, animate, now);
        if presence.moving(now) {
            self.request_app_tick(60, cx);
        }
        let shown = drawn?.shown;
        Some(self.music_overlay_body(shown, window, cx))
    }

    /// `music_overlay` past its cheap check (docs/decisions/
    /// main-thread-stack.md).
    #[inline(never)]
    fn music_overlay_body(
        &mut self,
        shown: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let now = surface_reveal::now();
        let animate = surface_reveal::animate(cx);
        let side = (self.music.side != Side::Closed).then_some(self.music.side);
        let presence = &mut self.frame.surfaces.music_queue;
        let queue = presence.follow(side, 0, animate, now);
        let moving = presence.moving(now);
        let playing = self.music_playing(cx);
        let presence = &mut self.frame.surfaces.music_bar;
        let bar = presence.follow(playing, 0, animate, now);
        let playing = bar.as_ref().map(|drawn| drawn.value.clone());
        let sliding = presence.moving(now);
        let turning = self.follow_music_colors(playing.as_ref(), animate, now, cx);
        if moving || sliding || turning {
            self.request_app_tick(60, cx);
        }
        // The background lives while the music does.
        let alive = animate && self.is_playing();
        if alive {
            self.request_app_tick(30, cx);
        }
        let drift = self.music.tints.drift(alive, now);
        let queue_shown = queue.as_ref().map_or(0., |drawn| drawn.shown);
        let size = window.viewport_size();
        let title_bar = cx.theme().title_bar_height;
        let frame = layout(size.width.into(), queue_shown);
        let nav_h = if frame.two_rows { 80. } else { 40. };
        let top = frame.margin + nav_h + GAP;
        // The page gives way to the bar at once; only the bar moves.
        let bar_there = bar.as_ref().is_some_and(|drawn| drawn.target > 0.);
        let below = GAP + if bar_there { frame.margin + BAR_H } else { 0. };
        let area = f32::from(size.height - title_bar) - top - below;

        let header = self.music_header(frame, nav_h, cx);
        let page = if self.music.place.page == Page::Tab(Tab::Now) {
            self.now_page(playing, frame.content, area, cx)
        } else {
            self.music_list(frame.content, cx)
        };
        let queue = queue.map(|drawn| {
            div()
                .absolute()
                .top(px(top))
                .bottom(px(below))
                .w(px(frame.queue))
                .right(px(
                    frame.margin - (frame.queue + frame.margin) * (1. - drawn.shown)
                ))
                .child(self.queue_panel(drawn.value, None, cx))
        });
        let bar = bar.map(|drawn| {
            let width = frame.content.min(BAR_MAX_W);
            div()
                .absolute()
                .left(px(frame.margin + (frame.content - width) / 2.))
                .w(px(width))
                .h(px(BAR_H))
                .bottom(px(
                    frame.margin - (frame.margin + BAR_H) * (1. - drawn.shown)
                ))
                .child(self.music_bar(&drawn.value, width, cx))
        });
        let naming = self.music_name_card(cx);
        let look = self.music_theme(cx);
        let theme = &*look;
        div()
            .id("music-overlay")
            .occlude()
            .absolute()
            .top(title_bar)
            .left_0()
            .right_0()
            .bottom_0()
            .overflow_hidden()
            .bg(theme.background)
            .text_color(theme.foreground)
            .opacity(shown)
            .role(Role::Group)
            .aria_label(tr(keys::Q_AV_NOW_PLAYING))
            .child(aura::aura(
                palette::spots(self.music_colors(), theme.is_dark()),
                drift,
            ))
            .child(header)
            .child(
                div()
                    .absolute()
                    .top(px(top))
                    .bottom(px(below))
                    .left(px(frame.margin))
                    .w(px(frame.content))
                    .flex()
                    .flex_col()
                    .child(page),
            )
            .children(queue)
            .children(bar)
            .children(naming)
            .into_any_element()
    }

    fn music_header(&mut self, frame: Layout, nav_h: f32, cx: &mut Context<Self>) -> AnyElement {
        let page = &self.music.place.page;
        let current = match page {
            Page::Tab(tab) => Some(*tab),
            _ => None,
        };
        let back = self.music.has_back();
        let look = self.music_theme(cx);
        let theme = &*look;
        let tab = |tab: Tab| {
            let on = current == Some(tab);
            div()
                .id(tab.label())
                .flex_1()
                .min_w_0()
                .h(px(32.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(15.))
                .line_height(px(20.))
                .cursor_pointer()
                .role(Role::Tab)
                .aria_label(tab.label())
                .when(on, |pill| {
                    pill.bg(theme.primary).text_color(theme.primary_foreground)
                })
                .when(!on, |pill| {
                    let over = theme.secondary_hover;
                    pill.hover(move |s| s.bg(over))
                })
                .on_click(
                    cx.listener(move |this, _, window, cx| this.show_music_tab(tab, window, cx)),
                )
                .child(div().truncate().child(tab.label()))
        };
        let rows: Vec<&[Tab]> = if frame.two_rows {
            Tab::ALL.chunks(3).collect()
        } else {
            vec![&Tab::ALL]
        };
        let nav = div()
            .flex_1()
            .min_w_0()
            .max_w(px(900.))
            .h(px(nav_h))
            .p(px(4.))
            .rounded(px(20.))
            .bg(theme.secondary)
            .flex()
            .flex_col()
            .justify_between()
            .children(rows.into_iter().map(|row| {
                div()
                    .flex()
                    .gap(px(4.))
                    .children(row.iter().map(|t| tab(*t)))
            }));
        div()
            .absolute()
            .top(px(frame.margin))
            .left(px(frame.margin))
            .right(px(frame.margin))
            .flex()
            .items_start()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .min_w(px(44.))
                    .flex_none()
                    .h(px(40.))
                    .when(back, |slot| {
                        let over = theme.secondary_hover;
                        slot.child(
                            div()
                                .id("music-back")
                                .w(px(96.))
                                .h(px(40.))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap(px(4.))
                                .text_size(px(15.))
                                .cursor_pointer()
                                .role(Role::Button)
                                .aria_label(tr(keys::CREATE_GROUP_BACK))
                                .hover(move |s| s.bg(over))
                                .on_click(cx.listener(|this, _, _, cx| this.music_back(cx)))
                                .child(Icon::new(IconName::ChevronLeft).size(px(18.)))
                                .child(tr(keys::CREATE_GROUP_BACK)),
                        )
                    }),
            )
            .child(nav)
            .child(
                div().h(px(40.)).flex_none().flex().items_center().child(
                    round_button(
                        "music-collapse",
                        IconName::ChevronDown,
                        44.,
                        22.,
                        tr(keys::Q_MUSIC_COLLAPSE),
                        false,
                        theme,
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.close_music(window, cx))),
                ),
            )
            .into_any_element()
    }

    /// Every page but «Сейчас играет»: a list, with the search over it.
    fn music_list(&mut self, content: f32, cx: &mut Context<Self>) -> AnyElement {
        let width = content.min(LIST_MAX_W);
        let search = (self.music.place.page == Page::Tab(Tab::Search))
            .then(|| self.music_search_head(width, cx));
        let blank = search.is_some() && !self.music.rows.iter().any(|r| !matches!(r, Row::Room(_)));
        let weak = cx.entity().downgrade();
        let rows = list(self.music.list.clone(), move |ix, _, cx| {
            weak.update(cx, |this, cx| this.music_row(ix, width, cx))
                .unwrap_or_else(|_| div().into_any_element())
        })
        .size_full();
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .children(search)
            .child(if blank {
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .px(px(24.))
                    .text_size(px(14.))
                    .text_color(self.music_theme(cx).muted_foreground)
                    .child(tr(keys::Q_MUSIC_SEARCH_EMPTY))
            } else {
                div().flex_1().min_h_0().w(px(width)).child(rows)
            })
            .into_any_element()
    }

    /// The field, «SoundCloud / Из чатов» and the kinds
    /// (`layoutCatalogHeader`).
    fn music_search_head(&mut self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let source = self.music.search.source;
        let beside = width >= 720.;
        let look = self.music_theme(cx);
        let theme = &*look;
        let field = div()
            .h(px(52.))
            .flex_1()
            .min_w_0()
            .rounded(px(26.))
            .bg(theme.popover)
            .flex()
            .items_center()
            .pl(px(18.))
            .pr(px(8.))
            .gap(px(8.))
            .child(
                Icon::new(IconName::Search)
                    .size(px(20.))
                    .flex_none()
                    .text_color(theme.muted_foreground),
            )
            .child(
                Input::new(&self.music.search_input)
                    .appearance(false)
                    .cleanable(true)
                    .text_size(px(15.)),
            );
        let half = |of: Source, label: &'static str| {
            let on = source == of;
            div()
                .id(label)
                .flex_1()
                .h(px(32.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(14.))
                .cursor_pointer()
                .role(Role::Tab)
                .when(on, |s| {
                    s.bg(theme.primary).text_color(theme.primary_foreground)
                })
                .on_click(
                    cx.listener(move |this, _, window, cx| this.set_music_source(of, window, cx)),
                )
                .child(label)
        };
        let switch = div()
            .w(px(240.))
            .h(px(40.))
            .p(px(4.))
            .flex_none()
            .rounded_full()
            .bg(theme.secondary)
            .flex()
            .child(half(Source::Cloud, "SoundCloud"))
            .child(half(Source::Chats, tr(keys::Q_MUSIC_FROM_CHATS)));
        let known = &self.music.search.kinds;
        let kinds = [
            (Category::All, tr(keys::Q_MUSIC_ALL)),
            (Category::Tracks, tr(keys::Q_MUSIC_TRACKS)),
            (Category::Albums, tr(keys::Q_MUSIC_ALBUMS)),
            (Category::Artists, tr(keys::Q_MUSIC_ARTISTS)),
            (Category::Playlists, tr(keys::Q_MUSIC_PLAYLISTS)),
        ];
        let picked = self.music.search.category;
        // Only what the search found has a chip; before it told, a picked
        // kind stands among all of them.
        let kinds: Vec<_> = kinds
            .into_iter()
            .filter(|(kind, _)| {
                *kind == Category::All
                    || *kind == picked
                    || known.contains(kind)
                    || (known.is_empty() && picked != Category::All)
            })
            .collect();
        let chips = (source == Source::Cloud
            && kinds.len() > 1
            && !matches!(self.music.search.found, Fetch::Idle))
        .then(|| {
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .children(kinds.into_iter().map(|(kind, label)| {
                    cards::chip(label, picked == kind, theme).on_click(cx.listener(
                        move |this, _, window, cx| this.set_music_category(kind, window, cx),
                    ))
                }))
        });
        div()
            .w(px(width))
            .flex_none()
            .px(px(20.))
            .pt(px(8.))
            .pb(px(8.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .when(!beside, |row| row.flex_col().items_stretch())
                    .when(beside, |row| row.items_center())
                    .gap(px(12.))
                    .child(field)
                    .child(switch),
            )
            .children(chips)
            .children((source == Source::Chats).then(|| self.music_source_chip(cx)))
            .into_any_element()
    }

    /// A playlist's name over everything, while it is typed.
    fn music_name_card(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let title = match &self.music.naming {
            rows::Naming::Idle => None,
            rows::Naming::New(_) => Some(tr(keys::Q_MUSIC_CREATE_PLAYLIST)),
            rows::Naming::Rename(_) => Some(tr(keys::Q_MUSIC_RENAME)),
        };
        let now = surface_reveal::now();
        let animate = surface_reveal::animate(cx);
        let presence = &mut self.frame.surfaces.music_name;
        let drawn = presence.follow(title, 0, animate, now);
        if presence.moving(now) {
            self.request_app_tick(60, cx);
        }
        let surface_reveal::Drawn {
            value: title,
            shown,
            ..
        } = drawn?;
        let theme = cx.theme();
        Some(
            DismissLayer::new(
                "music-name",
                cx.listener(|this, _, _, cx| this.drop_playlist_name(cx)),
            )
            .layer(|root| {
                root.opacity(shown)
                    .bg(theme.overlay)
                    .flex()
                    .items_center()
                    .justify_center()
            })
            .content(
                div()
                    .id("music-name-card")
                    .relative()
                    .top(px(12. * (1. - shown)))
                    .w(px(360.))
                    .max_w_full()
                    .p(px(24.))
                    .rounded(px(28.))
                    .bg(theme.popover)
                    .shadow(crate::ui::chrome::frames::card_shadow(theme))
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .line_height(px(26.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .h(px(44.))
                            .px(px(8.))
                            .rounded(px(14.))
                            .bg(theme.secondary)
                            .flex()
                            .items_center()
                            .child(Input::new(&self.music.name_input).appearance(false)),
                    )
                    .child(crate::ui::shell::box_buttons(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .child(
                                Button::new("music-name-cancel")
                                    .ghost()
                                    .rounded(px(20.))
                                    .h(px(40.))
                                    .label(tr(keys::CANCEL))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.drop_playlist_name(cx);
                                    })),
                            )
                            .child(
                                rows::pill_button(
                                    "music-name-save",
                                    tr(keys::SETTINGS_SAVE),
                                    112.,
                                    theme,
                                )
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.finish_playlist_name(cx)),
                                ),
                            ),
                    )),
            )
            .into_any_element(),
        )
    }

    fn drop_playlist_name(&mut self, cx: &mut Context<Self>) {
        self.music.naming = rows::Naming::Idle;
        cx.notify();
    }

    /// The bar's volume, made anew when the volume moved elsewhere.
    fn music_volume_slider(&mut self, cx: &mut Context<Self>) -> Entity<SliderState> {
        let volume = self.players.volume();
        if let Some(slider) = &self.music.volume
            && (slider.read(cx).value().end() - volume).abs() < 0.005
        {
            return slider.clone();
        }
        let slider = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(1.)
                .step(0.01)
                .default_value(volume)
                .label(tr(keys::Q_AV_VOLUME_2))
        });
        // window-scope: the volume is the screen's; every window's player takes it.
        cx.subscribe(&slider, |this, _, event: &SliderEvent, cx| {
            let (SliderEvent::Change(value) | SliderEvent::Release(value)) = event;
            this.set_playback_volume(value.end(), cx);
        })
        .detach();
        self.music.volume = Some(slider.clone());
        slider
    }

    /// The bar with what plays (`PlaybackBar`).
    fn music_bar(
        &mut self,
        playing: &now::Playing,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let compact = width < 900.;
        let ultra = width < 560.;
        let on_now = self.music.place.page == Page::Tab(Tab::Now);
        let slider = self.player_bar_slider(cx);
        let duration = self.playback.track_duration().unwrap_or(0.);
        let elapsed = self
            .playback
            .scrub()
            .preview()
            .or_else(|| self.active_position_secs())
            .unwrap_or(0.);
        let progress = if duration > 0. {
            (elapsed / duration).clamp(0., 1.) as f32
        } else {
            0.
        };
        let hover = self
            .playback
            .seek_hover()
            .filter(|hover| hover.site == SeekSite::PlayerBar)
            .map(|hover| hover.at);
        let dragging = self.playback.scrub().is_dragging();
        let (can_previous, can_next) = self.playlist_can_move();
        let (repeat, order) = (self.playback.player.repeat, self.playback.player.order);
        let volume = self.music_volume_slider(cx);
        let muted = self.players.volume.is_muted();
        let going = self.is_playing();
        let like = playing
            .track
            .as_ref()
            .map(|track| self.heart_button("music-bar-like", track, 44., 22., cx));
        // The line's widest, less the times beside it and what a narrow bar
        // gives to the sides.
        let line = (width - if compact { 260. } else { 700. }).clamp(80., 464.);
        let marks = self.comment_marks(playing.track.as_ref(), duration, line, cx);
        let look = self.music_theme(cx);
        let theme = &*look;
        let play = div()
            .id("music-bar-play")
            .size(px(44.))
            .flex_none()
            .rounded_full()
            .bg(theme.primary)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(if going {
                tr(keys::MAC_MENU_PLAYER_PAUSE)
            } else {
                tr(keys::Q_AV_PLAY)
            })
            .hover({
                let over = theme.primary_hover;
                move |s| s.bg(over)
            })
            .on_click(cx.listener(|this, _, _, cx| this.toggle_active_playback(cx)))
            .child(if playing.loading {
                rows::spinner(22., theme.primary_foreground)
            } else {
                Icon::new(if going {
                    IconName::Pause
                } else {
                    IconName::Play
                })
                .size(px(22.))
                .text_color(theme.primary_foreground)
                .into_any_element()
            });
        let transport = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(if ultra { 2. } else { 12. }))
            .when(!ultra, |row| {
                row.child(
                    round_button(
                        "music-bar-order",
                        IconName::Shuffle,
                        36.,
                        18.,
                        match order {
                            OrderMode::InOrder => tr(keys::Q_AV_ORDER_IN_ORDER),
                            OrderMode::Reverse => tr(keys::Q_AV_ORDER_NEWEST_FIRST),
                            OrderMode::Shuffle => tr(keys::Q_AV_ORDER_SHUFFLE),
                        },
                        order != OrderMode::InOrder,
                        theme,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.cycle_play_order(cx);
                    })),
                )
            })
            .child(
                round_button(
                    "music-bar-prev",
                    IconName::SkipBack,
                    40.,
                    20.,
                    tr(keys::Q_AV_PREVIOUS_TRACK),
                    false,
                    theme,
                )
                .when(!can_previous, |b| b.opacity(0.3))
                .on_click(cx.listener(|this, _, _, cx| this.player_step(Step::Previous, cx)))
                .a11y_disabled(!can_previous),
            )
            .child(play)
            .child(
                round_button(
                    "music-bar-next",
                    IconName::SkipForward,
                    40.,
                    20.,
                    tr(keys::Q_AV_NEXT_TRACK),
                    false,
                    theme,
                )
                .when(!can_next, |b| b.opacity(0.3))
                .on_click(cx.listener(|this, _, _, cx| this.player_step(Step::Next, cx)))
                .a11y_disabled(!can_next),
            )
            .when(!ultra, |row| {
                row.child(
                    round_button(
                        "music-bar-repeat",
                        if repeat == RepeatMode::One {
                            IconName::Repeat1
                        } else {
                            IconName::Repeat
                        },
                        36.,
                        18.,
                        match repeat {
                            RepeatMode::Off => tr(keys::Q_AV_REPEAT_OFF),
                            RepeatMode::One => tr(keys::Q_AV_REPEAT_THIS_TRACK),
                            RepeatMode::All => tr(keys::Q_AV_REPEAT_ALL_TRACKS),
                        },
                        repeat != RepeatMode::Off,
                        theme,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.playback.player.repeat = this.playback.player.repeat.cycled();
                        cx.notify();
                    })),
                )
            });
        let time = |secs: f64| {
            div()
                .w(px(44.))
                .flex_none()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(theme.muted_foreground)
                .child(format_voice_duration(secs as i32))
        };
        let seek = div()
            .w_full()
            .max_w(px(568.))
            .h(px(20.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(time(elapsed).text_right())
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .child(
                        AudioScrubber::new(
                            "music-bar-seek",
                            &slider,
                            ScrubberFace::Line,
                            theme.primary,
                            QiroApp::seek_hover_handler(SeekSite::PlayerBar, cx),
                        )
                        .progress(progress)
                        .hover(hover)
                        .dragging(dragging),
                    )
                    .children(marks),
            )
            .child(time(duration));
        // On its own page a narrow bar has nothing to say of the track.
        let info = (!ultra && !(compact && on_now)).then(|| {
            let name = playing.title.clone();
            div()
                .when(!compact, |s| s.w(px((width * 0.3).clamp(280., 380.))))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(16.))
                .when(!on_now, |row| {
                    row.child(
                        div()
                            .id("music-bar-cover")
                            .rounded(px(18.))
                            .cursor_pointer()
                            .role(Role::Button)
                            .aria_label(tr(keys::Q_MUSIC_NOW))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.show_music_tab(Tab::Now, window, cx);
                            }))
                            .child(covers::cover_box(playing.cover.as_deref(), 72., 18., theme)),
                    )
                })
                .when(!compact, |row| {
                    row.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(16.))
                                    .line_height(px(24.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(crate::ui::bidi_line::name_line(name)),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(14.))
                                    .line_height(px(20.))
                                    .text_color(theme.muted_foreground)
                                    .child(crate::ui::bidi_line::one_line_plain(
                                        playing.artist.clone(),
                                    )),
                            ),
                    )
                })
        });
        let queue_open = self.music.side != Side::Closed;
        let tools = div() // square: the fill is the volume track's, which the kit rounds.
            .flex_none()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(4.))
            .when(!compact, |s| s.w(px((width * 0.3).clamp(280., 380.))))
            .children(like)
            .child(
                round_button(
                    "music-bar-queue",
                    IconName::ListMusic,
                    44.,
                    22.,
                    tr(keys::Q_MUSIC_QUEUE),
                    queue_open,
                    theme,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.music.side = if this.music.side == Side::Closed {
                        Side::Queue
                    } else {
                        Side::Closed
                    };
                    cx.notify();
                })),
            )
            .when(!compact, |row| {
                row.child(
                    round_button(
                        "music-bar-mute",
                        if muted {
                            IconName::VolumeX
                        } else {
                            IconName::Volume2
                        },
                        36.,
                        20.,
                        if muted {
                            tr(keys::Q_AV_UNMUTE)
                        } else {
                            tr(keys::GROUP_CALL_CONTEXT_MUTE)
                        },
                        false,
                        theme,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_playback_mute(cx))),
                )
                .child(
                    div()
                        .w(px(100.))
                        .child(Slider::new(&volume).bg(theme.primary)),
                )
            });
        // `kBarSurface`: the window's colour a little towards the music's.
        let surface = theme.background.blend(theme.primary.opacity(0.12));
        div()
            .size_full()
            .rounded(px(40.))
            .bg(surface)
            .shadow(crate::ui::chrome::frames::card_shadow(theme))
            .px(px(18.))
            .flex()
            .items_center()
            .gap(px(PAD))
            .children(info)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.))
                    .child(transport)
                    .child(seek),
            )
            .child(tools)
            .into_any_element()
    }
}
