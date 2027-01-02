//! The story lists of a profile (posted, archive, albums) follow a story
//! that is posted to the profile, moved to the archive or deleted: TDLib
//! sends only the story itself, never the changed list.
#![deny(clippy::indexing_slicing)]

use super::StoriesState;
use crate::telegram::envelope::ParsedStory;

/// Put `id` into a newest-first list after its pinned head. A story older
/// than what is loaded waits for its page.
fn insert_newest_first(ids: &mut Vec<i32>, pinned: &[i32], total: &mut i32, id: i32) {
    if ids.contains(&id) {
        return;
    }
    let loaded_all = usize::try_from(*total).is_ok_and(|total| total <= ids.len());
    *total += 1;
    let place = ids
        .iter()
        .position(|known| *known < id && !pinned.contains(known));
    match place {
        Some(place) => ids.insert(place, id),
        None if loaded_all => ids.push(id),
        None => {}
    }
}

impl StoriesState {
    /// Keep `story`, and the profile's posted list in step with its
    /// "posted to profile" flag.
    pub(crate) fn store_story(&mut self, story: ParsedStory) {
        let (chat, id) = (story.poster_chat_id, story.id);
        let posted = story.is_posted_to_chat_page;
        let before = self.stories.insert((chat, id), story);
        if before.is_none_or(|before| before.is_posted_to_chat_page == posted) {
            return;
        }
        let Some(page) = self.chat_page_stories.get_mut(&chat) else {
            return;
        };
        if posted {
            insert_newest_first(
                &mut page.story_ids,
                &page.pinned_story_ids,
                &mut page.total_count,
                id,
            );
        } else {
            page.total_count = (page.total_count - 1).max(0);
            page.story_ids.retain(|known| *known != id);
            page.pinned_story_ids.retain(|known| *known != id);
        }
    }

    /// Your own new story is live: it joins the lists already loaded.
    pub(crate) fn story_posted(&mut self, story: ParsedStory) {
        let (chat, id) = (story.poster_chat_id, story.id);
        if story.is_posted_to_chat_page
            && let Some(page) = self.chat_page_stories.get_mut(&chat)
        {
            insert_newest_first(
                &mut page.story_ids,
                &page.pinned_story_ids,
                &mut page.total_count,
                id,
            );
        }
        if let Some(archive) = self.archived_stories.get_mut(&chat) {
            insert_newest_first(&mut archive.story_ids, &[], &mut archive.total_count, id);
        }
        self.stories.insert((chat, id), story);
    }

    /// The story is gone: it leaves every list it was in.
    pub(crate) fn story_deleted(&mut self, chat: i64, id: i32) {
        self.stories.remove(&(chat, id));
        if let Some(page) = self.chat_page_stories.get_mut(&chat)
            && page.story_ids.contains(&id)
        {
            page.total_count = (page.total_count - 1).max(0);
            page.story_ids.retain(|known| *known != id);
            page.pinned_story_ids.retain(|known| *known != id);
        }
        if let Some(archive) = self.archived_stories.get_mut(&chat)
            && archive.story_ids.contains(&id)
        {
            archive.total_count = (archive.total_count - 1).max(0);
            archive.story_ids.retain(|known| *known != id);
        }
        for ((of, _), ids) in &mut self.album_stories {
            if *of == chat {
                ids.retain(|known| *known != id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story_page::{ArchivedStories, ChatPageStories};

    fn story(id: i32, posted: bool) -> ParsedStory {
        ParsedStory {
            id,
            poster_chat_id: 1,
            date: 1,
            content: crate::telegram::envelope::StoryContentView::Unsupported,
            caption: String::new(),
            caption_entities: Vec::new(),
            chosen_reaction: None,
            interaction_info: None,
            can_be_deleted: true,
            can_be_replied: false,
            can_get_interactions: false,
            can_be_edited: false,
            can_set_privacy_settings: false,
            can_be_forwarded: false,
            is_edited: false,
            repost_info: None,
            privacy_settings: None,
            area_link_url: None,
            area_reaction_emojis: Vec::new(),
            can_be_added_to_album: false,
            is_posted_to_chat_page: posted,
            can_toggle_is_posted_to_chat_page: true,
            can_get_statistics: false,
            areas: Vec::new(),
            music: None,
        }
    }

    #[test]
    fn a_story_leaves_and_joins_the_profile_with_its_flag() {
        let mut state = StoriesState::new();
        state.chat_page_stories.insert(
            1,
            ChatPageStories {
                story_ids: vec![3, 9, 5],
                pinned_story_ids: vec![3],
                total_count: 3,
                page: Default::default(),
            },
        );
        for id in [3, 5, 9] {
            state.store_story(story(id, true));
        }
        state.store_story(story(7, false));
        state.store_story(story(7, true));
        let ids = |state: &StoriesState| {
            let page = state.chat_page_stories.get(&1).expect("the page");
            (page.story_ids.clone(), page.total_count)
        };
        assert_eq!(ids(&state), (vec![3, 9, 7, 5], 4), "after the pinned one");
        state.store_story(story(3, false));
        assert_eq!(ids(&state), (vec![9, 7, 5], 3));
        state.store_story(story(3, false));
        assert_eq!(ids(&state), (vec![9, 7, 5], 3), "the same news twice");
    }

    #[test]
    fn a_deleted_story_leaves_every_list() {
        let mut state = StoriesState::new();
        state.archived_stories.insert(
            1,
            ArchivedStories {
                story_ids: vec![5, 4],
                total_count: 2,
                page: Default::default(),
            },
        );
        state.album_stories.insert((1, 8), vec![4, 5]);
        state.album_stories.insert((2, 8), vec![4]);
        state.story_deleted(1, 4);
        let archive = state.archived_stories.get(&1).expect("the archive");
        assert_eq!(
            (archive.story_ids.clone(), archive.total_count),
            (vec![5], 1)
        );
        assert_eq!(state.album_stories.get(&(1, 8)), Some(&vec![5]));
        assert_eq!(state.album_stories.get(&(2, 8)), Some(&vec![4]));
    }
}
