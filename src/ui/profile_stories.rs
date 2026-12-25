//! The stories of a profile: the archive row, the album chips, the grid of
//! posted stories and the floating "New story" button (Telegram Desktop's
//! `info_stories_inner_widget`).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::image_budget;
use super::scroll_load::{after_layout, load_due, loading_row, scrolled_near_end};
use gpui_kit::TestSupportExt;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, tr_with, trn};
use qiro::local_path::sandboxed_display_path;
use qiro::state::{InfoPanelTarget, RequestPurpose, SharedMediaTab, SharedMediaVisual, story_item};
use qiro::story_album_picker::AlbumPickerTarget;
use qiro::story_page::{StoryPageOpKind, StoryPageOpState, story_page_op_label};
use qiro::telegram::envelope::StoryContentView;

/// Telegram Desktop `infoMediaSkip` and its story tile's proportions.
const TILE_GAP: f32 = 2.;
const TILE_RATIO: f32 = 1. / 1.46;
/// The frame a tile's picture is decoded for (three across a profile).
const TILE_SIZE: (f32, f32) = (150., 219.);
const PAGE: i32 = 50;
/// How far from the end of the scroll the "New story" button starts to
/// show, and the way it takes to show in full.
const PILL_NEAR: f32 = 120.;
const PILL_RAMP: f32 = 40.;
const PILL_HEIGHT: f32 = 40.;

/// What a right click on a story tile offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TileMenu {
    None,
    /// A posted story of a profile you manage: pin or unpin.
    Pin,
    /// A story of the album opened on the story page.
    Album(i32),
}

/// An album chip being dragged to another place.
#[derive(Debug, Clone)]
struct AlbumDrag {
    chat: ChatId,
    album: i32,
    name: SharedString,
}

impl Render for AlbumDrag {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px_3()
            .py_1()
            .rounded(px(16.))
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .shadow_md()
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .child(self.name.clone())
    }
}

/// `ids` with `moved` put at the place of `over`; `None` when that changes
/// nothing.
fn moved_to(ids: &[i32], moved: i32, over: i32) -> Option<Vec<i32>> {
    let from = ids.iter().position(|id| *id == moved)?;
    let to = ids.iter().position(|id| *id == over)?;
    if from == to {
        return None;
    }
    let mut order = ids.to_vec();
    order.retain(|id| *id != moved);
    order.insert(to.min(order.len()), moved);
    Some(order)
}

/// How much of the "New story" button shows with `left` px to scroll.
fn pill_shown(left: f32) -> f32 {
    1. - ((left - PILL_NEAR) / PILL_RAMP).clamp(0., 1.)
}

impl QiroApp {
    /// The chat whose stories the open profile spreads out: your own only.
    /// Anyone else's are a row of the media card ([`Self::posts_count_row`]).
    pub(super) fn profile_stories_chat(&self) -> Option<ChatId> {
        match self.shown_info_target()? {
            // A private chat's id is its user's.
            InfoPanelTarget::User(user_id) if self.session()?.my_user_id == Some(user_id) => {
                Some(ChatId(user_id))
            }
            _ => None,
        }
    }

    /// "5 posts" in the media card of a channel's or another person's
    /// profile; a click opens them in the gallery.
    pub(super) fn posts_count_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.profile_stories_chat().is_some() {
            return None;
        }
        let session = self.session()?;
        let chat = session.info_target_chat(self.shown_info_target()?)?;
        let count = session.stories.chat_page_stories.get(&chat.0)?.total_count;
        (count > 0).then(|| {
            super::pressable::profile_row(
                "info-posts-count",
                Icon::empty().path("icons/media-stories.svg"),
                trn(keys::PROFILE_POSTS, count),
                false,
                cx,
            )
            .test_support()
            .on_click(cx.listener(|this, _, _, cx| {
                this.open_shared_media_tab(SharedMediaTab::Stories, cx);
            }))
            .into_any_element()
        })
    }

    /// Your own profile, or a channel you post stories to.
    pub(super) fn edits_stories_of(&self, chat: ChatId) -> bool {
        self.session()
            .is_some_and(|session| session.my_user_id == Some(chat.0))
            || self.can_post_story_to(chat)
    }

    /// The album chosen under `chat`'s profile, while it still exists.
    fn profile_album(&self, chat: ChatId) -> Option<i32> {
        let (of, album) = self.stories.profile_album?;
        let known = self
            .session()?
            .stories
            .albums
            .get(&chat.0)?
            .iter()
            .any(|known| known.id == album);
        (of == chat.0 && known).then_some(album)
    }

    /// The stories block of your own profile; `None` when there is nothing
    /// of it.
    pub(super) fn profile_stories_section(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let chat = self.profile_stories_chat()?;
        let posted = self
            .session()?
            .stories
            .chat_page_stories
            .get(&chat.0)
            .map(|posted| posted.story_ids.clone())
            .unwrap_or_default();
        let section = self.stories_block(chat, posted, cx)?;
        after_layout(cx, |this, cx| this.profile_stories_more(false, cx));
        Some(
            div()
                .child(section)
                // The floating button never covers the last row for good.
                .child(div().h(px(PILL_HEIGHT + 8.)).flex_none())
                .into_any_element(),
        )
    }

    /// The archive row, the album chips and the grid of `posted`, or of the
    /// chosen album.
    pub(super) fn stories_block(
        &self,
        chat: ChatId,
        posted: Vec<i32>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let stories = &self.session()?.stories;
        let editable = self.edits_stories_of(chat);
        let archived = stories
            .archived_stories
            .get(&chat.0)
            .map_or(0, |archived| archived.total_count);
        let albums: Vec<(i32, SharedString)> = stories
            .albums
            .get(&chat.0)
            .map(|albums| {
                albums
                    .iter()
                    .map(|album| (album.id, album.name.clone().into()))
                    .collect()
            })
            .unwrap_or_default();
        let archive = editable && archived > 0;
        if posted.is_empty() && !archive && albums.is_empty() {
            return None;
        }
        let chosen = self.profile_album(chat);
        let mut section = div()
            .id("profile-stories")
            .test_support()
            .flex()
            .flex_col()
            .w_full();
        if archive {
            section = section.child(self.story_archive_row(chat, archived, cx));
        }
        if !albums.is_empty() || archive {
            section = section.child(self.album_chips(chat, &albums, chosen, editable, cx));
        } else {
            section = section.pt_1();
        }
        if let Some(failed) = self.failed_story_edit(chat) {
            section = section.child(
                div()
                    .pb_2()
                    .text_center()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(failed),
            );
        }
        let (ids, menu, purpose) = match chosen {
            Some(album) => (
                self.session()?
                    .stories
                    .album_stories
                    .get(&(chat.0, album))
                    .cloned()
                    .unwrap_or_default(),
                TileMenu::None,
                RequestPurpose::GetStoryAlbumStories,
            ),
            None => (
                posted,
                if editable {
                    TileMenu::Pin
                } else {
                    TileMenu::None
                },
                RequestPurpose::GetChatPostedToChatPageStories,
            ),
        };
        let loading = self
            .session()?
            .stories
            .page_ops
            .loading(chat, story_page_op_label(purpose));
        let empty = ids.is_empty() && !loading;
        if !ids.is_empty() {
            section = section.child(self.story_grid(chat, ids, menu, cx));
        }
        if loading {
            section = section.child(loading_row("profile-stories-loading", cx));
        } else if let Some(album) = chosen.filter(|_| empty) {
            section = section.child(self.empty_album(chat, album, editable, cx));
        } else if empty {
            section = section.child(
                div()
                    .py_6()
                    .text_center()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(if chat.0 > 0 {
                        keys::STORIES_EMPTY
                    } else {
                        keys::STORIES_EMPTY_CHANNEL
                    })),
            );
        }
        Some(section.into_any_element())
    }

    fn story_archive_row(&self, chat: ChatId, count: i32, cx: &mut Context<Self>) -> AnyElement {
        super::pressable::panel_card(cx)
            .child(
                super::pressable::profile_row(
                    "info-story-archive",
                    IconName::Archive,
                    tr(keys::STORIES_ARCHIVE_BUTTON),
                    false,
                    cx,
                )
                .child(
                    div()
                        .ml_auto()
                        .pr_2()
                        .text_color(cx.theme().muted_foreground)
                        .child(count.to_string()),
                )
                .on_click(
                    cx.listener(move |this, _, window, cx| this.open_story_page(chat, window, cx)),
                ),
            )
            .into_any_element()
    }

    /// The last failed change of an album or a pin on this profile.
    fn failed_story_edit(&self, chat: ChatId) -> Option<String> {
        let op = self
            .session()?
            .stories
            .page_ops
            .status_for(Some(chat))
            .filter(|op| {
                matches!(
                    op.kind,
                    StoryPageOpKind::ReorderAlbums
                        | StoryPageOpKind::DeleteAlbum
                        | StoryPageOpKind::PinStories
                )
            })?;
        match &op.state {
            StoryPageOpState::Failed { reason, .. } => Some(tr_with(
                keys::Q_MEDIA_FAILED,
                &[("label", op.kind.label()), ("reason", &reason.to_string())],
            )),
            _ => None,
        }
    }

    fn album_chips(
        &self,
        chat: ChatId,
        albums: &[(i32, SharedString)],
        chosen: Option<i32>,
        editable: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut row = div()
            .id("profile-story-albums")
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(px(2.))
            .w_full()
            .px(px(20.))
            .py(px(16.))
            .role(Role::TabList)
            .child(
                chip(
                    "profile-album-all",
                    tr(keys::STORIES_ALBUM_ALL),
                    chosen.is_none(),
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.stories.profile_album = None;
                    cx.notify();
                })),
            );
        for (album, name) in albums {
            let album = *album;
            let chip = chip(
                ("profile-album", album as u64),
                name.clone(),
                chosen == Some(album),
                cx,
            )
            .on_click(
                cx.listener(move |this, _, _, cx| this.choose_profile_album(chat, album, cx)),
            );
            if !editable {
                row = row.child(chip);
                continue;
            }
            let drag = AlbumDrag {
                chat,
                album,
                name: name.clone(),
            };
            let over = super::pressable::hover_fill(cx.theme());
            let this = cx.weak_entity();
            row = row.child(
                chip.on_drag(drag, |drag, _, _, cx| cx.new(|_| drag.clone()))
                    .drag_over::<AlbumDrag>(move |style, _, _, _| style.rounded_full().bg(over))
                    .on_drop(cx.listener(move |this, drag: &AlbumDrag, _, cx| {
                        this.drop_profile_album(chat, drag, album, cx);
                    }))
                    .context_menu(move |menu, _, _| {
                        let (add, rename, delete) = (this.clone(), this.clone(), this.clone());
                        menu.item(
                            PopupMenuItem::new(tr(keys::Q_MEDIA_ALBUM_ADD_STORIES))
                                .icon(IconName::Plus)
                                .on_click(move |_, window, cx| {
                                    let _ = add.update(cx, |this, cx| {
                                        this.add_to_profile_album(chat, album, window, cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(tr(keys::STORIES_ALBUM_EDIT))
                                .icon(IconName::Pencil)
                                .on_click(move |_, window, cx| {
                                    let _ = rename.update(cx, |this, cx| {
                                        this.open_story_page(chat, window, cx);
                                        this.open_story_album(album, window, cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(tr(keys::STORIES_ALBUM_DELETE))
                                .icon(IconName::Trash)
                                .on_click(move |_, window, cx| {
                                    let _ = delete.update(cx, |this, cx| {
                                        this.ask_delete_profile_album(chat, album, window, cx);
                                    });
                                }),
                        )
                    }),
            );
        }
        if editable {
            row = row.child(
                chip(
                    "profile-album-new",
                    format!("+{}", tr(keys::STORIES_ALBUM_ADD)),
                    false,
                    cx,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_story_page(chat, window, cx);
                    if let Some(page) = this.stories.page.as_mut() {
                        page.view = super::story_page::AlbumView::New;
                    }
                    cx.notify();
                })),
            );
        }
        row.into_any_element()
    }

    fn choose_profile_album(&mut self, chat: ChatId, album: i32, cx: &mut Context<Self>) {
        self.stories.profile_album = Some((chat.0, album));
        let loaded = self
            .session()
            .and_then(|session| session.stories.album_stories.get(&(chat.0, album)))
            .map_or(0, |ids| i32::try_from(ids.len()).unwrap_or(i32::MAX));
        if let Some(live) = self.live.as_mut() {
            let _ = live
                .driver
                .get_story_album_stories(chat, album, loaded, PAGE);
        }
        cx.notify();
    }

    fn add_to_profile_album(
        &mut self,
        chat: ChatId,
        album: i32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_story_page(chat, window, cx);
        self.open_story_album(album, window, cx);
        self.open_album_picker(AlbumPickerTarget::Album(album), cx);
    }

    fn drop_profile_album(
        &mut self,
        chat: ChatId,
        drag: &AlbumDrag,
        over: i32,
        cx: &mut Context<Self>,
    ) {
        if drag.chat != chat {
            return;
        }
        let ids: Vec<i32> = self
            .session()
            .and_then(|session| session.stories.albums.get(&chat.0))
            .map(|albums| albums.iter().map(|album| album.id).collect())
            .unwrap_or_default();
        let Some(order) = moved_to(&ids, drag.album, over) else {
            return;
        };
        self.story_chat_send(
            Some(chat),
            tr(keys::Q_MEDIA_REORDER_STORY_ALBUMS),
            |live, sent| {
                sent.push(live.driver.reorder_story_albums(chat, &order)?);
                Ok(())
            },
            cx,
        );
    }

    fn ask_delete_profile_album(
        &mut self,
        chat: ChatId,
        album: i32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let this = cx.weak_entity();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let this = this.clone();
            alert
                .description(tr(keys::STORIES_ALBUM_DELETE_SURE))
                .ok_text(tr(keys::BOX_DELETE))
                .ok_variant(ButtonVariant::Danger)
                .cancel_text(tr(keys::CANCEL))
                .show_cancel(true)
                .on_ok(move |_, _, cx| {
                    let _ = this.update(cx, |this, cx| {
                        this.story_chat_send(
                            Some(chat),
                            tr(keys::Q_MEDIA_DELETE_STORY_ALBUM),
                            |live, sent| {
                                sent.push(live.driver.delete_story_album(chat, album)?);
                                Ok(())
                            },
                            cx,
                        );
                    });
                    true
                })
        });
    }

    fn empty_album(
        &self,
        chat: ChatId,
        album: i32,
        editable: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .py_6()
            .px(px(22.))
            .text_center()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr(keys::STORIES_ALBUM_EMPTY_TITLE)),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(keys::STORIES_ALBUM_EMPTY_TEXT)),
            )
            .when(editable, |this| {
                this.child(
                    Button::new("profile-album-fill")
                        .label(tr(keys::Q_MEDIA_ALBUM_ADD_STORIES))
                        .primary()
                        .rounded_full()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.add_to_profile_album(chat, album, window, cx);
                        })),
                )
            })
            .into_any_element()
    }

    /// Three columns of story tiles; a click opens the viewer over `ids`.
    pub(super) fn story_grid(
        &self,
        chat: ChatId,
        ids: Vec<i32>,
        menu: TileMenu,
        cx: &mut Context<Self>,
    ) -> Div {
        let pinned: Vec<i32> = self
            .session()
            .filter(|_| menu != TileMenu::None)
            .and_then(|session| session.stories.chat_page_stories.get(&chat.0))
            .map(|posted| posted.pinned_story_ids.clone())
            .unwrap_or_default();
        let ids: std::rc::Rc<[i32]> = ids.into();
        let mut grid = div()
            .grid()
            .grid_cols(3)
            .gap(px(TILE_GAP))
            .w_full()
            .flex_none();
        for &id in ids.iter() {
            let is_pinned = menu == TileMenu::Pin && pinned.contains(&id);
            let open = ids.clone();
            let tile = self
                .story_tile(chat, id, is_pinned, cx)
                .id(("story-tile", id as u64))
                .test_support()
                .cursor_pointer()
                .role(Role::Button)
                .aria_label(tr_with(
                    keys::Q_MEDIA_ALBUM_STORY_TILE,
                    &[("story_id", &id.to_string())],
                ))
                .tab_index(0)
                .hover(|style| style.opacity(0.9))
                .on_click(
                    cx.listener(move |this, _, _, cx| this.open_profile_story(chat, &open, id, cx)),
                );
            let this = cx.weak_entity();
            grid = grid.child(match menu {
                TileMenu::None => tile.into_any_element(),
                TileMenu::Pin => tile
                    .context_menu(move |menu, _, _| {
                        let this = this.clone();
                        menu.item(
                            PopupMenuItem::new(tr(if is_pinned {
                                keys::Q_MEDIA_UNPIN
                            } else {
                                keys::CONTEXT_PIN_MSG
                            }))
                            .icon(if is_pinned {
                                IconName::PinOff
                            } else {
                                IconName::Pin
                            })
                            .on_click(move |_, _, cx| {
                                let _ = this
                                    .update(cx, |this, cx| this.toggle_profile_pin(chat, id, cx));
                            }),
                        )
                    })
                    .into_any_element(),
                TileMenu::Album(album) => tile
                    .context_menu(move |menu, _, _| {
                        let (top, remove) = (this.clone(), this.clone());
                        menu.item(
                            PopupMenuItem::new(tr(keys::Q_MEDIA_TOP))
                                .icon(IconName::ArrowUp)
                                .on_click(move |_, _, cx| {
                                    let _ = top.update(cx, |this, cx| {
                                        this.move_story_to_album_top(album, id, cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(tr(keys::BOX_REMOVE))
                                .icon(IconName::Trash)
                                .on_click(move |_, _, cx| {
                                    let _ = remove.update(cx, |this, cx| {
                                        this.remove_story_from_album(album, id, cx);
                                    });
                                }),
                        )
                    })
                    .into_any_element(),
            });
        }
        grid
    }

    /// One story as a rounded picture, with its video length or pin.
    pub(super) fn story_tile(
        &self,
        chat: ChatId,
        id: i32,
        is_pinned: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let roots = self.media_display_roots();
        let base = div()
            .relative()
            .w_full()
            .aspect_ratio(TILE_RATIO)
            .rounded(px(8.))
            .clip_rounded()
            .bg(cx.theme().secondary);
        let Some(session) = self.session() else {
            return base;
        };
        let story = session.stories.stories.get(&(chat.0, id));
        let picture = match story_item(story, id).visual {
            SharedMediaVisual::Story {
                thumbs,
                width,
                height,
            } => thumbs
                .iter()
                .find_map(|thumb| {
                    let file = session.media.files.get(&thumb.0)?;
                    sandboxed_display_path(file.usable_path()?, &roots)
                })
                .map(|path| {
                    img(image_budget::sized_media(
                        &path,
                        (px(TILE_SIZE.0), px(TILE_SIZE.1)),
                        Some((width, height)),
                        image_budget::Fit::Cover,
                    ))
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                }),
            _ => None,
        };
        let length = match story.map(|story| &story.content) {
            Some(StoryContentView::Video { duration_secs, .. }) => Some(
                qiro::story_cover::time_label(i64::from(*duration_secs) * 1000),
            ),
            _ => None,
        };
        let badge = || {
            div()
                .absolute()
                .rounded(px(4.))
                .bg(gpui_kit::black().opacity(0.45))
                .text_color(gpui_kit::white())
                .text_size(px(11.))
                .line_height(px(16.))
        };
        base.children(picture)
            .when_some(length, |tile, length| {
                tile.child(
                    badge()
                        .bottom(px(3.))
                        .right(px(3.))
                        .px(px(6.))
                        .child(length),
                )
            })
            .when(is_pinned, |tile| {
                tile.child(
                    badge()
                        .top(px(3.))
                        .right(px(3.))
                        .p(px(3.))
                        .child(Icon::new(IconName::Pin).size(px(12.))),
                )
            })
    }

    /// Open `story_id` in the viewer, with the rest of `ids` to go through.
    pub(super) fn open_profile_story(
        &mut self,
        chat: ChatId,
        ids: &[i32],
        story_id: i32,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.session() else {
            return;
        };
        let keys: Vec<(i64, i32)> = ids.iter().map(|id| (chat.0, *id)).collect();
        let items = qiro::story_viewer::collect_found_story_items(&keys, &session.stories.stories);
        if let Some(index) = items.iter().position(|item| item.story_id == story_id) {
            self.begin_story_viewer(items, index, cx);
        } else {
            // Not fetched yet (or expired): ask for it; the open waits for
            // the answer and says so when the story could not be loaded.
            self.open_story_viewer(
                chat,
                story_id,
                qiro::story_viewer::StoryOpenScope::Single,
                cx,
            );
        }
    }

    /// Pin or unpin a posted story: `setChatPinnedStories` takes the whole
    /// new list.
    fn toggle_profile_pin(&mut self, chat: ChatId, story_id: i32, cx: &mut Context<Self>) {
        let mut pinned: Vec<i32> = self
            .session()
            .and_then(|session| session.stories.chat_page_stories.get(&chat.0))
            .map(|posted| posted.pinned_story_ids.clone())
            .unwrap_or_default();
        if pinned.contains(&story_id) {
            pinned.retain(|id| *id != story_id);
        } else {
            pinned.push(story_id);
        }
        self.story_chat_send(
            Some(chat),
            tr(keys::Q_MEDIA_PIN_STORIES),
            |live, sent| {
                sent.push(live.driver.set_chat_pinned_stories(chat, &pinned)?);
                Ok(())
            },
            cx,
        );
    }

    /// The profile is scrolled near its end: ask for the next page of the
    /// posted stories.
    pub(super) fn profile_stories_more(&mut self, scrolled: bool, cx: &mut Context<Self>) {
        if self.live.is_none() {
            return;
        }
        let Some(chat) = self.profile_stories_chat() else {
            return;
        };
        if self.profile_album(chat).is_some() {
            return;
        }
        let Some((loaded, has_more, from, in_flight)) = self.session().and_then(|session| {
            let posted = session.stories.chat_page_stories.get(&chat.0)?;
            let loaded = posted.story_ids.len();
            Some((
                loaded,
                usize::try_from(posted.total_count).is_ok_and(|total| total > loaded),
                posted.next_from(),
                session.stories.page_ops.loading(
                    chat,
                    story_page_op_label(RequestPurpose::GetChatPostedToChatPageStories),
                ),
            ))
        }) else {
            return;
        };
        if !load_due(
            scrolled_near_end(&self.inline_members.scroll),
            has_more,
            in_flight,
        ) || !self.stories.profile_asked.allow(loaded, scrolled)
        {
            return;
        }
        if let Some(live) = self.live.as_mut() {
            let _ = live
                .driver
                .get_chat_posted_to_chat_page_stories(chat, from, PAGE);
        }
        cx.notify();
    }

    /// The floating "New story" button of a profile you post stories to: it
    /// slides in near the end of the scroll.
    pub(super) fn new_story_pill(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let chat = self.profile_stories_chat()?;
        let has_stories = self
            .session()?
            .stories
            .chat_page_stories
            .contains_key(&chat.0);
        if !self.edits_stories_of(chat) || !has_stories {
            return None;
        }
        let scroll = &self.inline_members.scroll;
        let shown = pill_shown(f32::from(scroll.max_offset().y + scroll.offset().y));
        if shown <= 0. {
            return None;
        }
        let theme = cx.theme();
        let (fill, over) = (theme.primary, theme.primary_hover);
        Some(
            div()
                .absolute()
                .bottom(px(8. - (1. - shown) * (PILL_HEIGHT + 8.)))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .opacity(shown)
                .child(
                    div()
                        .id("profile-new-story")
                        .test_support()
                        .flex()
                        .items_center()
                        .gap_2()
                        .h(px(PILL_HEIGHT))
                        .px(px(20.))
                        .rounded_full()
                        .bg(fill)
                        .shadow_md()
                        .text_color(theme.primary_foreground)
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .role(Role::Button)
                        .aria_label(tr(keys::STORY_ADD_BUTTON))
                        .tab_index(0)
                        .hover(move |style| style.rounded_full().bg(over))
                        .child(Icon::new(IconName::Camera).size(px(18.)))
                        .child(tr(keys::STORY_ADD_BUTTON))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.dismiss_profile_modal();
                            this.start_new_story(chat, None, window, cx);
                        })),
                )
                .into_any_element(),
        )
    }

    /// Show the profile whose stories are `chat`'s.
    pub(super) fn open_stories_profile(
        &mut self,
        chat: ChatId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = if chat.0 > 0 {
            Some(InfoPanelTarget::User(chat.0))
        } else {
            self.session()
                .and_then(|session| session.info_panel_target_for_chat(chat))
        };
        if let Some(target) = target {
            self.open_profile_modal_target(target, window, cx);
        }
    }
}

/// One album chip (Telegram Desktop `SubTabs`).
fn chip(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let over = super::pressable::hover_fill(theme);
    let label = label.into();
    div()
        .id(id)
        .max_w_full()
        .px(px(8.))
        .py(px(2.))
        .rounded_full()
        .cursor_pointer()
        .text_size(px(13.))
        .line_height(px(20.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if active {
            theme.foreground
        } else {
            theme.muted_foreground
        })
        .when(active, |chip| chip.rounded_full().bg(over))
        .hover(move |style| style.rounded_full().bg(over))
        .role(Role::Tab)
        .aria_selected(active)
        .aria_label(label.clone())
        .tab_index(0)
        .child(div().truncate().child(label))
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn a_dropped_album_takes_the_place_it_was_dropped_on() {
        assert_eq!(moved_to(&[1, 2, 3], 1, 3), Some(vec![2, 3, 1]));
        assert_eq!(moved_to(&[1, 2, 3], 3, 1), Some(vec![3, 1, 2]));
        assert_eq!(moved_to(&[1, 2, 3], 2, 2), None);
        assert_eq!(moved_to(&[1, 2, 3], 9, 1), None);
    }

    #[test]
    fn the_new_story_button_shows_near_the_end_only() {
        assert_eq!(pill_shown(0.), 1.);
        assert_eq!(pill_shown(120.), 1.);
        assert_eq!(pill_shown(140.), 0.5);
        assert_eq!(pill_shown(400.), 0.);
    }
}
