//! The stories of a profile: the archive row, the album chips, the grid of
//! posted stories and the floating "New story" button (Telegram Desktop's
//! `info_stories_inner_widget`).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::scroll_load::{after_layout, load_due, loading_row, scrolled_near_end};
use gpui_kit::TestSupportExt;
use gpui_kit::assets::IconName;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, tr_with, trn};
use qiro::state::{InfoPanelTarget, RequestPurpose, SharedMediaTab};
use qiro::story_page::story_page_op_label;

/// Telegram Desktop `infoMediaSkip` and its story tile's proportions.
pub(super) const TILE_GAP: f32 = 2.;
pub(super) const PAGE: i32 = 50;

/// What a right click on a story tile offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TileMenu {
    None,
    /// A story of a profile you manage: post it to the profile or move it
    /// to the archive, pin, delete.
    Edit,
    /// The same for a story of this album, which also takes another place by
    /// dragging.
    Album(i32),
}

/// The chip that follows the pointer while a tab is dragged.
pub(super) fn drag_chip(name: SharedString, cx: &App) -> Div {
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
        .child(name)
}

/// `ids` with `moved` put at the place of `over`; `None` when that changes
/// nothing.
pub(super) fn moved_to<T: Copy + PartialEq>(ids: &[T], moved: T, over: T) -> Option<Vec<T>> {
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
    pub(super) fn posts_count_row(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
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
            .on_click(cx.listener(|this, _, _, cx| {
                this.open_shared_media_tab(SharedMediaTab::Stories, cx);
            }))
        })
    }

    /// Your own profile, or a channel you post stories to.
    pub(super) fn edits_stories_of(&self, chat: ChatId) -> bool {
        self.session()
            .is_some_and(|session| session.my_user_id == Some(chat.0))
            || self.can_post_story_to(chat)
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
        Some(section)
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
        // Your own profile has the archive among its rows
        // (`own_profile.rs`), and says nothing while there are no stories.
        let own = self.profile_stories_chat() == Some(chat);
        let addable = editable && archived > 0;
        let archive = addable && !own;
        if posted.is_empty() && !addable && albums.is_empty() {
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
        if !albums.is_empty() || addable {
            section = section.child(self.album_chips(chat, &albums, chosen, addable, cx));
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
                if editable {
                    TileMenu::Album(album)
                } else {
                    TileMenu::None
                },
                RequestPurpose::GetStoryAlbumStories,
            ),
            None => (
                posted,
                if editable {
                    TileMenu::Edit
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
        } else if empty && !own {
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
            let is_pinned = menu == TileMenu::Edit && pinned.contains(&id);
            let open = ids.clone();
            let mut tile = self
                .story_tile(chat, id, is_pinned, cx)
                .id(("story-tile", id as u64));
            if let TileMenu::Album(album) = menu {
                tile = self.dragged_in_album(tile, chat, album, id, cx);
            }
            let tile = tile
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
            grid = grid.child(match menu {
                TileMenu::None => tile.into_any_element(),
                TileMenu::Edit | TileMenu::Album(_) => self.story_tile_menu(tile, chat, id, cx),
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
        let content = self
            .session()
            .and_then(|session| session.stories.stories.get(&(chat.0, id)))
            .map(|story| &story.content);
        self.media_tile(content, cx).when(is_pinned, |tile| {
            tile.child(
                super::bot_previews::tile_badge()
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

    /// The profile is scrolled near its end: ask for the next page of the
    /// posted stories.
    pub(super) fn profile_stories_more(&mut self, scrolled: bool, cx: &mut Context<Self>) {
        if self.live.is_none() {
            return;
        }
        let Some(chat) = self.profile_stories_chat() else {
            return;
        };
        self.fetch_recent_stories(chat.0);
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
pub(super) fn chip(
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
        .flex_none()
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
}
