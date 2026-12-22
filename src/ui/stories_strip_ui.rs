//! The stories strip at the top of the chat list and its collapsed stack
//! (tdesktop `Dialogs::Stories::List`). Metrics and the scroll mapping are
//! in `qiro::stories_strip`.
//!
//! The strip is the first item of the chat list's virtual list, so it
//! scrolls away with the rows; the collapse is a pure function of the
//! list's scroll offset (no timer). As it leaves, a compact stack of up
//! to three small avatars fades in beside the search field; tapping it
//! scrolls back to the top, which expands the strip again.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::chat_row::chat_avatar;
use super::pressable::PressableDiv;
use gpui_base::ScrollBounceDisplacement;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, tr_with};
use qiro::local_path::sandboxed_display_path;
use qiro::stories_pull::StripPull;
use qiro::stories_strip as metrics;
use qiro::stories_strip::{Axis, AxisLock};
use qiro::story_ring::StoryRing;
use qiro::story_tray_walk::story_to_open;
use qiro::story_viewer::StoryOpenScope;
use std::cell::Cell;
use std::rc::Rc;

/// One entry of the strip: a poster with active stories.
#[derive(Clone)]
pub(super) struct StoryTile {
    pub chat_id: i64,
    pub title: String,
    pub photo: Option<std::path::PathBuf>,
    pub ring: Option<StoryRing>,
    /// tdesktop `toOpen`; `None` for a poster with no active story.
    pub open_story: Option<i32>,
    /// The user's own stories (or the "My Story" placeholder): first in
    /// the strip, with the "+" badge.
    pub own: bool,
}

/// Cache key for the tile list: rebuilt only when the session changed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct StoryTilesKey {
    revision: u64,
    demo: bool,
}

/// Sideways scroll state of the expanded strip.
#[derive(Default)]
pub(super) struct StoryStripState {
    pub tiles: Vec<StoryTile>,
    pub tiles_key: Option<StoryTilesKey>,
    /// Sideways offset of the expanded cells, px.
    pub scroll: f32,
    pub axis: AxisLock,
    /// Whether the strip is a row of the chat list, and its slide-in
    /// (`qiro::stories_pull`).
    pub pull: StripPull,
    /// What the chat list's bounce reports each frame: how far the list is
    /// pulled past its edge, and whether a finger holds it.
    pub bounce: Rc<Cell<ScrollBounceDisplacement>>,
    /// The list context the strip was last settled for.
    pub context: Option<super::stories_pull_ui::PullContext>,
}

impl QiroApp {
    /// Rebuild the tile list when the session changed (every render would
    /// clone every title).
    pub(super) fn refresh_story_tiles(&mut self) {
        let key = self.session().map(|s| StoryTilesKey {
            revision: s.revision,
            demo: self.demo_session.is_some(),
        });
        if key.is_some() && key == self.stories.strip.tiles_key {
            return;
        }
        self.stories.strip.tiles_key = key;
        let roots = self.media_display_roots();
        let Some(session) = self.session() else {
            self.stories.strip.tiles = Vec::new();
            return;
        };
        let me = session.my_user_id;
        let tile = |chat_id: i64, own: bool| {
            let entry = session.stories.tray.get(&chat_id);
            StoryTile {
                chat_id,
                title: if own {
                    tr(keys::STORY_MY_STORY).to_string()
                } else {
                    session
                        .chats
                        .get(&chat_id)
                        .map(|chat| chat.title.clone())
                        .unwrap_or_else(|| {
                            tr_with(keys::Q_MEDIA_CHAT_2, &[("chat_id", &chat_id.to_string())])
                        })
                },
                photo: if own {
                    session.user_photo_path(chat_id)
                } else {
                    session.chat_photo_path(ChatId(chat_id))
                }
                .and_then(|path| sandboxed_display_path(path, &roots)),
                ring: entry.and_then(StoryRing::from_active),
                open_story: entry.and_then(story_to_open),
                own,
            }
        };
        let mut tiles: Vec<StoryTile> = session
            .ordered_story_tray()
            .into_iter()
            .filter(|entry| Some(entry.chat_id) != me)
            .map(|entry| tile(entry.chat_id, false))
            .collect();
        // tdesktop `placeMyStoryFirst`: the user's own come first, and a
        // strip with others' stories keeps a "My Story" place to post from.
        let mine = me.filter(|me| {
            session.stories.tray.get(me).is_some_and(|entry| {
                entry.list == Some(qiro::telegram::envelope::StoryListView::Main)
            }) || !tiles.is_empty()
        });
        if let Some(me) = mine {
            tiles.insert(0, tile(me, true));
        }
        self.stories.strip.tiles = tiles;
    }

    /// Pixel width of the strip (the chat list inside the sidebar's
    /// horizontal padding and border).
    fn story_strip_width(&self) -> f32 {
        (f32::from(self.list_width()) - 25.).max(120.)
    }

    /// How far the chat list is scrolled down, px.
    pub(super) fn chat_list_scroll_top(&self) -> f32 {
        -f32::from(self.chat_list.scroll.offset().y)
    }

    /// The first list item: tdesktop's expanded strip, a row of 42 px
    /// avatars with names (`dialogsStoriesFull`). The "+" tile that opens
    /// the story composer comes first.
    pub(super) fn story_strip_element(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if self.settle_story_uploads(cx) {
            self.request_animation_tick(60, cx);
        }
        let width = self.story_strip_width();
        let count = self.stories.strip.tiles.len();
        let max = metrics::max_scroll(width, count);
        self.stories.strip.scroll = self.stories.strip.scroll.clamp(0., max);
        let scroll = self.stories.strip.scroll;
        let (first, pitch) = metrics::expanded_layout(width, count);
        let muted = cx.theme().muted_foreground;
        let name = |label: String| {
            div()
                .mt(px(metrics::FULL_NAME_TOP
                    - metrics::FULL_PHOTO_TOP
                    - metrics::FULL_PHOTO))
                .w(px(metrics::CELL_WIDTH))
                .px_1()
                .text_center()
                .text_size(px(metrics::FULL_NAME_FONT))
                .truncate()
                .child(label)
        };
        let cell = |index: usize| {
            div()
                .absolute()
                .top_0()
                .left(px(first + pitch * index as f32 - scroll))
                .w(px(metrics::CELL_WIDTH))
                .h(px(metrics::FULL_HEIGHT))
                .pt(px(metrics::FULL_PHOTO_TOP))
                .flex()
                .flex_col()
                .items_center()
                .cursor_pointer()
        };
        let visible = |index: usize| {
            let left = first + pitch * index as f32 - scroll;
            left + metrics::CELL_WIDTH > 0. && left < width
        };
        let mut strip = div()
            .id("story-tray")
            .relative()
            .w_full()
            .h(px(metrics::FULL_HEIGHT))
            .overflow_hidden()
            .on_scroll(cx.listener(move |this, event: &ScrollEvent, _, cx| {
                this.story_strip_wheel(event, max, cx);
            }))
            // A gesture the pointer left is over: no axis stays decided.
            .on_hover(cx.listener(|this, hovered: &bool, _, _| {
                if !*hovered {
                    this.stories.strip.axis.end();
                }
            }));
        let tiles = self.stories.strip.tiles.clone();
        for (index, tile) in tiles.iter().enumerate() {
            if !visible(index) {
                continue;
            }
            let chat_id = tile.chat_id;
            let open_story = tile.open_story;
            let own = tile.own;
            let title = tile.title.clone();
            let photo = tile.photo.clone();
            let face =
                move |size: f32| chat_avatar(&title, photo.as_deref(), size).into_any_element();
            let avatar = match (self.upload_ring_of(ChatId(chat_id)), tile.ring) {
                (Some(frame), _) => super::story_ring::with_upload_ring(
                    face,
                    frame,
                    metrics::FULL_PHOTO,
                    cx.theme().danger,
                ),
                (None, Some(ring)) => {
                    super::story_ring::with_story_ring(face, ring, metrics::FULL_PHOTO, muted)
                }
                (None, None) => face(metrics::FULL_PHOTO),
            };
            let avatar = self.story_tile_avatar(chat_id, own, avatar, cx);
            let title = tile.title.clone();
            strip = strip.child(
                cell(index)
                    .id(("story-tray-item", chat_id as u64))
                    .role(gpui_kit::Role::Button)
                    .aria_label(tr_with(
                        keys::Q_MEDIA_OPEN_STORIES_FOR,
                        &[("title", &title.to_string())],
                    ))
                    .tab_index(0)
                    .pressable(cx.theme())
                    .child(avatar)
                    .child(name(title))
                    .when(own, |this| {
                        this.drag_over::<ExternalPaths>(|style, _, _, _| style.opacity(0.7))
                            .on_drop(cx.listener(move |this, paths: &ExternalPaths, window, cx| {
                                let paths = paths.paths().to_vec();
                                this.start_new_story(ChatId(chat_id), Some(paths), window, cx);
                            }))
                    })
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            this.open_story_menu(chat_id, event.position, cx);
                        }),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| match open_story {
                        Some(story) => {
                            this.open_story_viewer(ChatId(chat_id), story, StoryOpenScope::Tray, cx)
                        }
                        // tdesktop `canAddFirstStory`: your own place with
                        // no story posts one.
                        None if own => this.start_new_story(ChatId(chat_id), None, window, cx),
                        None => {}
                    })),
            );
        }
        strip.into_any_element()
    }

    /// Wheel over the strip: sideways motion scrolls the strip, vertical
    /// motion falls through to the chat list (`verticalScrollEvents`).
    /// The axis locks for a whole gesture.
    fn story_strip_wheel(&mut self, event: &ScrollEvent, max: f32, cx: &mut Context<Self>) {
        let (dx, dy) = match event.delta {
            ScrollDelta::Pixels(p) => (f32::from(p.x), f32::from(p.y)),
            ScrollDelta::Lines(l) => (l.x * 20., l.y * 20.),
        };
        let restart = event.touch_phase == TouchPhase::Started;
        let axis = self
            .stories
            .strip
            .axis
            .feed(restart, event.delta.precise(), dx, dy);
        if matches!(event.touch_phase, TouchPhase::Ended | TouchPhase::Cancelled) {
            self.stories.strip.axis.end();
        }
        if axis != Axis::Horizontal {
            return;
        }
        cx.stop_propagation();
        let next = (self.stories.strip.scroll - dx).clamp(0., max);
        if next != self.stories.strip.scroll {
            self.stories.strip.scroll = next;
            self.notify_sidebar(cx);
        }
    }

    /// The collapsed strip: up to two overlapping avatars beside the
    /// search field, fading in as the expanded strip scrolls away.
    /// `None` while expanded or with no stories. Width follows the
    /// opacity, so the search field gives way smoothly.
    pub(super) fn story_compact_stack(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let tiles = &self.stories.strip.tiles;
        if !self.story_strip_available() {
            return None;
        }
        let opacity = self.story_stack_opacity();
        if opacity <= 0.0 {
            return None;
        }
        let shown = metrics::compact_count(tiles.len());
        let width = metrics::compact_width(shown);
        let muted = cx.theme().muted_foreground;
        let mut stack = div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(metrics::SMALL_HEIGHT));
        for (i, tile) in tiles.iter().take(shown).enumerate() {
            let avatar = match tile.ring {
                Some(ring) => super::story_ring::with_story_ring(
                    |size| chat_avatar(&tile.title, tile.photo.as_deref(), size).into_any_element(),
                    ring,
                    metrics::SMALL_PHOTO,
                    muted,
                ),
                None => chat_avatar(&tile.title, tile.photo.as_deref(), metrics::SMALL_PHOTO)
                    .into_any_element(),
            };
            // Qiro: a tap on the stack unfolds the strip (the stack's own
            // click); it never jumps straight into a story.
            let chat_id = tile.chat_id;
            stack = stack.child(
                div()
                    .id(("story-compact-item", chat_id as u64))
                    .flex_none()
                    .size(px(metrics::SMALL_PHOTO))
                    .when(i > 0, |this| {
                        this.ml(px(metrics::SMALL_SHIFT - metrics::SMALL_PHOTO))
                    })
                    .child(avatar),
            );
        }
        Some(
            div()
                .id("story-compact")
                .role(gpui_kit::Role::Button)
                .aria_label(tr(keys::Q_MEDIA_SHOW_STORIES))
                .tab_index(0)
                .cursor_pointer()
                .flex_none()
                .overflow_hidden()
                .w(px((width + 4.) * opacity))
                .opacity(opacity)
                .child(stack)
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.expand_story_strip(cx)
                }))
                .into_any_element(),
        )
    }
}
