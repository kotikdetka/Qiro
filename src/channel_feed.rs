//! The feed («Лента»): posts of many chats in one list, newest first, and
//! the categories the user sorts its sources into (Mokagram's
//! `mokagram/feed`). The list never shows a post while an unread page of
//! another source could still hold a newer one, so posts never jump in
//! above what is already on screen.

use crate::ids::{ChatId, RequestId};
use crate::settings::{AccountPaths, load_json_prefs, save_json_prefs};
use crate::telegram::envelope::{MessageContent, ParsedMessage};
use serde::{Deserialize, Serialize};

/// Mokagram's limits.
pub const MAX_CATEGORIES: usize = 20;
pub const MAX_SOURCES: usize = 32;
pub const MAX_NAME: usize = 80;
/// Posts asked of one source at a time, and added to the list at a time.
pub const PAGE: usize = 20;
/// shortcut: the list is not virtual, so it ends here; draw it with the
/// virtual list when readers want more.
pub const MAX_POSTS: usize = 300;
/// Pages asked for at once.
const AT_ONCE: usize = 4;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedCategory {
    pub name: String,
    pub sources: Vec<i64>,
}

/// An account's categories (`channel_feed.json` in its folder).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedPrefs {
    #[serde(default)]
    pub categories: Vec<FeedCategory>,
}

pub fn load_feed_prefs(paths: &AccountPaths) -> FeedPrefs {
    load_json_prefs(paths, "channel_feed.json")
}

pub fn save_feed_prefs(paths: &AccountPaths, prefs: &FeedPrefs) {
    save_json_prefs(paths, "channel_feed.json", prefs)
}

/// The account logged out: its categories name its chats. An empty list goes
/// behind any write still waiting, as with the recent hashtags.
pub(crate) fn forget(paths: &AccountPaths) {
    if crate::settings::read_with_pending(&paths.root.join("channel_feed.json")).is_ok() {
        save_feed_prefs(paths, &FeedPrefs::default());
    }
}

/// What is held of one source's history.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SourcePosts {
    /// Newest first.
    pub posts: Vec<ParsedMessage>,
    /// Its first message is among them.
    pub ended: bool,
}

/// The page `source` waits for joins what it holds; any other is dropped.
pub(crate) fn add_page(
    source: &mut crate::state::fetch::Fetch<SourcePosts>,
    request: crate::ids::RequestId,
    page: Vec<ParsedMessage>,
) {
    if source.waits_for(request) {
        let mut held = source.take_data().unwrap_or_default();
        held.add(page);
        *source = crate::state::fetch::Fetch::Ready(held);
    }
}

impl SourcePosts {
    /// A page asked from below the oldest held post arrived. One with
    /// nothing new is the end.
    pub fn add(&mut self, page: Vec<ParsedMessage>) {
        let before = self.posts.len();
        for post in page {
            if !self.posts.iter().any(|held| held.id == post.id) {
                self.posts.push(post);
            }
        }
        self.ended = self.posts.len() == before;
        self.posts.sort_by_key(|post| std::cmp::Reverse(post.id.0));
    }
}

/// Whether more of a source can come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceStage {
    /// Its next page may be asked for.
    Open,
    /// Its next page is on the way: the request that brings it.
    Asked(RequestId),
    /// Nothing more comes: its history ended, or it could not be loaded.
    Over,
}

/// One post of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct FeedPost {
    pub chat: ChatId,
    pub message: i64,
    pub date: i32,
    pub album: i64,
    pub text: String,
    /// The photo or the voice message the card shows.
    pub media: Option<MessageContent>,
}

/// One source as the plan sees it.
pub struct Source {
    pub chat: ChatId,
    pub posts: Vec<FeedPost>,
    pub stage: SourceStage,
}

/// The list, and what must be asked before it can grow.
#[derive(Debug, Default, PartialEq)]
pub struct FeedPlan {
    pub posts: Vec<FeedPost>,
    /// The sources whose next page goes out now.
    pub ask: Vec<ChatId>,
    pub rest: Rest,
}

/// What stands after the posts of the list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Rest {
    /// Pages are still needed for the posts asked for.
    Pages,
    /// More posts can be asked for.
    More,
    /// Every source ended.
    #[default]
    End,
}

/// The newest `limit` posts of `sources`.
pub fn plan(sources: Vec<Source>, limit: usize) -> FeedPlan {
    // Where each source's known posts end, and what more it can give.
    let ends: Vec<(ChatId, i32, SourceStage)> = sources
        .iter()
        .filter_map(|source| {
            let oldest = source.posts.iter().map(|post| post.date).min()?;
            Some((source.chat, oldest, source.stage))
        })
        .collect();
    let mut posts: Vec<FeedPost> = sources.into_iter().flat_map(|s| s.posts).collect();
    posts.sort_by_key(|post| std::cmp::Reverse((post.date, post.chat.0, post.message)));
    let mut posts = join_albums(posts);
    // The date of the last post asked for: a source known only down to a
    // newer date may still hold posts above it.
    let cutoff = limit
        .checked_sub(1)
        .and_then(|last| posts.get(last))
        .map_or(i32::MIN, |post| post.date);
    let mut short: Vec<_> = ends
        .iter()
        .filter(|(_, oldest, stage)| *stage != SourceStage::Over && *oldest > cutoff)
        .collect();
    short.sort_by_key(|(_, oldest, _)| std::cmp::Reverse(*oldest));
    let asked = ends
        .iter()
        .filter(|end| matches!(end.2, SourceStage::Asked(_)))
        .count();
    let ask = short
        .iter()
        .filter(|(_, _, stage)| *stage == SourceStage::Open)
        .take(AT_ONCE.saturating_sub(asked))
        .map(|(chat, _, _)| *chat)
        .collect();
    let known = short.first().map_or(i32::MIN, |(_, oldest, _)| *oldest);
    let all = posts.len();
    posts.retain(|post| post.date >= known);
    let more = all > limit || ends.iter().any(|end| end.2 != SourceStage::Over);
    posts.truncate(limit);
    FeedPlan {
        posts,
        ask,
        rest: match (short.is_empty(), more) {
            (false, _) => Rest::Pages,
            (true, true) => Rest::More,
            (true, false) => Rest::End,
        },
    }
}

/// The pictures of one album are one post: its text and its first picture.
fn join_albums(posts: Vec<FeedPost>) -> Vec<FeedPost> {
    let mut joined: Vec<FeedPost> = Vec::with_capacity(posts.len());
    for post in posts {
        let same = (post.album != 0)
            .then(|| {
                joined
                    .iter_mut()
                    .rev()
                    .take(PAGE)
                    .find(|held| held.album == post.album && held.chat == post.chat)
            })
            .flatten();
        match same {
            // `post` is the older one, so it stands earlier in the album.
            Some(held) => {
                if !post.text.is_empty() {
                    held.text = post.text;
                }
                held.media = post.media.or_else(|| held.media.take());
                held.message = post.message;
            }
            None => joined.push(post),
        }
    }
    joined
}

#[cfg(test)]
mod tests {
    use super::*;

    fn post(chat: i64, message: i64, date: i32) -> FeedPost {
        FeedPost {
            chat: ChatId(chat),
            message,
            date,
            album: 0,
            text: format!("{message}"),
            media: None,
        }
    }

    fn source(chat: i64, stage: SourceStage, dates: &[i32]) -> Source {
        Source {
            chat: ChatId(chat),
            posts: dates
                .iter()
                .map(|date| post(chat, i64::from(*date), *date))
                .collect(),
            stage,
        }
    }

    fn dates(plan: &FeedPlan) -> Vec<i32> {
        plan.posts.iter().map(|post| post.date).collect()
    }

    #[test]
    fn a_source_that_may_hold_newer_posts_is_asked_first() {
        // Chat 1 is known down to 90 only: 80 of chat 2 waits for it.
        let plan = plan(
            vec![
                source(1, SourceStage::Open, &[100, 90]),
                source(2, SourceStage::Open, &[80]),
            ],
            3,
        );
        assert_eq!(dates(&plan), [100, 90]);
        assert_eq!(plan.ask, [ChatId(1)]);
        assert_eq!(plan.rest, Rest::Pages);
    }

    #[test]
    fn a_full_list_asks_for_nothing() {
        let plan = plan(
            vec![
                source(1, SourceStage::Open, &[100, 90, 70]),
                source(2, SourceStage::Open, &[80, 60]),
            ],
            3,
        );
        assert_eq!(dates(&plan), [100, 90, 80]);
        assert!(plan.ask.is_empty() && plan.rest == Rest::More);
    }

    #[test]
    fn sources_that_are_over_hold_nothing_back() {
        let plan = plan(
            vec![
                source(1, SourceStage::Over, &[100]),
                source(2, SourceStage::Over, &[80]),
            ],
            20,
        );
        assert_eq!(dates(&plan), [100, 80]);
        assert_eq!(plan.rest, Rest::End);
    }

    #[test]
    fn few_pages_are_out_at_once() {
        let mut sources: Vec<Source> = (1..=9)
            .map(|chat| source(chat, SourceStage::Open, &[100]))
            .collect();
        sources.push(source(10, SourceStage::Asked(RequestId(1)), &[100]));
        assert_eq!(plan(sources, 20).ask.len(), AT_ONCE - 1);
    }

    #[test]
    fn an_album_is_one_post_with_its_caption() {
        let part = |message, text: &str| FeedPost {
            album: 7,
            text: text.into(),
            ..post(1, message, 100)
        };
        let joined = join_albums(vec![part(3, ""), part(2, "caption"), part(1, "")]);
        assert_eq!(joined.len(), 1);
        assert!(joined.iter().all(|p| p.text == "caption" && p.message == 1));
    }
}
