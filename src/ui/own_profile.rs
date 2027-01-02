//! Your own profile's rows (Telegram Desktop `Info::Stories::MakeMyProfile`):
//! one card with Gifts, the stories archive and the recent stories.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::pressable::{panel_card, profile_row};
use gpui_kit::TestSupportExt;
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr};
use qiro::story_viewer::StoryOpenScope;

/// `dialogsStories`: the photo of a small story circle and the step to the
/// next one.
const RECENT_PHOTO: f32 = 21.;
const RECENT_SHIFT: f32 = 16.;
const RECENT_SHOWN: usize = 3;

impl QiroApp {
    /// The newest active stories of yours, at most [`RECENT_SHOWN`], oldest
    /// first.
    fn recent_story_ids(&self, me: i64) -> Vec<i32> {
        self.session()
            .and_then(|session| session.stories.tray.get(&me))
            .map(|tray| {
                let skip = tray.stories.len().saturating_sub(RECENT_SHOWN);
                tray.stories
                    .iter()
                    .skip(skip)
                    .map(|story| story.story_id)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Ask for the recent stories the row has no picture of yet. Each is
    /// asked for once: the driver drops what is cached or out.
    pub(super) fn fetch_recent_stories(&mut self, me: i64) {
        let ids = self.recent_story_ids(me);
        if let Some(live) = self.live.as_mut() {
            for id in ids {
                let _ = live.driver.get_story(ChatId(me), id);
            }
        }
    }

    /// Gifts, Stories Archive and Recent Stories; `None` with none of them.
    pub(super) fn own_profile_rows(
        &self,
        me: i64,
        gifts: i32,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let archived = self
            .session()?
            .stories
            .archived_stories
            .get(&me)
            .map_or(0, |archived| archived.total_count);
        let muted = cx.theme().muted_foreground;
        let count = |count: i32| {
            div()
                .ml_auto()
                .pr_2()
                .text_color(muted)
                .child(count.to_string())
        };
        let mut rows = Vec::new();
        if gifts > 0 {
            rows.push(
                profile_row(
                    "own-profile-gifts",
                    IconName::Gift,
                    tr(keys::PEER_GIFTS_TITLE),
                    false,
                    cx,
                )
                .child(count(gifts))
                .on_click(cx.listener(|this, _, _, cx| this.open_my_gifts(cx)))
                .test_support(),
            );
        }
        if archived > 0 {
            rows.push(
                profile_row(
                    "info-story-archive",
                    Icon::empty().path("icons/stories-archive.svg"),
                    tr(keys::STORIES_ARCHIVE_BUTTON),
                    false,
                    cx,
                )
                .child(count(archived))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_story_page(ChatId(me), window, cx);
                }))
                .test_support(),
            );
        }
        let recent = self.recent_story_ids(me);
        if !recent.is_empty() {
            rows.push(
                profile_row(
                    "own-profile-recent-stories",
                    Icon::empty().path("icons/stories-recent.svg"),
                    tr(keys::STORIES_RECENT_BUTTON),
                    false,
                    cx,
                )
                .child(self.recent_story_circles(me, &recent, cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let story = this
                        .session()
                        .and_then(|session| session.stories.tray.get(&me))
                        .and_then(qiro::story_tray_walk::story_to_open);
                    if let Some(story) = story {
                        this.open_story_viewer(ChatId(me), story, StoryOpenScope::Tray, cx);
                    }
                }))
                .test_support(),
            );
        }
        (!rows.is_empty()).then(|| panel_card(cx).children(rows).into_any_element())
    }

    fn recent_story_circles(&self, me: i64, ids: &[i32], cx: &App) -> Div {
        let theme = cx.theme();
        let fill: Hsla = theme.tokens.group_box.into();
        let steps = ids.len().saturating_sub(1) as f32;
        div()
            .relative()
            .flex_none()
            .ml_auto()
            .mr_2()
            .h(px(RECENT_PHOTO))
            .w(px(RECENT_PHOTO + steps * RECENT_SHIFT))
            .children(ids.iter().enumerate().map(|(index, id)| {
                let path = self
                    .session()
                    .and_then(|session| session.stories.stories.get(&(me, *id)))
                    .and_then(|story| self.media_tile_path(&story.content));
                div()
                    .absolute()
                    .top_0()
                    .left(px(index as f32 * RECENT_SHIFT))
                    .size(px(RECENT_PHOTO))
                    .rounded_full()
                    // The card's own colour parts a circle from the one under it.
                    .border_1()
                    .border_color(fill)
                    .bg(theme.secondary)
                    .children(path.map(|path| {
                        img(path)
                            .size_full()
                            .rounded_full()
                            .object_fit(ObjectFit::Cover)
                    }))
            }))
    }
}
