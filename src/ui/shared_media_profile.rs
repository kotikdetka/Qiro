//! The gallery's profile-style tabs (tdesktop `info/profile/tabs`): the
//! `profile-media-tabs-expanded` option, thumbnail grids for Stories and
//! Gifts, "load more", the profile's music button and the Playlist page.
#![deny(clippy::indexing_slicing)]

use super::accent;
use super::app::QiroApp;
use super::playlist_manage::PlaylistDrag;
use super::pressable::{PressableDiv, action_row};
use super::profile_panels::action_row::ProfilePeer;
use crate::ui::status_note::StatusNote;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::ids::MessageId;
use qiro::lang::{keys, tr};
use qiro::local_path::sandboxed_display_path;
use qiro::state::{
    SharedMediaAction, SharedMediaItem, SharedMediaTab, SharedMediaVisual, playlist_message_id,
    track_name,
};
use qiro::telegram::envelope::{ChatKind, MessageSender};

/// Tile side in the Stories grid (three per row in the panel).
const TILE: f32 = 96.;
/// Qiro's profile Gifts grid (`credits.style` `giftBoxGiftSmall`,
/// `giftBoxGiftRadius`, `giftBoxStickerSize`, `giftBoxUserpicSize`,
/// `giftBoxGiftSkip`, `giftBoxPadding`): three tiles stretched across.
const GIFT_TILE_H: f32 = 108.;
const GIFT_RADIUS: f32 = 16.;
const GIFT_STICKER: f32 = 80.;
const GIFT_USERPIC: f32 = 24.;
const GIFT_GAP: f32 = 12.;
const GIFT_PAD: f32 = 16.;
/// The ring around the cover avatar: six places, a 20 px gift
/// (`infoProfileTopBarGiftSize`) on a glow twice that.
const RING_SLOTS: usize = 6;
const RING_GIFT: f32 = 20.;
const GLOW: f32 = 40.;
/// The avatar (80) with 16 above and below.
const RING_H: f32 = 112.;
const RING_AVATAR: f32 = 80.;

/// One place of the ring: the fraction of the width it hangs from, the
/// shift from there, its centre's height and Qiro's delay value.
struct RingSlot {
    anchor: f32,
    dx: f32,
    y: f32,
    delay: f32,
}

/// Qiro's six places (`calculateGiftPosition`), the centre of the gift.
fn ring_slot(place: usize) -> RingSlot {
    let top = (RING_H - RING_AVATAR) / 2.;
    let mid = RING_H / 2.;
    let (aw, bottom) = (RING_AVATAR, top + RING_AVATAR);
    match place {
        0 => RingSlot {
            anchor: 0.25,
            dx: -15.,
            y: mid - 13.,
            delay: 1.6,
        },
        1 => RingSlot {
            anchor: 1. / 3.,
            dx: -4.,
            y: top - 4.,
            delay: 0.,
        },
        2 => RingSlot {
            anchor: 1. / 3.,
            dx: -9.,
            y: bottom - 16.,
            delay: 0.9,
        },
        3 => RingSlot {
            anchor: 0.5,
            dx: aw / 2. + 50.,
            y: mid - 13.,
            delay: 1.6,
        },
        4 => RingSlot {
            anchor: 0.5,
            dx: aw / 3. + 30.,
            y: top - 4.,
            delay: 0.9,
        },
        _ => RingSlot {
            anchor: 0.5,
            dx: aw / 3. + 40.,
            y: bottom - 13.,
            delay: 0.,
        },
    }
}

/// The six places shuffled in an order of the person's own (Qiro
/// shuffles on each open; a steady order keeps the profile from jumping
/// on every redraw).
fn ring_order(user_id: i64) -> [usize; RING_SLOTS] {
    let mut order = [0, 1, 2, 3, 4, 5];
    let mut seed = (user_id as u64) ^ 0x9e37_79b9_7f4a_7c15;
    for i in (1..RING_SLOTS).rev() {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        order.swap(i, ((seed >> 33) as usize) % (i + 1));
    }
    order
}

impl QiroApp {
    /// Bring the open gallery (or the next one) in line with the option.
    pub(super) fn apply_profile_media_tabs_option(&mut self, cx: &mut Context<Self>) {
        let split = self.chat_prefs.profile_media_tabs_expanded;
        if let Some(live) = self.live.as_mut() {
            let gallery = &mut live.driver.session.media.shared_media;
            if gallery.open() {
                if live.driver.set_shared_media_split(split).is_err() {
                    self.set_note(StatusNote::error(tr(keys::Q_OPS_COULD_NOT_LOAD_THAT_TAB)));
                }
            } else {
                gallery.media_split = split;
            }
        } else if let Some(session) = self.demo_session.as_mut() {
            let counts = session
                .media
                .shared_media
                .chat_id()
                .and_then(|id| session.media.chat_media_counts.get(&id.0))
                .cloned();
            session
                .media
                .shared_media
                .set_media_split(split, counts.as_ref());
        }
        cx.notify();
    }

    /// The next page of a gallery tab (live only).
    pub(super) fn load_more_shared_media_ui(
        &mut self,
        tab: SharedMediaTab,
        cx: &mut Context<Self>,
    ) {
        if let Some(live) = self.live.as_mut()
            && live.driver.fetch_more_shared_media(tab).is_err()
        {
            self.set_note(StatusNote::error(tr(keys::Q_OPS_COULD_NOT_LOAD_MORE)));
        }
        cx.notify();
    }

    /// A click on a gallery row or tile. Messages open the viewer or jump
    /// to the message; stories open the story viewer over the loaded
    /// stories; gifts open the received-gifts list of the chat.
    pub(super) fn activate_shared_media_item(
        &mut self,
        action: SharedMediaAction,
        message_id: MessageId,
        cx: &mut Context<Self>,
    ) {
        match action {
            SharedMediaAction::Message => {
                // Photos, videos and GIFs open the viewer over this list;
                // everything else jumps to the message.
                if !self.open_shared_media_viewer(message_id, cx) {
                    self.jump_to_shared_media_item_ui(message_id, cx);
                }
            }
            SharedMediaAction::Story(story_id) => self.open_shared_media_story(story_id, cx),
            SharedMediaAction::Gift => self.open_shared_media_gifts(cx),
        }
    }

    fn open_shared_media_story(&mut self, story_id: i32, cx: &mut Context<Self>) {
        let Some(session) = self.session() else {
            return;
        };
        let Some(chat_id) = session.media.shared_media.chat_id() else {
            return;
        };
        let Some(stories_tab) = session.media.shared_media.tab_at(SharedMediaTab::Stories) else {
            return;
        };
        let keys: Vec<(i64, i32)> = stories_tab
            .items
            .iter()
            .filter_map(|item| match item.action {
                SharedMediaAction::Story(id) => Some((chat_id.0, id)),
                _ => None,
            })
            .collect();
        let items = qiro::story_viewer::collect_found_story_items(&keys, &session.stories.stories);
        if let Some(index) = items.iter().position(|item| item.story_id == story_id) {
            self.begin_story_viewer(items, index, cx);
        } else {
            // Not fetched yet (or expired): ask for it; the open waits for
            // the answer and says so when the story could not be loaded.
            self.open_story_viewer(
                chat_id,
                story_id,
                qiro::story_viewer::StoryOpenScope::Single,
                cx,
            );
        }
    }

    fn open_shared_media_gifts(&mut self, cx: &mut Context<Self>) {
        let owner = self.session().and_then(|session| {
            let chat = session
                .chats
                .get(&session.media.shared_media.chat_id()?.0)?;
            match chat.kind {
                ChatKind::Private { user_id } if user_id.0 > 0 => {
                    Some(MessageSender::User { user_id: user_id.0 })
                }
                ChatKind::Supergroup {
                    is_channel: true, ..
                } => Some(MessageSender::Chat { chat_id: chat.id.0 }),
                _ => None,
            }
        });
        if let Some(owner) = owner {
            self.open_gifts(owner, cx);
        }
    }

    /// The Stories or Gifts tab as a grid of thumbnails (tdesktop shows
    /// both as grids).
    pub(super) fn shared_media_grid(
        &self,
        tab: SharedMediaTab,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(session) = self.session() else {
            return div().into_any_element();
        };
        let Some(state) = session.media.shared_media.tab_at(tab) else {
            return div().into_any_element();
        };
        let roots = self.media_display_roots();
        let mut grid = if tab == SharedMediaTab::Gifts {
            div()
                .grid()
                .grid_cols(3)
                .gap(px(GIFT_GAP))
                .px(px(GIFT_PAD))
                .pt(px(GIFT_PAD))
                .pb(px(24.))
        } else {
            div().flex().flex_wrap().gap_1().px_2().py_2()
        };
        for (index, item) in state.items.iter().enumerate() {
            let action = item.action;
            let tile = self
                .shared_media_tile(tab, index, item, &roots, cx)
                .id(("shared-media-tile", index as u64))
                .role(gpui_kit::Role::Button)
                .aria_label(item.label.clone())
                .tab_index(0)
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    // Qiro: a gift opens its own box, not the whole list.
                    if matches!(action, SharedMediaAction::Gift) {
                        this.open_profile_gift(index, cx);
                    } else {
                        this.activate_shared_media_item(action, MessageId(0), cx);
                    }
                }));
            grid = grid.child(tile);
        }
        let mut body = div()
            .id(("shared-media-items", tab.index() as u64))
            .flex_1()
            .overflow_y_scroll()
            .child(grid);
        let key = super::shared_media_grid_state::PageKey::of(
            session.media.shared_media.chat_id(),
            state,
        );
        if let Some(handle) = self.shared_media_grid.list_scroll(tab, key) {
            body = body.track_scroll(handle);
        }
        // The next page comes on its own near the end (`shared_media_more`);
        // the button stays only for a failed page.
        if state.loading_more() {
            body = body.child(super::scroll_load::loading_row(
                ("shared-media-loading", tab.index() as u64),
                cx,
            ));
        } else if state.more_error().is_some() || (self.live.is_none() && state.more_askable()) {
            body = body.child(self.shared_media_load_more(tab, cx));
        }
        body.on_scroll(super::scroll_load::watch_scroll(
            cx,
            Self::shared_media_more,
        ))
        .into_any_element()
    }

    fn shared_media_tile(
        &self,
        tab: SharedMediaTab,
        index: usize,
        item: &SharedMediaItem,
        roots: &[std::path::PathBuf],
        cx: &mut Context<Self>,
    ) -> Div {
        let files = &self.session().map(|s| &s.media.files);
        let base = div()
            .relative()
            .size(px(TILE))
            .flex_none()
            .rounded_lg()
            .clip_rounded();
        match &item.visual {
            SharedMediaVisual::Story {
                thumbs,
                width,
                height,
            } => {
                let path = thumbs.iter().find_map(|id| {
                    let file = files.and_then(|files| files.get(&id.0))?;
                    sandboxed_display_path(file.usable_path()?, roots)
                });
                let base = base.bg(cx.theme().secondary);
                match path {
                    Some(path) => base.child(
                        img(super::image_budget::sized_media(
                            &path,
                            (px(TILE), px(TILE)),
                            Some((*width, *height)),
                            super::image_budget::Fit::Cover,
                        ))
                        .size(px(TILE))
                        .object_fit(ObjectFit::Cover),
                    ),
                    None => base.flex().items_center().justify_center().child(
                        Icon::new(super::shared_media::tab_icon(tab))
                            .size(px(22.))
                            .text_color(cx.theme().muted_foreground),
                    ),
                }
            }
            SharedMediaVisual::Gift(gift) => {
                let base = div()
                    .relative()
                    .w_full()
                    .h(px(GIFT_TILE_H))
                    .rounded(px(GIFT_RADIUS))
                    .overflow_hidden();
                let backdrop = match gift.gift.backdrop {
                    Some((center, edge)) => base.bg(linear_gradient(
                        180.,
                        linear_color_stop(rgb(center), 0.),
                        linear_color_stop(rgb(edge), 1.),
                    )),
                    None => base.bg(cx.theme().secondary.opacity(0.6)),
                };
                let fg = if gift.gift.backdrop.is_some() {
                    gpui_kit::white()
                } else {
                    cx.theme().foreground
                };
                // Qiro (`GiftButton::Mode::Minimal`): the sticker alone,
                // centred, no price; a plain gift shows who sent it in the
                // corner, a collectible its number, a pinned gift a pin.
                let sender = (!gift.gift.upgraded && !gift.is_pinned)
                    .then_some(gift.sender)
                    .flatten()
                    .zip(self.session());
                backdrop
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(self.gift_sticker(
                        ("shared-media-gift-sticker", index as u64),
                        gift.gift.sticker.as_ref(),
                        GIFT_STICKER,
                        roots,
                        cx,
                    ))
                    .when_some(sender, |this, (sender, session)| {
                        this.child(
                            div()
                                .absolute()
                                .top(px(4.))
                                .left(px(4.))
                                .child(gift_sender_avatar(session, sender)),
                        )
                    })
                    .when(gift.gift.upgraded && gift.gift.number > 0, |this| {
                        this.child(
                            div()
                                .absolute()
                                .top(px(4.))
                                .right(px(6.))
                                .text_size(px(10.))
                                .font_semibold()
                                .text_color(fg.opacity(0.85))
                                .child(format!("#{}", gift.gift.number)),
                        )
                    })
                    .when(gift.is_pinned, |this| {
                        this.child(
                            div()
                                .absolute()
                                .top(px(4.))
                                .left(px(4.))
                                .size(px(18.))
                                .rounded_full()
                                .bg(gpui_kit::black().opacity(0.35))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    Icon::new(IconName::Pin)
                                        .size(px(11.))
                                        .text_color(gpui_kit::white()),
                                ),
                        )
                    })
            }
            SharedMediaVisual::None => base.child(item.label.clone()),
        }
    }

    pub(super) fn shared_media_load_more(
        &self,
        tab: SharedMediaTab,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Qiro: a centred accent text button under the list.
        div()
            .w_full()
            .flex()
            .justify_center()
            .py(px(12.))
            .child(
                Button::new(("shared-media-load-more", tab.index() as u64))
                    .link()
                    .label(tr(keys::Q_OPS_LOAD_MORE))
                    .accessibility_label(tr(keys::Q_OPS_LOAD_MORE_SHARED_MEDIA))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.load_more_shared_media_ui(tab, cx);
                    })),
            )
            .into_any_element()
    }

    // ---- Playlist ------------------------------------------------------

    /// Qiro (`TopBar::calculateGiftPosition`, `info_profile_top_bar.style`
    /// `infoProfileTopBarGift*`): the peer's pinned collectibles float
    /// around the cover avatar, up to six, each on a soft glow of its
    /// backdrop. The six places are dealt in an order of the person's own,
    /// so every profile looks different; the gifts fade in from the avatar
    /// (400 ms, easeOutQuint, staggered like Qiro) and play. A click
    /// opens that gift. The profile asks for them on open
    /// (`fetch_pinned_gifts`); the one worn as the emoji status stays out.
    pub(in crate::ui) fn pinned_gifts_around(
        &self,
        peer: ProfilePeer,
        avatar: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // A person's private chat has the person's id.
        let peer_id = match peer {
            ProfilePeer::User(id) => id,
            ProfilePeer::Chat(id) => id.0,
        };
        let worn = self.worn_gift(peer).map_or(0, |gift| gift.id);
        let gifts: Vec<qiro::premium_hub::ReceivedGift> = self
            .session()
            .and_then(|session| session.media.pinned_gifts.get(&peer_id)?.data())
            .into_iter()
            .flatten()
            .filter(|gift| worn == 0 || gift.gift.collectible.as_ref().is_none_or(|c| c.id != worn))
            .take(RING_SLOTS)
            .cloned()
            .collect();
        if gifts.is_empty() {
            return avatar;
        }
        let roots = self.media_display_roots();
        let mut ring = div()
            .relative()
            .w_full()
            .h(px(RING_H))
            // The avatar and the name stay where they are without gifts.
            .my(px((RING_AVATAR - RING_H) / 2.))
            .flex()
            .items_center()
            .justify_center()
            .child(avatar);
        let order = ring_order(peer_id);
        for (index, (gift, place)) in gifts.into_iter().zip(order).enumerate() {
            let slot = ring_slot(place);
            let glow = gift.gift.backdrop.map(|(center, _)| rgb(center));
            let sticker = gift.gift.sticker.clone();
            let label = format!(
                "{}: {}",
                tr(keys::PROFILE_ACTION_SHORT_GIFT),
                gift.gift.title
            );
            let gift = div()
                .id(("profile-pinned-gift", index as u64))
                .absolute()
                .left(px(slot.dx - GLOW / 2.))
                .top(px(slot.y - GLOW / 2.))
                .size(px(GLOW))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .role(gpui_kit::Role::Button)
                .aria_label(label)
                .on_click(
                    cx.listener(move |this, _, _, cx| this.open_received_gift(gift.clone(), cx)),
                )
                .when_some(glow, |this, color| {
                    // `CreateTopBgGradient`: the backdrop's centre fading out.
                    this.child(
                        div()
                            .absolute()
                            .left(px((GLOW - RING_GIFT) / 2.))
                            .top(px((GLOW - RING_GIFT) / 2.))
                            .size(px(RING_GIFT))
                            .rounded_full()
                            .bg(Hsla::from(color).opacity(0.45))
                            .shadow(vec![BoxShadow {
                                color: Hsla::from(color).opacity(0.7),
                                offset: point(px(0.), px(0.)),
                                blur_radius: px(12.),
                                spread_radius: px(2.),
                                inset: false,
                            }]),
                    )
                })
                .child(self.gift_sticker(
                    ("profile-pinned-gift-sticker", index as u64),
                    sticker.as_ref(),
                    RING_GIFT,
                    &roots,
                    cx,
                ));
            let delay = slot.delay * 0.2;
            let pull = (slot.dx.signum() * -8., (RING_H / 2. - slot.y).signum() * 4.);
            let gift = gift.with_animation(
                ("profile-pinned-gift-in", (peer_id as u64) ^ (index as u64)),
                Animation::new(std::time::Duration::from_millis(
                    400 + (delay * 400.) as u64,
                )),
                move |el, t| {
                    // Qiro staggers by `delayValue * 0.2` of the run.
                    let span = 1. / (1. + delay);
                    let local = ((t - delay * span) / span).clamp(0., 1.);
                    let eased = 1. - (1. - local).powi(5);
                    el.opacity(eased)
                        .mt(px(pull.1 * (1. - eased)))
                        .ml(px(pull.0 * (1. - eased)))
                },
            );
            // Left places hang from a quarter / third of the width, right
            // ones from the middle (Qiro measures them from the bar).
            ring = ring.child(
                div()
                    .absolute()
                    .top_0()
                    .left(relative(slot.anchor))
                    .size_0()
                    .child(gift),
            );
        }
        ring.into_any_element()
    }

    /// tdesktop's profile music button: the first saved track of the user,
    /// opening the Playlist page. `None` without saved music.
    pub(super) fn playlist_music_button(
        &self,
        user_id: i64,
        fill: Hsla,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let playlist = self.session()?.media.playlists.get(&user_id)?;
        let first = playlist.tracks().first()?;
        // Qiro: a pill under the action buttons, the performer in
        // semibold before the title.
        let content = if first.performer.is_empty() || first.title.is_empty() {
            div().child(track_name(first))
        } else {
            div()
                .flex()
                .child(div().font_semibold().child(first.performer.clone()))
                .child(format!(" – {}", first.title))
        };
        Some(
            crate::ui::profile_panels::profile_pill(
                ("profile-music-button", user_id as u64),
                Some(IconName::Music),
                content,
                fill,
                cx,
            )
            .flex_shrink(1.)
            .on_click(cx.listener(move |this, _, _, cx| this.open_playlist_ui(user_id, cx)))
            .into_any_element(),
        )
    }

    pub(super) fn open_playlist_ui(&mut self, user_id: i64, cx: &mut Context<Self>) {
        let Some(session) = self.session_mut_for_playlist() else {
            return;
        };
        session.media.shared_media.open_playlist(user_id);
        // Inside the profile box the page takes the profile's place; its
        // back arrow brings the profile back (`profile_modal_media_back`).
        self.profile_modal_show_media();
        // A page for a playlist that is not held asks for it as it opens
        // (deduped while one is loading or loaded); a failure shows with
        // a Retry.
        if let Some(live) = self.live.as_mut() {
            live.driver.open_playlist(user_id);
        }
        cx.notify();
    }

    /// Retry on the Playlist page after its first page failed.
    fn retry_playlist(&mut self, user_id: i64, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            live.driver.retry_playlist(user_id);
        }
        cx.notify();
    }

    /// The Playlist page closes back to the gallery under it (or to
    /// nothing when it was opened without one).
    pub(super) fn close_playlist_ui(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = self.session_mut_for_playlist() {
            session.media.shared_media.close_playlist();
        }
        cx.notify();
    }

    fn session_mut_for_playlist(&mut self) -> Option<&mut qiro::state::Session> {
        match self.live.as_mut() {
            Some(live) => Some(&mut live.driver.session),
            None => self.demo_session.as_deref_mut(),
        }
    }

    /// The Playlist page: a user's saved music, playable.
    pub(super) fn playlist_panel(&self, user_id: i64, cx: &mut Context<Self>) -> AnyElement {
        let session = self.session();
        let me = session.and_then(|s| s.my_user_id) == Some(user_id);
        let title = if me {
            tr(keys::MEDIA_SAVED_MUSIC_YOUR)
        } else {
            tr(keys::MEDIA_SAVED_MUSIC_TITLE)
        };
        let playlist = session.and_then(|s| s.media.playlists.get(&user_id));
        let chat = session
            .and_then(|s| s.open_chat_id())
            .unwrap_or(qiro::ids::ChatId(0));
        // The track playing for this chat: the same file in another chat
        // shares the id, not the row.
        let playing = self
            .playback
            .active
            .audio()
            .filter(|_| self.playback.active.chat() == Some(chat));
        let is_playing = self.is_playing();
        let mut list = div()
            .id("playlist-tracks")
            // Content high, shrinking to scroll in the floating card.
            .flex_grow(1.)
            .flex_shrink(1.)
            .min_h_0()
            .overflow_y_scroll()
            .py_1();
        if let Some(playlist) = playlist {
            for (index, track) in playlist.tracks().iter().enumerate() {
                let message_id = playlist_message_id(track.file_id);
                let active = playing == Some(message_id);
                let (file_id, duration) = (track.file_id, f64::from(track.duration));
                // A press while the track downloads cancels it.
                let fetching = self.session().is_some_and(|session| {
                    super::message_media::waits_to_play(
                        file_id,
                        &session.media.files,
                        &session.media.downloads,
                    )
                });
                let name = track_name(track);
                let drag_title = name.clone();
                // Qiro's song row: "03:04, 2,8 MB" under the name.
                let size = self
                    .session()
                    .and_then(|s| s.media.files.get(&file_id.0))
                    .map(|f| f.size.max(f.expected_size))
                    .filter(|size| *size > 0);
                let meta = [
                    (track.duration > 0)
                        .then(|| format!("{:02}:{:02}", track.duration / 60, track.duration % 60)),
                    size.map(qiro::telegram::envelope::format_size_text),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", ");
                let icon = if active && is_playing {
                    IconName::Pause
                } else if fetching {
                    IconName::Close
                } else {
                    IconName::Play
                };
                list = list.child(
                    div()
                        .id(("playlist-track", index as u64))
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .mx(px(8.))
                        .px(px(8.))
                        .py(px(6.))
                        .rounded(px(12.))
                        .role(gpui_kit::Role::Button)
                        .aria_label(format!("{name}, {meta}"))
                        .tab_index(0)
                        .cursor_pointer()
                        .pressable(cx.theme())
                        // Qiro `songPlay`: a 36 accent circle.
                        .child(
                            div()
                                .size(px(36.))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(accent())
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(Icon::new(icon).size(px(16.)).text_color(gpui_kit::white())),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(14.))
                                        .font_semibold()
                                        .text_color(if active {
                                            accent().into()
                                        } else {
                                            cx.theme().foreground
                                        })
                                        .child(name),
                                )
                                .when(!meta.is_empty(), |col| {
                                    col.child(
                                        div()
                                            .truncate()
                                            .text_size(px(13.))
                                            .text_color(cx.theme().muted_foreground)
                                            .child(meta),
                                    )
                                }),
                        )
                        // Your own list reorders by drag: its handle.
                        .when(me, |row| {
                            row.child(
                                Icon::new(IconName::Menu)
                                    .size(px(18.))
                                    .text_color(cx.theme().muted_foreground),
                            )
                        })
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                                this.open_playlist_menu(file_id, event.position, cx);
                            }),
                        )
                        // Only your own playlist can be reordered
                        // (`setReorderDescriptor` is set for `isSelf`).
                        .when(me, |row| {
                            row.on_drag(
                                PlaylistDrag {
                                    file_id,
                                    title: drag_title.clone(),
                                },
                                |drag: &PlaylistDrag, _, _, cx| cx.new(|_| drag.clone()),
                            )
                            .on_drop(cx.listener(
                                move |this, drag: &PlaylistDrag, _, cx| {
                                    this.reorder_playlist_track(drag.file_id, file_id, cx);
                                },
                            ))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.press_media(file_id, cx, |this, cx| {
                                this.toggle_audio_playback(chat, message_id, file_id, duration, cx);
                            });
                        })),
                );
            }
            if playlist.has_more() {
                list = list.child(
                    div().flex().justify_center().py_2().child(
                        Button::new("playlist-load-more")
                            .ghost()
                            .label(tr(keys::Q_OPS_LOAD_MORE))
                            .accessibility_label(tr(keys::Q_OPS_LOAD_MORE_TRACKS))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(live) = this.live.as_mut() {
                                    let _ = live.driver.fetch_playlist(user_id, true);
                                }
                                cx.notify();
                            })),
                    ),
                );
            }
        }
        let failed =
            playlist.is_some_and(|p| p.loaded() && p.tracks().is_empty() && p.error().is_some());
        let empty = !failed && playlist.is_none_or(|p| p.loaded() && p.tracks().is_empty());
        // The page sits in a floating card (`playlist_overlay`) or in the
        // profile box; either draws the card around it.
        div()
            .id("playlist-panel")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .pb(px(8.))
            .child(
                // Qiro `infoLayerTopBar`: 56 high, back, title, round close.
                div()
                    .h(px(56.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(12.))
                    .child(
                        Button::new("playlist-back")
                            .icon(IconName::ArrowLeft)
                            .ghost()
                            .accessibility_label(tr(keys::Q_OPS_CLOSE_PLAYLIST))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_playlist_ui(cx);
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(16.))
                            .font_semibold()
                            .child(title),
                    )
                    .child(
                        Button::new("playlist-close")
                            .ghost()
                            .rounded_full()
                            .size(px(36.))
                            .bg(cx.theme().secondary)
                            .icon(IconName::Close)
                            .accessibility_label(tr(keys::Q_OPS_CLOSE_PLAYLIST))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_playlist_ui(cx);
                            })),
                    ),
            )
            .child(list)
            .when(failed, |panel| {
                panel.child(
                    div().px_3().py_2().child(
                        action_row(
                            "playlist-retry",
                            Some(IconName::RotateCw),
                            tr(keys::Q_PEOPLE_COULDNT_LOAD_RETRY),
                            false,
                            cx,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.retry_playlist(user_id, cx);
                        })),
                    ),
                )
            })
            .when(empty, |panel| {
                panel.child(if playlist.is_some() {
                    crate::ui::chrome::empty_state::empty_state(
                        "profile-music-empty",
                        IconName::Music,
                        tr(keys::MEDIA_SONG_EMPTY),
                        cx,
                    )
                    .into_any_element()
                } else {
                    crate::ui::scroll_load::waiting_block("profile-music-loading")
                        .into_any_element()
                })
            })
            .into_any_element()
    }
}

/// The sender's avatar in a gift tile's corner: photo when downloaded,
/// else initials.
fn gift_sender_avatar(session: &qiro::state::Session, sender: MessageSender) -> AnyElement {
    gift_sender_avatar_sized(session, sender, GIFT_USERPIC)
}

/// `sender`'s avatar, `side` across.
pub(super) fn gift_sender_avatar_sized(
    session: &qiro::state::Session,
    sender: MessageSender,
    side: f32,
) -> AnyElement {
    let name = session.sender_label(sender);
    let photo = match sender {
        MessageSender::User { user_id } => session.user_photo_path(user_id),
        MessageSender::Chat { chat_id } => session.chat_photo_path(qiro::ids::ChatId(chat_id)),
    };
    super::message_text::kit_avatar_element(&name, photo.map(std::path::Path::new), px(side))
}

#[cfg(test)]
mod ring_tests {
    use super::*;
    // `gpui_kit::*` carries gpui's own `test` macro; keep Rust's.
    use std::prelude::v1::test;

    #[test]
    fn every_person_gets_all_six_places_once() {
        for user in [1_i64, 42, 7_000_000_123, -5] {
            let mut order = ring_order(user);
            order.sort_unstable();
            assert_eq!(order, [0, 1, 2, 3, 4, 5]);
        }
        assert_ne!(ring_order(1), ring_order(2));
    }
}
